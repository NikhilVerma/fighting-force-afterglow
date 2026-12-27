//!Complete carry context. Animation clocks remain with the existing attack owner.
use super::*;
use fighting_force_pc_core::pc_player_ground_jump::JumpArc;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

fn required_option<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(deserializer)
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OffsetValue {
    local_x: i16,
    local_z: i16,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ArcValue {
    midpoint: [i16; 2],
    distance: i16,
    duration: i16,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CarryValue {
    mode: u8,
    offset: OffsetValue,
    previous_player_action: i16,
    #[serde(deserialize_with = "required_option")]
    ground_jump: Option<ArcValue>,
}
impl Serialize for ActorCarryState {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        CarryValue {
            mode: self.mode,
            offset: OffsetValue {
                local_x: self.offset.local_x,
                local_z: self.offset.local_z,
            },
            previous_player_action: self.previous_player_action,
            ground_jump: self.ground_jump.map(|arc| ArcValue {
                midpoint: arc.midpoint,
                distance: arc.distance,
                duration: arc.duration,
            }),
        }
        .serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for ActorCarryState {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let saved = CarryValue::deserialize(deserializer)?;
        Ok(Self {
            mode: saved.mode,
            offset: CarryOffset {
                local_x: saved.offset.local_x,
                local_z: saved.offset.local_z,
            },
            previous_player_action: saved.previous_player_action,
            ground_jump: saved.ground_jump.map(|arc| JumpArc {
                midpoint: arc.midpoint,
                distance: arc.distance,
                duration: arc.duration,
            }),
        })
    }
}

