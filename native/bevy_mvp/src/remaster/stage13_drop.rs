//! Stage 13 actor drop from PC `0042cce0` and action callback `00435790`.
//!
//! Vertical positions remain signed PC 16.16 units here. The Bevy visual
//! boundary converts them to metres; horizontal fighter movement is separate.

use bevy::prelude::Component;

#[derive(Clone, Copy, Debug, Eq, PartialEq,serde::Serialize,serde::Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub enum DropPhase {
    Falling,
    Landing { #[serde(with="checkpoint_index")] frame: usize },
}

#[derive(Component, Clone, Copy, Debug, Eq, PartialEq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stage13Drop {
    pub y_fixed: i32,
    pub speed: i8,
    pub phase: DropPhase,
}

impl Stage13Drop {
    pub const SOURCE_SLOT: i16 = 0xcb;
    pub const LANDING_SLOT: i16 = 0xcc;
    pub const INITIAL_Y: i32 = -0x0280_0000;
    pub const TERMINAL_SPEED: i8 = 64;
    pub const LANDING_FRAMES: usize = 7;

    pub fn new() -> Self {
        Self {
            y_fixed: Self::INITIAL_Y,
            speed: 0,
            phase: DropPhase::Falling,
        }
    }

    /// Returns true once the seven source SMLLAND frames have completed.
    pub fn advance(&mut self) -> bool {
        match self.phase {
            DropPhase::Falling => {
                // 00435790 adds the old signed speed before incrementing it.
                self.y_fixed = self.y_fixed.wrapping_add(i32::from(self.speed) << 16);
                self.speed = self.speed.saturating_add(4).min(Self::TERMINAL_SPEED);
                if self.y_fixed >= 0 {
                    self.y_fixed = 0;
                    self.phase = DropPhase::Landing { frame: 0 };
                }
                false
            }
            DropPhase::Landing { frame } if frame + 1 < Self::LANDING_FRAMES => {
                self.phase = DropPhase::Landing { frame: frame + 1 };
                false
            }
            DropPhase::Landing { .. } => true,
        }
    }

    pub fn clip_and_frame(self) -> (&'static str, usize) {
        match self.phase {
            DropPhase::Falling => ("SMLDROP", 0),
            DropPhase::Landing { frame } => ("SMLLAND", frame),
        }
    }

    pub fn height_world(self) -> f32 {
        -(self.y_fixed as f32) / (65536.0 * 256.0)
    }
}



mod checkpoint_index {
 use serde::{Deserialize,Deserializer,Serializer};
 pub(super) fn serialize<S:Serializer>(v:&usize,s:S)->Result<S::Ok,S::Error>{s.serialize_u64(u64::try_from(*v).map_err(serde::ser::Error::custom)?)}
 pub(super) fn deserialize<'de,D:Deserializer<'de>>(d:D)->Result<usize,D::Error>{usize::try_from(u64::deserialize(d)?).map_err(serde::de::Error::custom)}
}

