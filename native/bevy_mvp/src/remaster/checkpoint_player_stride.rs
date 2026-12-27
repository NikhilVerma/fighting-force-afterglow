//!Complete player action clocks and retained eligibility history.
//!The enclosing checkpoint validates clip/frame references against loaded content.
use super::*;
use crate::hit_reaction::ReactionClip;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

fn required_option<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(deserializer)
}
fn saved_frame(frame: usize) -> Result<u64, String> {
    u64::try_from(frame).map_err(|_| "player frame exceeds checkpoint integer".into())
}
fn runtime_frame(frame: u64) -> Result<usize, String> {
    usize::try_from(frame).map_err(|_| "player frame exceeds host index".into())
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct JumpValue {
    frame: u64,
}
impl Serialize for JumpState {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        JumpValue {
            frame: saved_frame(self.frame).map_err(serde::ser::Error::custom)?,
        }
        .serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for JumpState {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let saved = JumpValue::deserialize(deserializer)?;
        Ok(Self {
            frame: runtime_frame(saved.frame).map_err(serde::de::Error::custom)?,
        })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "ReactionClip", rename_all = "snake_case")]
enum ReactionKind {
    RearA,
    RearB,
    FrontA,
    FrontB,
    FallRear,
    FallFront,
    GetUpRear,
    GetUpFront,
    ShotOne,
    ShotTwo,
    ShotDead,
    HitFour,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReactionValue {
    #[serde(with = "ReactionKind")]
    clip: ReactionClip,
    #[serde(deserialize_with = "required_option")]
    owner_slot: Option<u8>,
    frame: u64,
    entered_tick: u64,
}
impl Serialize for HitReaction {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        ReactionValue {
            clip: self.clip,
            owner_slot: self.owner_slot,
            frame: saved_frame(self.frame).map_err(serde::ser::Error::custom)?,
            entered_tick: self.entered_tick,
        }
        .serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for HitReaction {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let saved = ReactionValue::deserialize(deserializer)?;
        Ok(Self {
            clip: saved.clip,
            owner_slot: saved.owner_slot,
            frame: runtime_frame(saved.frame).map_err(serde::de::Error::custom)?,
            entered_tick: saved.entered_tick,
        })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RootValue {
    lateral: i32,
    forward: i32,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HistoryValue {
    history: [u8; 16],
    predicted_category: u8,
    enabled: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StrideValue {
    frame: u64,
    #[serde(deserialize_with = "required_option")]
    stand_frame: Option<u64>,
    running: bool,
    moving: bool,
    #[serde(deserialize_with = "required_option")]
    turn_frame: Option<u64>,
    #[serde(deserialize_with = "required_option")]
    jump: Option<JumpState>,
    special_speed: i32,
    #[serde(deserialize_with = "required_option")]
    reaction: Option<HitReaction>,
    #[serde(deserialize_with = "required_option")]
    completed_attack: Option<AttackClip>,
    last_root: RootValue,
    attack_history: HistoryValue,
}
impl Serialize for PlayerStride {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        StrideValue {
            frame: saved_frame(self.frame).map_err(serde::ser::Error::custom)?,
            stand_frame: self
                .stand_frame
                .map(saved_frame)
                .transpose()
                .map_err(serde::ser::Error::custom)?,
            running: self.running,
            moving: self.moving,
            turn_frame: self
                .turn_frame
                .map(saved_frame)
                .transpose()
                .map_err(serde::ser::Error::custom)?,
            jump: self.jump,
            special_speed: self.special_speed,
            reaction: self.reaction,
            completed_attack: self.completed_attack,
            last_root: RootValue {
                lateral: self.last_root.lateral,
                forward: self.last_root.forward,
            },
            attack_history: HistoryValue {
                history: self.attack_history.history,
                predicted_category: self.attack_history.predicted_category,
                enabled: self.attack_history.enabled,
            },
        }
        .serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for PlayerStride {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let saved = StrideValue::deserialize(deserializer)?;
        Ok(Self {
            frame: runtime_frame(saved.frame).map_err(serde::de::Error::custom)?,
            stand_frame: saved
                .stand_frame
                .map(runtime_frame)
                .transpose()
                .map_err(serde::de::Error::custom)?,
            running: saved.running,
            moving: saved.moving,
            turn_frame: saved
                .turn_frame
                .map(runtime_frame)
                .transpose()
                .map_err(serde::de::Error::custom)?,
            jump: saved.jump,
            special_speed: saved.special_speed,
            reaction: saved.reaction,
            completed_attack: saved.completed_attack,
            last_root: RootStep {
                lateral: saved.last_root.lateral,
                forward: saved.last_root.forward,
            },
            attack_history: PlayerAttackHistory {
                history: saved.attack_history.history,
                predicted_category: saved.attack_history.predicted_category,
                enabled: saved.attack_history.enabled,
            },
        })
    }
}


