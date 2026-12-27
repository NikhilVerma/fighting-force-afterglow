//! Owned disk values for runtime animation identities containing static names.
//!
//! Runtime names keep their existing static lifetime. Decode selects a compiled
//! production name; it never leaks a save-file string. Loaded-bank availability
//! and frame bounds still belong to the complete checkpoint preflight.
use super::{AttackClip, held_item_actions::HeldAnimation, world_items::PickupAnimation};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

//All Named construction paths in game.rs, HeldStrike::clip and BackfistPhase::clip.
//SourceSlot and SelectedHold deliberately do not pass through this name table.
const ATTACK_NAMES: &[&str] = &[
    "360SPIN", "BFIST1", "BFIST2", "GRAB1", "HEAD1", "JUMPS1", "JUMPS2", "KICK1", "KICK2", "KICK3",
    "KICK4", "KNEE1", "PUNCH1", "PUNCH2", "PUNCH3", "PUNCH4A", "PUNCH4B", "PUNCH4C", "PUNCH4D",
    "SLIDE1", "THROW1", "THROW4",
];
//HeldAnimation::source_slot is the current complete production held-name set.
const HELD_NAMES: &[&str] = &[
    "BAT1", "BAT2", "BAT3", "DRINK", "KNIFE2", "KNIFE3", "SHOOT1", "SHOOT2", "SHOOT3", "SHOOT5",
    "THROW2A", "THROW2B", "THROW3A", "THROW3B", "THROW5A", "THROW5B",
];
fn known_name(names: &'static [&'static str], name: &str) -> Result<&'static str, String> {
    names
        .iter()
        .copied()
        .find(|known| *known == name)
        .ok_or_else(|| format!("unsupported checkpoint animation name {name:?}"))
}
fn pickup_name(slot: i32, name: &str) -> Result<&'static str, String> {
    let expected = super::world_items::pickup_clip(slot)
        .ok_or_else(|| format!("unsupported checkpoint pickup action {slot:#x}"))?;
    if expected != name {
        return Err(format!(
            "checkpoint pickup action {slot:#x} requires {expected:?}, found {name:?}"
        ));
    }
    Ok(expected)
}
fn frame_to_disk(frame: usize) -> Result<u64, String> {
    u64::try_from(frame).map_err(|_| "checkpoint animation frame exceeds u64".into())
}
fn frame_from_disk(frame: u64) -> Result<usize, String> {
    usize::try_from(frame).map_err(|_| "checkpoint animation frame exceeds host index range".into())
}

#[derive(Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum AttackClipDto {
    Named(String),
    SourceSlot(u16),
    SelectedHold(u16),
}
impl Serialize for AttackClip {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let dto = match *self {
            Self::Named(name) => AttackClipDto::Named(
                known_name(ATTACK_NAMES, name)
                    .map_err(serde::ser::Error::custom)?
                    .to_owned(),
            ),
            Self::SourceSlot(slot) => AttackClipDto::SourceSlot(slot),
            Self::SelectedHold(slot) => AttackClipDto::SelectedHold(slot),
        };
        dto.serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for AttackClip {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match AttackClipDto::deserialize(deserializer)? {
            AttackClipDto::Named(name) => known_name(ATTACK_NAMES, &name)
                .map(Self::Named)
                .map_err(serde::de::Error::custom),
            AttackClipDto::SourceSlot(slot) => Ok(Self::SourceSlot(slot)),
            AttackClipDto::SelectedHold(slot) => Ok(Self::SelectedHold(slot)),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PickupAnimationDto {
    clip: String,
    slot: i32,
    frame: u64,
    selected_tick: u64,
}
impl Serialize for PickupAnimation {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        PickupAnimationDto {
            clip: pickup_name(self.slot, self.clip)
                .map_err(serde::ser::Error::custom)?
                .to_owned(),
            slot: self.slot,
            frame: frame_to_disk(self.frame).map_err(serde::ser::Error::custom)?,
            selected_tick: self.selected_tick,
        }
        .serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for PickupAnimation {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let dto = PickupAnimationDto::deserialize(deserializer)?;
        Ok(Self {
            clip: pickup_name(dto.slot, &dto.clip).map_err(serde::de::Error::custom)?,
            slot: dto.slot,
            frame: frame_from_disk(dto.frame).map_err(serde::de::Error::custom)?,
            selected_tick: dto.selected_tick,
        })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HeldAnimationDto {
    clip: String,
    frame: u64,
    selected_tick: u64,
    shot_pending: bool,
    event_count: i16,
}
impl Serialize for HeldAnimation {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        HeldAnimationDto {
            clip: known_name(HELD_NAMES, self.clip)
                .map_err(serde::ser::Error::custom)?
                .to_owned(),
            frame: frame_to_disk(self.frame).map_err(serde::ser::Error::custom)?,
            selected_tick: self.selected_tick,
            shot_pending: self.shot_pending,
            event_count: self.event_count,
        }
        .serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for HeldAnimation {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let dto = HeldAnimationDto::deserialize(deserializer)?;
        Ok(Self {
            clip: known_name(HELD_NAMES, &dto.clip).map_err(serde::de::Error::custom)?,
            frame: frame_from_disk(dto.frame).map_err(serde::de::Error::custom)?,
            selected_tick: dto.selected_tick,
            shot_pending: dto.shot_pending,
            event_count: dto.event_count,
        })
    }
}


