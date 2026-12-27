//! Optional recovery belongs to the same canvas as the PC health bar. Its
//! pixel grid stays registered through Afterglow scaling and pillarboxing.
use crate::{
    enemy_combat::CombatDirector,
    game::{GamePhase, PlayerSlot},
    modern_controls::ModernControlsSettings,
    source_hud::{HudSide, WIDTH},
    stage_flow::StageRun,
};
use bevy::{ecs::system::SystemParam, prelude::*};
use fighting_force_pc_core::pc_hud_health::health_bar_width;

#[derive(SystemParam)]
pub(super) struct HitRecovery<'w> {
    combat: Option<Res<'w, CombatDirector>>,
    settings: Option<Res<'w, ModernControlsSettings>>,
    phase: Res<'w, State<GamePhase>>,
    run: Res<'w, StageRun>,
}

impl HitRecovery<'_> {
    pub(super) fn indicator(&self, owner: PlayerSlot, health: i16, maximum: i16) -> Indicator {
        if health <= 0
            || *self.phase.get() != GamePhase::Playing
            || !self
                .settings
                .as_ref()
                .is_some_and(|s| s.enabled && s.hit_grace_ms > 0)
        {
            return Indicator(0);
        }
        let fraction = self.combat.as_ref().map_or(0., |combat| {
            combat.player_hit_grace_fraction(owner.index() as u8, self.run.ticks)
        });
        Indicator::for_health(maximum, fraction)
    }
}

/// Store the width in the image cache key so the line clears at expiry
/// even when the player and target have stopped taking damage.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Indicator(usize);

impl Indicator {
    fn for_health(maximum: i16, fraction: f32) -> Self {
        Self((health_bar_width(maximum) as f32 * fraction).round() as usize)
    }

    pub(super) fn paint(self, pixels: &mut [u8], side: HudSide) {
        if self.0 == 0 {
            return;
        }
        let (x, y) = side.player_bar();
        // One transparent row separates the PC strip from the target's name.
        let edge = x as usize;
        let span = match side {
            HudSide::Primary => edge..(edge + self.0).min(WIDTH),
            HudSide::Secondary => edge.saturating_sub(self.0)..edge,
        };
        let row = (y as usize + 8) * WIDTH;
        for pixel in pixels[(row + span.start) * 4..(row + span.end) * 4].chunks_exact_mut(4) {
            pixel.copy_from_slice(&[92, 222, 255, 255]);
        }
    }
}


