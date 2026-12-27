//!Complete live subway value, overlaid only on a freshly validated source host.
use super::*;
use fighting_force_pc_core::{
    pc_ordered_stage_map::{GeneratedBy, ObjectOrigin},
    pc_stage41_gate::SurfaceSpan,
};
use serde::{Deserialize, Serialize};

pub(super) mod optional_index {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub(crate) fn serialize<S: Serializer>(v: &Option<usize>, s: S) -> Result<S::Ok, S::Error> {
        v.map(u64::try_from)
            .transpose()
            .map_err(serde::ser::Error::custom)?
            .serialize(s)
    }
    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<usize>, D::Error> {
        Option::<u64>::deserialize(d)?
            .map(usize::try_from)
            .transpose()
            .map_err(serde::de::Error::custom)
    }
}
fn required_option<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
fn index(value: usize) -> Result<u64, String> {
    u64::try_from(value).map_err(|_| "subway source index exceeds checkpoint field".into())
}
fn origin_offset(value: usize) -> Result<Option<u64>, String> {
    if value == usize::MAX {
        Ok(None)
    } else {
        index(value).map(Some)
    }
}
#[derive(Serialize, Deserialize)]
#[serde(remote = "GateObjectWorld", deny_unknown_fields)]
struct WorldValue {
    acceleration: [i16; 2],
    surface_counter: i32,
    final_wave: bool,
    campaign_index: i32,
    stage_state: i32,
    script_locked: bool,
    selected_side: i8,
    respawn_count: i32,
    collision_count: i32,
    player_z: [i32; 2],
}
#[derive(Serialize, Deserialize)]
#[serde(remote = "GateObject", deny_unknown_fields)]
struct ObjectValue {
    x: i32,
    z: i32,
    wait_timer: i16,
    speed: i16,
    phase: i16,
    channel_plus_one: i16,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
struct ObjectElement(#[serde(with = "ObjectValue")] GateObject);
#[derive(Serialize, Deserialize)]
#[serde(remote = "SurfaceSettings", deny_unknown_fields)]
struct SurfaceValue {
    alternate_resolution: bool,
    descriptor_group_base: i16,
    offsets: [i16; 4],
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RuntimeValue {
    #[serde(with = "WorldValue")]
    world: GateObjectWorld,
    objects: Vec<ObjectElement>,
    countdown: i32,
    map_target_present: bool,
    #[serde(with = "SurfaceValue")]
    surface: SurfaceSettings,
    projected_span_bits: [[u32; 2]; 4],
}
impl RuntimeValue {
    fn capture(runtime: &Stage41Runtime) -> Self {
        Self {
            world: runtime.world,
            objects: runtime.objects.iter().copied().map(ObjectElement).collect(),
            countdown: runtime.countdown,
            map_target_present: runtime.map_target_present,
            surface: runtime.surface,
            projected_span_bits: runtime
                .projected_spans
                .map(|span| [span.near.to_bits(), span.far.to_bits()]),
        }
    }
    fn into_runtime(self) -> Stage41Runtime {
        Stage41Runtime {
            world: self.world,
            objects: self.objects.into_iter().map(|v| v.0).collect(),
            countdown: self.countdown,
            map_target_present: self.map_target_present,
            surface: self.surface,
            projected_spans: self.projected_span_bits.map(|v| SurfaceSpan {
                near: f32::from_bits(v[0]),
                far: f32::from_bits(v[1]),
            }),
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum OriginKind {
    Placement,
    VehicleShell00411dc0,
    SimpleChild00411dc0,
    Expanded004065f0,
    StaticInitializer0041c330,
    StageTail00431dd8,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OriginValue {
    #[serde(deserialize_with = "required_option")]
    mpd_offset: Option<u64>,
    generated_by: OriginKind,
    #[serde(deserialize_with = "required_option")]
    parent_slot: Option<u64>,
}
impl OriginValue {
    fn capture(origin: ObjectOrigin) -> Result<Self, String> {
        let generated_by = match origin.generated_by {
            GeneratedBy::Placement => OriginKind::Placement,
            GeneratedBy::VehicleShell00411dc0 => OriginKind::VehicleShell00411dc0,
            GeneratedBy::SimpleChild00411dc0 => OriginKind::SimpleChild00411dc0,
            GeneratedBy::Expanded004065f0 => OriginKind::Expanded004065f0,
            GeneratedBy::StaticInitializer0041c330 => OriginKind::StaticInitializer0041c330,
            GeneratedBy::StageTail00431dd8 => OriginKind::StageTail00431dd8,
        };
        Ok(Self {
            mpd_offset: origin_offset(origin.mpd_offset)?,
            generated_by,
            parent_slot: origin.parent_slot.map(index).transpose()?,
        })
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceIdentity {
    initial: RuntimeValue,
    train_origins: Vec<Option<u64>>,
    train_scene_slots: Vec<u64>,
    train_scene_origins: Vec<OriginValue>,
    map_slots: [Option<u64>; 3],
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Stage41Snapshot {
    identity: SourceIdentity,
    runtime: RuntimeValue,
}
impl Stage41Host {
    fn checkpoint_source_identity(&self) -> Result<SourceIdentity, String> {
        Ok(SourceIdentity {
            initial: RuntimeValue::capture(&self.initial),
            train_origins: self
                .train_origins
                .iter()
                .copied()
                .map(origin_offset)
                .collect::<Result<_, _>>()?,
            train_scene_slots: self
                .train_scene_slots
                .iter()
                .copied()
                .map(index)
                .collect::<Result<_, _>>()?,
            train_scene_origins: self
                .train_scene_origins
                .iter()
                .copied()
                .map(OriginValue::capture)
                .collect::<Result<_, _>>()?,
            //from_initialized_stage constructs only map pointer slots0,1,2;
            //all control consumers read those same three slots.
            map_slots: [
                self.bindings.record(0).map(index).transpose()?,
                self.bindings.record(1).map(index).transpose()?,
                self.bindings.record(2).map(index).transpose()?,
            ],
        })
    }
    pub(crate) fn checkpoint_value(&self) -> Result<Stage41Snapshot, String> {
        Ok(Stage41Snapshot {
            identity: self.checkpoint_source_identity()?,
            runtime: RuntimeValue::capture(&self.runtime),
        })
    }
    ///Caller validates the enclosing stage/content descriptor first. Source
    ///bindings stay in this prepared host; a saved identity is never installed.
    pub(crate) fn with_checkpoint_value(&self, saved: Stage41Snapshot) -> Result<Self, String> {
        if saved.identity != self.checkpoint_source_identity()? {
            return Err("saved subway source identity differs from prepared stage".into());
        }
        if saved.runtime.world.campaign_index != self.initial.world.campaign_index
            || saved.runtime.objects.len() != self.initial.objects.len()
        {
            return Err(
                "saved subway runtime belongs to a different stage/object allocation".into(),
            );
        }
        let mut host = self.clone();
        host.runtime = saved.runtime.into_runtime();
        Ok(host)
    }
}

