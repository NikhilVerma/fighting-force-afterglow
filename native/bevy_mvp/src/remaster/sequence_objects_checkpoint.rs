//!Complete sequence live rows/gates over an exact source-prepared identity.
use super::*;
use crate::scene_checkpoint_values::{
    InitialValue, OriginValue, SceneRowValue, disk_index, host_index, indices, origins,
    required_option,
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CollisionValue {
    object_index: u64,
    collision_gate: i16,
}
impl TryFrom<ScriptObjectCollision> for CollisionValue {
    type Error = String;
    fn try_from(v: ScriptObjectCollision) -> Result<Self, String> {
        Ok(Self {
            object_index: disk_index(v.object_index)?,
            collision_gate: v.collision_gate,
        })
    }
}
impl TryFrom<CollisionValue> for ScriptObjectCollision {
    type Error = String;
    fn try_from(v: CollisionValue) -> Result<Self, String> {
        Ok(Self {
            object_index: host_index(v.object_index)?,
            collision_gate: v.collision_gate,
        })
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BindingValue {
    object: u64,
    order: u64,
    half_extent: [i16; 2],
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceIdentity {
    stage: String,
    executable: [u8; 32],
    initial: InitialValue,
    origins: Vec<OriginValue>,
    initial_collisions: Vec<CollisionValue>,
    bindings: Vec<BindingValue>,
    owned_slots: Vec<u64>,
    shared_motion_slots: Vec<u64>,
    shared_motion_assets: bool,
    #[serde(deserialize_with = "required_option")]
    bus: Option<[u64; 2]>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SequenceObjectsSnapshot {
    identity: SourceIdentity,
    tick: u64,
    objects: Vec<SceneRowValue>,
    collisions: Vec<CollisionValue>,
}
impl SequenceObjects {
    fn checkpoint_identity(&self) -> Result<SourceIdentity, String> {
        Ok(SourceIdentity {
            stage: self.stage_identity.as_str().into(),
            executable: *blake3::hash(&self.executable).as_bytes(),
            initial: InitialValue::try_from(&self.initial)?,
            origins: origins(&self.origins)?,
            initial_collisions: self
                .initial_collisions
                .iter()
                .copied()
                .map(TryInto::try_into)
                .collect::<Result<_, String>>()?,
            bindings: self
                .bindings
                .iter()
                .map(|b| {
                    Ok(BindingValue {
                        object: disk_index(b.object)?,
                        order: disk_index(b.order)?,
                        half_extent: b.half_extent,
                    })
                })
                .collect::<Result<_, String>>()?,
            owned_slots: indices(&self.owned_slots)?,
            shared_motion_slots: indices(&self.shared_motion_slots)?,
            shared_motion_assets: self.shared_motion_assets.is_some(),
            bus: self
                .bus
                .map(|b| {
                    Ok::<_, String>([disk_index(b.control_record)?, disk_index(b.object_slot)?])
                })
                .transpose()?,
        })
    }
    pub(crate) fn checkpoint_value(&self) -> Result<SequenceObjectsSnapshot, String> {
        Ok(SequenceObjectsSnapshot {
            identity: self.checkpoint_identity()?,
            tick: self.tick,
            objects: self.objects.iter().copied().map(Into::into).collect(),
            collisions: self
                .collisions
                .iter()
                .copied()
                .map(TryInto::try_into)
                .collect::<Result<_, String>>()?,
        })
    }
    ///Self must be freshly prepared through the saved source recipe/content receipt.
    pub(crate) fn with_checkpoint_value(
        &self,
        saved: SequenceObjectsSnapshot,
    ) -> Result<Self, String> {
        if saved.identity != self.checkpoint_identity()? {
            return Err(
                "saved sequence source identity/bindings differ from prepared stage".into(),
            );
        }
        if saved.objects.len() != self.objects.len()
            || saved.collisions.len() != self.initial_collisions.len()
        {
            return Err("saved sequence row/collision dimensions differ".into());
        }
        let collisions = saved
            .collisions
            .into_iter()
            .map(TryInto::try_into)
            .collect::<Result<Vec<ScriptObjectCollision>, String>>()?;
        for (c, initial) in collisions.iter().zip(&self.initial_collisions) {
            if c.object_index != initial.object_index || c.object_index >= saved.objects.len() {
                return Err("saved sequence collision association differs".into());
            }
        }
        let mut restored = self.clone();
        restored.tick = saved.tick;
        restored.objects = saved.objects.into_iter().map(Into::into).collect();
        restored.collisions = collisions;
        Ok(restored)
    }
}

