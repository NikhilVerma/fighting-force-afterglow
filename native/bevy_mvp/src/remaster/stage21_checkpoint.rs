//!Complete Stage21 value state and explicit Prop references over prepared source data.
use super::*;
use crate::scene_checkpoint_values::{disk_index, host_index, required_option};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HelicopterValue {
    model: i32,
    position: [i32; 3],
    heading: i16,
    pitch: i16,
    bank: i16,
    bob_angle: i16,
    attack_radius: i16,
    phase: i16,
    engine_channel: i16,
    attack_channel: i16,
    base_height: i16,
    passes: i16,
}
impl From<HelicopterObject> for HelicopterValue {
    fn from(v: HelicopterObject) -> Self {
        Self {
            model: v.model,
            position: v.position,
            heading: v.heading,
            pitch: v.pitch,
            bank: v.bank,
            bob_angle: v.bob_angle,
            attack_radius: v.attack_radius,
            phase: v.phase,
            engine_channel: v.engine_channel,
            attack_channel: v.attack_channel,
            base_height: v.base_height,
            passes: v.passes,
        }
    }
}
impl From<HelicopterValue> for HelicopterObject {
    fn from(v: HelicopterValue) -> Self {
        Self {
            model: v.model,
            position: v.position,
            heading: v.heading,
            pitch: v.pitch,
            bank: v.bank,
            bob_angle: v.bob_angle,
            attack_radius: v.attack_radius,
            phase: v.phase,
            engine_channel: v.engine_channel,
            attack_channel: v.attack_channel,
            base_height: v.base_height,
            passes: v.passes,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StaticValue {
    slot: u64,
    placement_index: u64,
    source_mpd_offset: u64,
    model: i16,
    position: [i32; 3],
    heading: i16,
    pitch: i16,
    start_tick: i16,
    speed: i16,
    skid_channel: i16,
    engine_channel: i16,
    #[serde(deserialize_with = "required_option")]
    collision: Option<(u64, [i32; 2], i8)>,
    #[serde(deserialize_with = "required_option")]
    helicopter: Option<HelicopterValue>,
}
impl TryFrom<&StaticObject> for StaticValue {
    type Error = String;
    fn try_from(v: &StaticObject) -> Result<Self, String> {
        Ok(Self {
            slot: disk_index(v.slot)?,
            placement_index: disk_index(v.placement_index)?,
            source_mpd_offset: disk_index(v.source_mpd_offset)?,
            model: v.model,
            position: v.position,
            heading: v.heading,
            pitch: v.pitch,
            start_tick: v.start_tick,
            speed: v.speed,
            skid_channel: v.skid_channel,
            engine_channel: v.engine_channel,
            collision: v
                .collision
                .map(|(o, h, c)| Ok::<_, String>((disk_index(o)?, h, c)))
                .transpose()?,
            helicopter: v.helicopter.map(Into::into),
        })
    }
}
impl TryFrom<StaticValue> for StaticObject {
    type Error = String;
    fn try_from(v: StaticValue) -> Result<Self, String> {
        Ok(Self {
            slot: host_index(v.slot)?,
            placement_index: host_index(v.placement_index)?,
            source_mpd_offset: host_index(v.source_mpd_offset)?,
            model: v.model,
            position: v.position,
            heading: v.heading,
            pitch: v.pitch,
            start_tick: v.start_tick,
            speed: v.speed,
            skid_channel: v.skid_channel,
            engine_channel: v.engine_channel,
            collision: v
                .collision
                .map(|(o, h, c)| Ok::<_, String>((host_index(o)?, h, c)))
                .transpose()?,
            helicopter: v.helicopter.map(Into::into),
        })
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceIdentity {
    executable: [u8; 32],
    initial: Vec<StaticValue>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, bound(deserialize = "Id:Deserialize<'de>"))]
pub(crate) struct Stage21Snapshot<Id> {
    identity: SourceIdentity,
    objects: Vec<Option<StaticValue>>,
    prop_owners: Vec<Option<Id>>,
    helicopters: Vec<(u64, HelicopterValue)>,
    tick: i32,
    stage_state: i32,
    script_locked: bool,
    #[serde(deserialize_with = "required_option")]
    camera_slot: Option<u64>,
    #[serde(deserialize_with = "required_option")]
    active_car_slot: Option<u64>,
}
impl Stage21ObjectHost {
    fn checkpoint_identity(&self) -> Result<SourceIdentity, String> {
        Ok(SourceIdentity {
            executable: *blake3::hash(&self.exe).as_bytes(),
            initial: self
                .initial
                .iter()
                .map(TryInto::try_into)
                .collect::<Result<_, String>>()?,
        })
    }
    pub(crate) fn snapshot_with_ids<Id>(
        &self,
        mut identify: impl FnMut(Entity) -> Result<Id, String>,
    ) -> Result<Stage21Snapshot<Id>, String> {
        Ok(Stage21Snapshot {
            identity: self.checkpoint_identity()?,
            objects: self
                .objects
                .iter()
                .map(|r| r.as_ref().map(TryInto::try_into).transpose())
                .collect::<Result<_, String>>()?,
            prop_owners: self
                .prop_owners
                .iter()
                .map(|e| e.map(&mut identify).transpose())
                .collect::<Result<_, String>>()?,
            helicopters: self
                .helicopters
                .iter()
                .map(|(slot, h)| Ok((disk_index(*slot)?, (*h).into())))
                .collect::<Result<_, String>>()?,
            tick: self.tick,
            stage_state: self.stage_state,
            script_locked: self.script_locked,
            camera_slot: self.camera_slot.map(disk_index).transpose()?,
            active_car_slot: self.active_car_slot.map(disk_index).transpose()?,
        })
    }
    pub(crate) fn with_snapshot_ids<Id>(
        &self,
        saved: Stage21Snapshot<Id>,
        mut resolve: impl FnMut(Id) -> Result<Entity, String>,
    ) -> Result<Self, String> {
        if saved.identity != self.checkpoint_identity()? {
            return Err("saved Stage21 source identity differs from prepared stage".into());
        }
        let count = self.initial.len();
        if saved.objects.len() != count || saved.prop_owners.len() != count {
            return Err("saved Stage21 row/Prop dimensions differ".into());
        }
        let objects = saved
            .objects
            .into_iter()
            .map(|o| o.map(TryInto::try_into).transpose())
            .collect::<Result<Vec<Option<StaticObject>>, String>>()?;
        for (i, row) in objects.iter().enumerate() {
            if let Some(row) = row {
                let source = &self.initial[i];
                if row.slot != i
                    || row.placement_index != source.placement_index
                    || row.source_mpd_offset != source.source_mpd_offset
                {
                    return Err("saved Stage21 live row lost its initialized identity".into());
                }
            }
        }
        let prop_owners = saved
            .prop_owners
            .into_iter()
            .map(|id| id.map(&mut resolve).transpose())
            .collect::<Result<Vec<_>, String>>()?;
        let mut unique = std::collections::HashSet::new();
        for (i, owner) in prop_owners.iter().enumerate() {
            if let Some(owner) = owner {
                if objects[i].is_some() || !unique.insert(*owner) {
                    return Err("saved Stage21 Prop owner aliases or duplicates a local row".into());
                }
            }
        }
        let mut helicopters = std::collections::BTreeMap::new();
        for (slot, h) in saved.helicopters {
            let slot = host_index(slot)?;
            if !self.helicopters.contains_key(&slot)
                || objects[slot].is_some()
                || prop_owners[slot].is_some()
                || helicopters.insert(slot, h.into()).is_some()
            {
                return Err("saved Stage21 helicopter ownership differs".into());
            }
        }
        if helicopters.len() != self.helicopters.len() {
            return Err("saved Stage21 helicopter set is incomplete".into());
        }
        let camera_slot = saved.camera_slot.map(host_index).transpose()?;
        let active_car_slot = saved.active_car_slot.map(host_index).transpose()?;
        if camera_slot
            .into_iter()
            .chain(active_car_slot)
            .any(|slot| slot >= count)
        {
            return Err("saved Stage21 camera/car reference is outside actual rows".into());
        }
        let mut restored = self.clone();
        restored.objects = objects;
        restored.prop_owners = prop_owners;
        restored.helicopters = helicopters;
        restored.tick = saved.tick;
        restored.stage_state = saved.stage_state;
        restored.script_locked = saved.script_locked;
        restored.camera_slot = camera_slot;
        restored.active_car_slot = active_car_slot;
        //Test-only historical diagnostics are not production game state.
        //Keep the wire schema identical in test/normal builds and start a new
        //diagnostic epoch; future callback requests can then be compared.
        
        Ok(restored)
    }
}


