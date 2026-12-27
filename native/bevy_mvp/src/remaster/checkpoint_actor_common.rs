//!Portable actor values. Float words are lossless; graph admission owns domain checks.
use super::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub(super) fn required_option<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
fn vector_bits(value: Vec2) -> [u32; 2] {
    value.to_array().map(f32::to_bits)
}
fn vector(value: [u32; 2]) -> Vec2 {
    Vec2::from_array(value.map(f32::from_bits))
}
impl Serialize for ActorSlot {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.0 >= 8 {
            return Err(serde::ser::Error::custom("actor slot outside 0..7"));
        }
        serializer.serialize_u8(self.0)
    }
}
impl<'de> Deserialize<'de> for ActorSlot {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let slot = u8::deserialize(d)?;
        if slot >= 8 {
            return Err(serde::de::Error::custom("actor slot outside 0..7"));
        }
        Ok(Self(slot))
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FighterValue {
    health: i32,
    maximum_health: i32,
    hit_total: i16,
    bonus_tokens: i16,
    #[serde(deserialize_with = "required_option")]
    last_damage_from: Option<u8>,
    stats: FighterStats,
    facing_bits: [u32; 2],
    stagger_bits: u32,
    #[serde(deserialize_with = "required_option")]
    attack: Option<Attack>,
}
impl Serialize for Fighter {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        FighterValue {
            health: self.health,
            maximum_health: self.maximum_health,
            hit_total: self.hit_total,
            bonus_tokens: self.bonus_tokens,
            last_damage_from: self.last_damage_from,
            stats: self.stats,
            facing_bits: vector_bits(self.facing),
            stagger_bits: self.stagger.to_bits(),
            attack: self.attack,
        }
        .serialize(s)
    }
}
impl<'de> Deserialize<'de> for Fighter {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = FighterValue::deserialize(d)?;
        Ok(Self {
            health: v.health,
            maximum_health: v.maximum_health,
            hit_total: v.hit_total,
            bonus_tokens: v.bonus_tokens,
            last_damage_from: v.last_damage_from,
            stats: v.stats,
            facing: vector(v.facing_bits),
            stagger: f32::from_bits(v.stagger_bits),
            attack: v.attack,
        })
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BodyValue {
    position_bits: [u32; 2],
    source_position: [i32; 2],
    separation_radius_bits: u32,
    velocity_bits: [u32; 2],
}
impl Serialize for Body {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        BodyValue {
            position_bits: vector_bits(self.position),
            source_position: [self.source_position.x, self.source_position.z],
            separation_radius_bits: self.separation_radius.to_bits(),
            velocity_bits: vector_bits(self.velocity),
        }
        .serialize(s)
    }
}
impl<'de> Deserialize<'de> for Body {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = BodyValue::deserialize(d)?;
        Ok(Self {
            position: vector(v.position_bits),
            source_position: crate::world_collision::FixedPoint {
                x: v.source_position[0],
                z: v.source_position[1],
            },
            separation_radius: f32::from_bits(v.separation_radius_bits),
            velocity: vector(v.velocity_bits),
        })
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct IntentValue {
    movement_bits: [u32; 2],
    sprint: bool,
    primary_held: bool,
    camera_distance_held: bool,
    camera_distance_active: bool,
    primary_buffer_expires_at: u64,
    #[serde(default, rename = "linked_hold_input")]
    action_buffers: super::PlayerActionBuffers,
    #[serde(deserialize_with = "required_option")]
    queued_attack: Option<AttackKind>,
    queued_jump: bool,
    queued_jump_expires_at: u64,
    queued_attack_expires_at: u64,
    #[serde(deserialize_with = "required_option")]
    applied_attack: Option<AttackKind>,
}
impl Serialize for PlayerIntent {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        IntentValue {
            movement_bits: vector_bits(self.movement),
            sprint: self.sprint,
            primary_held: self.primary_held,
            camera_distance_held: self.camera_distance_held,
            camera_distance_active: self.camera_distance_active,
            primary_buffer_expires_at: self.primary_buffer_expires_at,
            action_buffers: self.action_buffers,
            queued_attack: self.queued_attack,
            queued_jump: self.queued_jump,
            queued_jump_expires_at: self.queued_jump_expires_at,
            queued_attack_expires_at: self.queued_attack_expires_at,
            applied_attack: self.applied_attack,
        }
        .serialize(s)
    }
}
impl<'de> Deserialize<'de> for PlayerIntent {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = IntentValue::deserialize(d)?;
        Ok(Self {
            movement: vector(v.movement_bits),
            sprint: v.sprint,
            primary_held: v.primary_held,
            camera_distance_held: v.camera_distance_held,
            camera_distance_active: v.camera_distance_active,
            primary_buffer_expires_at: v.primary_buffer_expires_at,
            action_buffers: v.action_buffers,
            queued_attack: v.queued_attack,
            queued_jump: v.queued_jump,
            queued_jump_expires_at: v.queued_jump_expires_at,
            queued_attack_expires_at: v.queued_attack_expires_at,
            applied_attack: v.applied_attack,
        })
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PoseBeforeValue {
    position_bits: [u32; 2],
    heading: u16,
    carried_lateral: i32,
}
impl Serialize for PlayerPoseBeforeUpdate {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        PoseBeforeValue {
            position_bits: vector_bits(self.position),
            heading: self.heading,
            carried_lateral: self.carried_lateral,
        }
        .serialize(s)
    }
}
impl<'de> Deserialize<'de> for PlayerPoseBeforeUpdate {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = PoseBeforeValue::deserialize(d)?;
        Ok(Self {
            position: vector(v.position_bits),
            heading: v.heading,
            carried_lateral: v.carried_lateral,
        })
    }
}

