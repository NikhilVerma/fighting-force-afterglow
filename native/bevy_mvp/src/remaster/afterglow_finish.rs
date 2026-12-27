//! Optional desktop-only finish accent. The fixed 30 Hz simulation keeps
//! every step and every animation frame. Only real time between steps changes
//! for a short interval after the last visible opponent is knocked out.
use crate::{
    enemy_life::EnemyDeath,
    game::{Enemy, Fighter, GamePhase, StageRun},
    remaster_rendering::RemasterRenderingSettings,
    stage_render_binding::ordinary_projection_active,
};
use bevy::prelude::*;

pub(crate) fn install(app: &mut App) {
    app.add_systems(PostUpdate, ordinary_projection_active.pipe(update));
}

#[derive(Default)]
struct Accent {
    previous: Option<(u64, u32)>,
    elapsed: Option<f32>,
    applied: Option<f64>,
}

impl Accent {
    fn observe(
        &mut self,
        current: Option<(u64, u32)>,
        last_player_ko: bool,
        dt: f32,
    ) -> Option<f32> {
        let prior = std::mem::replace(&mut self.previous, current);
        if let (Some((before, kills)), Some((tick, now))) = (prior, current)
            && tick >= before
            && tick - before <= 8
            && now >= kills
        {
            if now > kills && last_player_ko {
                self.elapsed = Some(0.);
            } else if let Some(t) = &mut self.elapsed {
                *t += dt;
            }
        } else {
            // No carry-over on menu entry, pause, restart or seek.
            self.elapsed = None;
        }
        let t = self.elapsed?;
        let x = ((t - 0.065) / 0.245).max(0.);
        if x >= 1. {
            self.elapsed = None;
            return None;
        }
        Some(0.42 + 0.58 * x * x * (3. - 2. * x))
    }

    fn apply(&mut self, clock: &mut Time<Virtual>, ratio: Option<f32>) {
        let speed = clock.relative_speed_f64();
        // Never unpause, or undo a rate owned by a different system.
        if speed != self.applied.unwrap_or(1.) {
            self.applied = None;
            self.elapsed = None;
            return;
        }
        if ratio.is_some() || self.applied.is_some() {
            self.applied = ratio.map(f64::from);
            clock.set_relative_speed_f64(self.applied.unwrap_or(1.));
        }
    }
}

fn update(
    In(ordinary): In<bool>,
    settings: Res<RemasterRenderingSettings>,
    phase: Res<State<GamePhase>>,
    real: Res<Time<Real>>,
    mut clock: ResMut<Time<Virtual>>,
    run: Option<Res<StageRun>>,
    foes: Query<(&Fighter, Option<&EnemyDeath>, &InheritedVisibility), With<Enemy>>,
    mut accent: Local<Accent>,
) {
    let on = settings.stylized()
        && settings.scene.finisher_slow_motion
        && ordinary
        && !clock.is_paused()
        && phase.get() == &GamePhase::Playing;
    if !on && accent.previous.is_none() && accent.applied.is_none() {
        return;
    }
    let current = run.as_deref().filter(|_| on).map(|s| (s.ticks, s.kills));
    // Follow the same attribution as the score at 00438ef0 / 00439440.
    // Scripted retirements and NPC-on-NPC damage don't qualify.
    let last_ko = current.is_some_and(|(tick, kills)| {
        accent
            .previous
            .is_some_and(|(_, previous)| kills > previous)
            && !foes.iter().any(|(fighter, _, _)| fighter.health > 0)
            && foes.iter().any(|(fighter, death, visible)| {
                visible.get()
                    && matches!(fighter.last_damage_from, Some(0 | 1))
                    && death.is_some_and(|d| d.entered_tick.abs_diff(tick) <= 1)
            })
    });
    let ratio = accent.observe(current, last_ko, real.delta_secs());
    accent.apply(&mut clock, ratio);
}


