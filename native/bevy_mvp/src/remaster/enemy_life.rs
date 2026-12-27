//! Enemy defeat and corpse lifetime. A defeated actor stops fighting at once,
//! while its visual and actor slot remain until the death animation expires.
use bevy::prelude::*;

/// PC 00438ef0 enters death at counter one. 00433780 removes the actor when
/// a later callback advances the counter from 60 to 61.
#[derive(Component, Clone, Copy, Debug,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnemyDeath {
    pub counter: u8,
    pub entered_tick: u64,
}

impl EnemyDeath {
    pub fn new(tick: u64) -> Self {
        Self {
            counter: 1,
            entered_tick: tick,
        }
    }

    /// Called once per later gameplay tick. Returns true when the actor slot
    /// can be released; wave completion does not wait for this return value.
    pub fn advance(&mut self, tick: u64) -> bool {
        if tick <= self.entered_tick {
            return false;
        }
        self.counter += 1;
        self.counter > 60
    }

    pub fn animation_frame(self) -> usize {
        usize::from(self.counter.saturating_sub(1))
    }
}


