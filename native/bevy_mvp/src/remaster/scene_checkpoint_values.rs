//!Portable scene values, shared by the complete prepared-owner snapshots.
use fighting_force_pc_core::{
    pc_ordered_stage_map::{GeneratedBy, ObjectOrigin, OrderedMapInit},
    pc_scene_static_initializer::{
        InitializerFields, ObjectOrientation, SourcePosition, SourceSceneObject,
    },
};
use serde::{Deserialize, Serialize};
pub(crate) fn required_option<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
pub(crate) fn disk_index(v: usize) -> Result<u64, String> {
    u64::try_from(v).map_err(|_| "scene index exceeds disk integer".into())
}
pub(crate) fn host_index(v: u64) -> Result<usize, String> {
    usize::try_from(v).map_err(|_| "scene index exceeds host index".into())
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SceneRowValue {
    model_id: i32,
    position: [i32; 3],
    orientation: [u16; 3],
    initializer: [i16; 5],
    initializer_20: i32,
}
impl From<SourceSceneObject> for SceneRowValue {
    fn from(v: SourceSceneObject) -> Self {
        Self {
            model_id: v.model_id,
            position: [v.position.x, v.position.y, v.position.z],
            orientation: [v.orientation.yaw, v.orientation.pitch, v.orientation.roll],
            initializer: [
                v.initializer.at_16,
                v.initializer.at_18,
                v.initializer.at_1a,
                v.initializer.at_1c,
                v.initializer.at_1e,
            ],
            initializer_20: v.initializer.at_20,
        }
    }
}
impl From<SceneRowValue> for SourceSceneObject {
    fn from(v: SceneRowValue) -> Self {
        Self {
            model_id: v.model_id,
            position: SourcePosition {
                x: v.position[0],
                y: v.position[1],
                z: v.position[2],
            },
            orientation: ObjectOrientation {
                yaw: v.orientation[0],
                pitch: v.orientation[1],
                roll: v.orientation[2],
            },
            initializer: InitializerFields {
                at_16: v.initializer[0],
                at_18: v.initializer[1],
                at_1a: v.initializer[2],
                at_1c: v.initializer[3],
                at_1e: v.initializer[4],
                at_20: v.initializer_20,
            },
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum OriginKind {
    Placement,
    VehicleShell00411dc0,
    SimpleChild00411dc0,
    Expanded004065f0,
    StaticInitializer0041c330,
    StageTail00431dd8,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OriginValue {
    #[serde(deserialize_with = "required_option")]
    mpd_offset: Option<u64>,
    generated_by: OriginKind,
    #[serde(deserialize_with = "required_option")]
    parent_slot: Option<u64>,
}
impl TryFrom<ObjectOrigin> for OriginValue {
    type Error = String;
    fn try_from(v: ObjectOrigin) -> Result<Self, String> {
        Ok(Self {
            mpd_offset: if v.mpd_offset == usize::MAX {
                None
            } else {
                Some(disk_index(v.mpd_offset)?)
            },
            generated_by: match v.generated_by {
                GeneratedBy::Placement => OriginKind::Placement,
                GeneratedBy::VehicleShell00411dc0 => OriginKind::VehicleShell00411dc0,
                GeneratedBy::SimpleChild00411dc0 => OriginKind::SimpleChild00411dc0,
                GeneratedBy::Expanded004065f0 => OriginKind::Expanded004065f0,
                GeneratedBy::StaticInitializer0041c330 => OriginKind::StaticInitializer0041c330,
                GeneratedBy::StageTail00431dd8 => OriginKind::StageTail00431dd8,
            },
            parent_slot: v.parent_slot.map(disk_index).transpose()?,
        })
    }
}
impl TryFrom<OriginValue> for ObjectOrigin {
    type Error = String;
    fn try_from(v: OriginValue) -> Result<Self, String> {
        let mpd_offset = match v.mpd_offset {
            None => usize::MAX,
            Some(n) => {
                let n = host_index(n)?;
                if n == usize::MAX {
                    return Err("scene offset sentinel requires explicit null".into());
                }
                n
            }
        };
        Ok(Self {
            mpd_offset,
            generated_by: match v.generated_by {
                OriginKind::Placement => GeneratedBy::Placement,
                OriginKind::VehicleShell00411dc0 => GeneratedBy::VehicleShell00411dc0,
                OriginKind::SimpleChild00411dc0 => GeneratedBy::SimpleChild00411dc0,
                OriginKind::Expanded004065f0 => GeneratedBy::Expanded004065f0,
                OriginKind::StaticInitializer0041c330 => GeneratedBy::StaticInitializer0041c330,
                OriginKind::StageTail00431dd8 => GeneratedBy::StageTail00431dd8,
            },
            parent_slot: v.parent_slot.map(host_index).transpose()?,
        })
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct InitialItemValue {
    mpd_offset: u64,
    model_id: i16,
    x_fixed: i32,
    z_fixed: i32,
    heading: i16,
    use_count: i16,
    #[serde(deserialize_with = "required_option")]
    transient_camera_heading: Option<i16>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct InitialValue {
    objects: Vec<SceneRowValue>,
    origins: Vec<OriginValue>,
    items: Vec<InitialItemValue>,
    post_load_rng_state: u32,
    #[serde(deserialize_with = "required_option")]
    army_truck_slot: Option<u64>,
    #[serde(deserialize_with = "required_option")]
    helicopter_slot: Option<u64>,
}
impl TryFrom<&OrderedMapInit> for InitialValue {
    type Error = String;
    fn try_from(v: &OrderedMapInit) -> Result<Self, String> {
        Ok(Self {
            objects: v.objects.iter().copied().map(Into::into).collect(),
            origins: v
                .origins
                .iter()
                .copied()
                .map(TryInto::try_into)
                .collect::<Result<_, String>>()?,
            items: v
                .items
                .iter()
                .map(|i| {
                    Ok(InitialItemValue {
                        mpd_offset: disk_index(i.mpd_offset)?,
                        model_id: i.model_id,
                        x_fixed: i.x_fixed,
                        z_fixed: i.z_fixed,
                        heading: i.heading,
                        use_count: i.use_count,
                        transient_camera_heading: i.transient_camera_heading,
                    })
                })
                .collect::<Result<_, String>>()?,
            post_load_rng_state: v.post_load_rng_state,
            army_truck_slot: v.army_truck_slot.map(disk_index).transpose()?,
            helicopter_slot: v.helicopter_slot.map(disk_index).transpose()?,
        })
    }
}
pub(crate) fn origins(v: &[ObjectOrigin]) -> Result<Vec<OriginValue>, String> {
    v.iter().copied().map(TryInto::try_into).collect()
}
pub(crate) fn indices(v: &[usize]) -> Result<Vec<u64>, String> {
    v.iter().copied().map(disk_index).collect()
}
