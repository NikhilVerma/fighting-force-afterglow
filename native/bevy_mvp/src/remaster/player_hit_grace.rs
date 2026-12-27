//! Optional Modern recovery after an enemy hit. This never writes the PC
//! actor+50 word, which also changes movement and projectile targeting.
use super::CombatDirector;
use crate::game::PlayerSlot;
use crate::modern_controls::{ModernControlsSettings, steps_for_ms};

use crate::user_settings::MAX_HIT_GRACE_MS as MAX_MS;

#[derive(Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PlayerHitGrace {
    steps: u64,
    hit_at: [Option<u64>; 2],
}

impl PlayerHitGrace {
    pub(super) fn empty(&self) -> bool {
        self.hit_at == [None; 2]
    }

    fn active(&self, slot: u8, tick: u64) -> bool {
        self.hit_at
            .get(usize::from(slot))
            .copied()
            .flatten()
            .and_then(|start| tick.checked_sub(start))
            .is_some_and(|age| age < self.steps.min(steps_for_ms(MAX_MS)))
    }
}

impl CombatDirector {
    /// Run before either life callback can refill a dead player's health.
    /// A settings change can never extend or revive a previous window.
    pub(crate) fn begin_player_hit_grace(
        &mut self,
        slot: PlayerSlot,
        tick: u64,
        settings: Option<&ModernControlsSettings>,
        alive: bool,
    ) {
        let steps = settings
            .filter(|s| s.enabled && s.hit_grace_ms > 0)
            .map_or(0, |s| steps_for_ms(s.hit_grace_ms.min(MAX_MS)));
        if steps != self.hit_grace.steps {
            self.hit_grace = PlayerHitGrace {
                steps,
                ..Default::default()
            };
        }
        if !alive || !self.player_hit_grace_active(slot.index() as u8, tick) {
            self.hit_grace.hit_at[slot.index()] = None;
        }
    }

    pub(crate) fn player_hit_grace_active(&self, slot: u8, tick: u64) -> bool {
        self.hit_grace.active(slot, tick)
    }

    /// Progress for the HUD uses the same paused game clock as damage.
    pub(crate) fn player_hit_grace_fraction(&self, slot: u8, tick: u64) -> f32 {
        if !self.player_hit_grace_active(slot, tick) {
            return 0.0;
        }
        let start = self.hit_grace.hit_at[usize::from(slot)].expect("active hit");
        let steps = self.hit_grace.steps.min(steps_for_ms(MAX_MS));
        (steps - (tick - start)) as f32 / steps as f32
    }

    /// Only the shared enemy-contact commit can start recovery. A refused
    /// contact, zero HP loss or a fatal blow never grants extra time.
    pub(crate) fn record_player_hit(&mut self, slot: u8, tick: u64, before: i32, after: i32) {
        if self.hit_grace.steps > 0
            && after > 0
            && after < before
            && !self.player_hit_grace_active(slot, tick)
            && let Some(at) = self.hit_grace.hit_at.get_mut(usize::from(slot))
        {
            *at = Some(tick);
        }
    }
}


