//! Complete portable prop/object values; asset and collision graph admission is external.
use super::*;
use fighting_force_pc_core::{
    pc_scene_static_initializer::ObjectOrientation, pc_vehicle_shell_init::SceneObject,
    pc_vehicle_shell_motion::DrawPose,
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

fn required_option<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
//The source no-MPD-placement sentinel is explicit null, never host usize::MAX bits.
mod sentinel_index {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub(super) fn serialize<S: Serializer>(index: &usize, s: S) -> Result<S::Ok, S::Error> {
        let saved = if *index == usize::MAX {
            None
        } else {
            Some(u64::try_from(*index).map_err(serde::ser::Error::custom)?)
        };
        saved.serialize(s)
    }
    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<usize, D::Error> {
        match Option::<u64>::deserialize(d)? {
            None => Ok(usize::MAX),
            Some(index) => {
                let index = usize::try_from(index).map_err(serde::de::Error::custom)?;
                if index == usize::MAX {
                    return Err(serde::de::Error::custom(
                        "prop index collides with reserved null sentinel",
                    ));
                }
                Ok(index)
            }
        }
    }
}
mod index {
    use serde::{Deserialize, Deserializer, Serializer};
    pub(super) fn serialize<S: Serializer>(value: &usize, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u64(u64::try_from(*value).map_err(serde::ser::Error::custom)?)
    }
    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<usize, D::Error> {
        usize::try_from(u64::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}
#[derive(Serialize, Deserialize)]
#[serde(remote = "crate::world_collision::FixedPoint", deny_unknown_fields)]
struct PositionValue {
    x: i32,
    z: i32,
}
#[derive(Serialize, Deserialize)]
#[serde(remote = "SceneObject", deny_unknown_fields)]
struct FollowingValue {
    model: i32,
    position: [i32; 3],
    heading: i16,
}
#[derive(Serialize, Deserialize)]
#[serde(remote = "DrawPose", deny_unknown_fields)]
struct DrawValue {
    model: i32,
    translation_y: i32,
    heading: i16,
    pitch_angle: i16,
    roll_angle: i16,
}
#[derive(Serialize, Deserialize)]
#[serde(remote = "ObjectOrientation", deny_unknown_fields)]
struct OrientationValue {
    yaw: u16,
    pitch: u16,
    roll: u16,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "VehicleShellState", deny_unknown_fields)]
struct ShellValue {
    #[serde(with = "FollowingValue")]
    following: SceneObject,
    pitch_target: i16,
    roll_target: i16,
    loop_sound_handle: i32,
    break_phase: i16,
    channel_plus_one: i16,
    sound_ticks: i16,
    #[serde(with = "DrawValue")]
    draw_pose: DrawPose,
}
impl Serialize for VehicleShellState {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        ShellValue::serialize(self, s)
    }
}
impl<'de> Deserialize<'de> for VehicleShellState {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        ShellValue::deserialize(d)
    }
}
#[derive(Serialize, Deserialize)]
#[serde(remote = "parked_wheels::ParkedWheelAssembly", deny_unknown_fields)]
struct WheelsValue {
    model: i32,
    position: [i32; 3],
    #[serde(with = "OrientationValue")]
    orientation: ObjectOrientation,
}
impl Serialize for parked_wheels::ParkedWheelAssembly {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        WheelsValue::serialize(self, s)
    }
}
impl<'de> Deserialize<'de> for parked_wheels::ParkedWheelAssembly {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        WheelsValue::deserialize(d)
    }
}
#[derive(Serialize, Deserialize)]
#[serde(remote = "CarWreckState", deny_unknown_fields)]
struct WreckValue {
    vertical_speed: i16,
}
impl Serialize for CarWreckState {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        WreckValue::serialize(self, s)
    }
}
impl<'de> Deserialize<'de> for CarWreckState {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        WreckValue::deserialize(d)
    }
}
#[derive(Serialize, Deserialize)]
#[serde(remote = "GateMotion", deny_unknown_fields)]
struct GateValue {
    #[serde(with = "PositionValue")]
    origin: crate::world_collision::FixedPoint,
    hit_timer: i16,
    base_x: i16,
    base_z: i16,
    angle: i16,
    extra_timer: i16,
}
impl Serialize for GateMotion {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        GateValue::serialize(self, s)
    }
}
impl<'de> Deserialize<'de> for GateMotion {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        GateValue::deserialize(d)
    }
}
#[derive(Serialize, Deserialize)]
#[serde(remote = "Prop", deny_unknown_fields)]
struct PropValue {
    kind: PropKind,
    model_id: i32,
    #[serde(with = "sentinel_index")]
    source_mpd_offset: usize,
    #[serde(with = "PositionValue")]
    source_position: crate::world_collision::FixedPoint,
    source_heading: i16,
    #[serde(with = "index")]
    collision_order: usize,
    collision_code: i8,
    attack_shape: ContactShape,
    #[serde(deserialize_with = "required_option")]
    car_phase: Option<CarBodyPhase>,
    #[serde(deserialize_with = "required_option")]
    shell: Option<VehicleShellState>,
    #[serde(deserialize_with = "required_option")]
    car_alarm_sound: Option<u32>,
    #[serde(deserialize_with = "required_option")]
    car_frame: Option<car_frame_motion::CarFrameState>,
    #[serde(deserialize_with = "required_option")]
    parked_wheels: Option<parked_wheels::ParkedWheelAssembly>,
    #[serde(deserialize_with = "required_option")]
    car_wreck: Option<CarWreckState>,
    #[serde(deserialize_with = "required_option")]
    stage21_motion: Option<stage21_vehicle_owner::Stage21VehicleMotion>,
    #[serde(deserialize_with = "required_option")]
    pimpcar_motion: Option<street_scene_callbacks::PimpcarMotion>,
    #[serde(deserialize_with = "required_option")]
    vehicle_body: Option<vehicle_body_pair::VehicleBodyPair>,
    #[serde(deserialize_with = "required_option")]
    gate_motion: Option<GateMotion>,
    #[serde(deserialize_with = "required_option")]
    jeep_body: Option<JeepBreakState>,
    #[serde(deserialize_with = "required_option")]
    traffic_speed: Option<i16>,
    bounce_y_fixed: i32,
    bounce_angle: i16,
    impact_ticks: i16,
    smoke_ticks: i16,
    tilt_angle: i16,
    roll_angle: i16,
    health: i32,
}
impl Serialize for Prop {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        PropValue::serialize(self, s)
    }
}
impl<'de> Deserialize<'de> for Prop {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        PropValue::deserialize(d)
    }
}
mod position_bits {
    use bevy::prelude::Vec3;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub(super) fn serialize<S: Serializer>(position: &Vec3, s: S) -> Result<S::Ok, S::Error> {
        position.to_array().map(f32::to_bits).serialize(s)
    }
    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec3, D::Error> {
        Ok(Vec3::from_array(
            <[u32; 3]>::deserialize(d)?.map(f32::from_bits),
        ))
    }
}
#[derive(Serialize, Deserialize)]
#[serde(remote = "WorldObjectVisual", deny_unknown_fields)]
struct ObjectValue {
    model_id: i32,
    #[serde(with = "position_bits")]
    position: Vec3,
    heading: i16,
}
impl Serialize for WorldObjectVisual {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        ObjectValue::serialize(self, s)
    }
}
impl<'de> Deserialize<'de> for WorldObjectVisual {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        ObjectValue::deserialize(d)
    }
}


