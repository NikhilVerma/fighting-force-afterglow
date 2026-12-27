//! One portable identity namespace for a complete checkpoint, including dead references.
//! No source Entity index or generation is written to disk.
use super::{ActorSlot, Prop};
use bevy::{
    ecs::entity::{EntityHashMap, EntityMapper, SceneEntityMapper},
    prelude::*,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    num::NonZeroU32,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct SavedObjectId(NonZeroU32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum ObjectKind {
    Actor { slot: ActorSlot },
    Prop,
    Retired,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ObjectRecord {
    id: SavedObjectId,
    object: ObjectKind,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CheckpointObjects {
    objects: Vec<ObjectRecord>,
}
impl CheckpointObjects {
    pub(crate) fn records(&self) -> impl Iterator<Item = (SavedObjectId, ObjectKind)> + '_ {
        self.objects.iter().map(|record| (record.id, record.object))
    }
    pub(crate) fn validate(&self) -> Result<(), String> {
        let mut ids = HashSet::new();
        let mut slots = HashSet::new();
        for record in &self.objects {
            if !ids.insert(record.id) {
                return Err("duplicate checkpoint object ID".into());
            }
            if let ObjectKind::Actor { slot } = record.object {
                if slot.0 >= 8 || !slots.insert(slot.0) {
                    return Err("invalid or duplicate checkpoint actor slot".into());
                }
            }
        }
        Ok(())
    }
    ///All live allocations must already exist, with their expected kinds.
    ///Validate the full binding set BEFORE reserving any retired identities.
    ///The enclosing graph preflight must validate payloads before allocation.
    pub(crate) fn bind_allocations(
        &self,
        world: &mut World,
        allocations: impl IntoIterator<Item = (SavedObjectId, Entity)>,
    ) -> Result<CheckpointBindings, String> {
        self.validate()?;
        let kinds: BTreeMap<_, _> = self.records().collect();
        let mut entities = BTreeMap::new();
        let mut destinations = HashSet::new();
        for (id, entity) in allocations {
            let kind = kinds
                .get(&id)
                .ok_or("allocation has an unknown checkpoint object ID")?;
            if *kind == ObjectKind::Retired {
                return Err("retired checkpoint object cannot bind a live allocation".into());
            }
            if entities.insert(id, entity).is_some() || !destinations.insert(entity) {
                return Err("duplicate checkpoint allocation or aliased destination".into());
            }
            if world.get_entity(entity).is_err() {
                return Err("checkpoint live allocation does not exist".into());
            }
            match kind {
                ObjectKind::Actor { slot } if world.get::<ActorSlot>(entity) != Some(slot) => {
                    return Err("checkpoint actor allocation has a different slot".into());
                }
                ObjectKind::Prop if world.get::<Prop>(entity).is_none() => {
                    return Err("checkpoint prop allocation has no prop state".into());
                }
                _ => {}
            }
        }
        for (id, kind) in &kinds {
            if *kind != ObjectKind::Retired && !entities.contains_key(id) {
                return Err("checkpoint live object has no allocation".into());
            }
        }
        let retired: Vec<_> = self
            .records()
            .filter_map(|(id, kind)| (kind == ObjectKind::Retired).then_some(id))
            .collect();
        if !retired.is_empty() {
            //SceneEntityMapper's supported dead-reference allocator guarantees
            //these references cannot identify living destination entities.
            //The scratch World supplies opaque keys only; it is never saved or
            //installed, and no placeholder actor is spawned in the game World.
            let mut keys = World::new();
            let source_keys: Vec<_> = retired.iter().map(|_| keys.spawn_empty().id()).collect();
            let mut map = EntityHashMap::default();
            SceneEntityMapper::world_scope(&mut map, world, |_, mapper| {
                for (id, key) in retired.into_iter().zip(source_keys) {
                    entities.insert(id, mapper.get_mapped(key));
                }
            });
        }
        Ok(CheckpointBindings { entities, kinds })
    }
}
pub(crate) struct CheckpointObjectWriter<'w> {
    world: &'w World,
    table: CheckpointObjects,
    ids: HashMap<Entity, SavedObjectId>,
}
impl<'w> CheckpointObjectWriter<'w> {
    //Capture only after deferred commands are flushed and pending transitions
    //are admitted by the enclosing checkpoint transaction. Reserved future
    //spawns must not be mistaken for retired objects.
    pub(crate) fn new(world: &'w World) -> Self {
        Self {
            world,
            table: CheckpointObjects::default(),
            ids: HashMap::new(),
        }
    }
    fn insert(&mut self, entity: Entity, object: ObjectKind) -> Result<SavedObjectId, String> {
        let word = u32::try_from(self.table.objects.len())
            .ok()
            .and_then(|n| n.checked_add(1))
            .and_then(NonZeroU32::new)
            .ok_or("checkpoint object count exceeds format")?;
        let id = SavedObjectId(word);
        self.ids.insert(entity, id);
        self.table.objects.push(ObjectRecord { id, object });
        Ok(id)
    }
    ///Declare every live payload before visiting its references.
    pub(crate) fn add_live(
        &mut self,
        entity: Entity,
        object: ObjectKind,
    ) -> Result<SavedObjectId, String> {
        if self.ids.contains_key(&entity) {
            return Err("checkpoint object payload declared twice".into());
        }
        if self.world.get_entity(entity).is_err() {
            return Err("checkpoint live payload has already retired".into());
        }
        match object {
            ObjectKind::Retired => return Err("live payload cannot be declared retired".into()),
            ObjectKind::Actor { slot } => {
                if slot.0 >= 8 || self.world.get::<ActorSlot>(entity) != Some(&slot) {
                    return Err("checkpoint actor payload slot disagrees with live state".into());
                }
                if self.table.records().any(|(_, kind)| kind == object) {
                    return Err("checkpoint actor slot has two live owners".into());
                }
            }
            ObjectKind::Prop if self.world.get::<Prop>(entity).is_none() => {
                return Err("checkpoint prop payload has no prop state".into());
            }
            _ => {}
        }
        self.insert(entity, object)
    }
    pub(crate) fn reference(&mut self, entity: Entity) -> Result<SavedObjectId, String> {
        if let Some(id) = self.ids.get(&entity) {
            return Ok(*id);
        }
        if self.world.get_entity(entity).is_ok() {
            return Err(
                "checkpoint references a live object whose payload was not captured".into(),
            );
        }
        self.insert(entity, ObjectKind::Retired)
    }
    pub(crate) fn finish(self) -> Result<CheckpointObjects, String> {
        self.table.validate()?;
        Ok(self.table)
    }
}
pub(crate) struct CheckpointBindings {
    entities: BTreeMap<SavedObjectId, Entity>,
    kinds: BTreeMap<SavedObjectId, ObjectKind>,
}
impl CheckpointBindings {
    ///Attribution and retained geometry can legitimately refer to retired objects.
    pub(crate) fn resolve(&self, id: SavedObjectId) -> Result<Entity, String> {
        self.entities
            .get(&id)
            .copied()
            .ok_or_else(|| "unresolved checkpoint object ID".into())
    }
    ///Mandatory live relationships (e.g. rider/bike) must use this stricter form.
    pub(crate) fn resolve_live(&self, id: SavedObjectId) -> Result<Entity, String> {
        if self.kinds.get(&id) == Some(&ObjectKind::Retired) {
            return Err("mandatory live link targets a retired checkpoint object".into());
        }
        self.resolve(id)
    }
}


