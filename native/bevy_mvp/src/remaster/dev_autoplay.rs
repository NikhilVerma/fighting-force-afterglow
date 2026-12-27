//! Developer-only feedback controller for long, input-driven campaign checks.
//! It chooses buttons from the current game state; it never changes actors,
//! health, collisions, or the stage script.
use crate::game::{PlayerIntents, PlayerSlot};
use super::{ActorSlot, AttackKind, Body, Enemy, Fighter, Player, Prop, StageRun};
use crate::content::PropKind;
use crate::content::StageBlueprint;
use crate::stage_flow::StageProgress;
use crate::camera_heading::CameraHeading;
use bevy::prelude::*;

#[derive(Resource, Default)]
pub struct DevAutoplay;

const DIRECTIONS: [(Vec2, i32); 8] = [
    (Vec2::Y, -32768),
    (Vec2::new(1.0, 1.0), 24576),
    (Vec2::X, 16384),
    (Vec2::new(1.0, -1.0), 8192),
    (Vec2::NEG_Y, 0),
    (Vec2::new(-1.0, -1.0), -8192),
    (Vec2::NEG_X, -16384),
    (Vec2::new(-1.0, 1.0), -24576),
];

fn screen_direction(target: Vec2, camera_yaw: i16) -> Vec2 {
    let desired = target.x.atan2(-target.y) * 65536.0 / std::f32::consts::TAU;
    DIRECTIONS
        .iter()
        .min_by_key(|(_, angle)| {
            ((desired.round() as i32 - i32::from(camera_yaw) - angle + 32768)
                .rem_euclid(65536) - 32768)
                .abs()
        })
        .map(|(direction, _)| direction.normalize())
        .unwrap_or(Vec2::ZERO)
}

pub fn drive(
    bot: Option<Res<DevAutoplay>>,
    stage: Res<StageBlueprint>,
    run: Res<StageRun>,
    camera: Res<CameraHeading>,
    script_gates: Option<Res<crate::script_gate_runtime::ScriptGateRuntime>>,
    player: Query<&Body, With<Player>>,
    enemies: Query<(&ActorSlot, &Fighter, &Body), With<Enemy>>,
    panels: Query<&Prop>,
    intents: ResMut<PlayerIntents>,
) {
    let mut intent = intents.map_unchanged(|bank| bank.get_mut(PlayerSlot::FIRST));
    if bot.is_none() { return; }
    let Ok(player) = player.single() else { return; };
    let nearest = enemies.iter()
        .filter(|(_, fighter, _)| fighter.health > 0)
        .min_by(|a, b| {
            a.2.position.distance_squared(player.position)
                .total_cmp(&b.2.position.distance_squared(player.position))
                .then(a.0.0.cmp(&b.0.0))
        });
    let stage_id = stage.stage_id.as_str();
    let stage11 = stage_id == "11";
    let attackable_gate=panels.iter().filter(|p|p.kind==PropKind::Gate && p.collision_code==14 && p.health>0)
        .min_by(|a,b|a.source_position.world().distance_squared(player.position).total_cmp(&b.source_position.world().distance_squared(player.position)));
    let needs_gate = matches!(run.progress, StageProgress::WaitingForGate { .. })
        || matches!(run.progress,StageProgress::WaitingForSequence {..}) && attackable_gate.is_some();
    let target = nearest.map_or_else(|| {
        if !stage11 && needs_gate && attackable_gate.is_some(){
            let position=attackable_gate.unwrap().source_position.world();
            position-(position-player.position).normalize_or_zero()*0.65
        } else if !stage11 && needs_gate {
            // Stage 12's PC 004041a0 requires Z < -1. STG12.MPD's
            // central console spans X=-224..224, Z=656..880 source units;
            // route the diagnostic input around it before approaching the
            // gate. These waypoints never alter collision or game state.
            if stage_id == "12" {
                let panel = panels.iter().find(|prop| {
                    prop.kind == PropKind::BreakablePanel && prop.collision_code == 15
                        && prop.source_position.x > 0
                });
                if player.position.y > 4.0 && player.position.x < 1.1 {
                    Vec2::new(1.8, 4.4)
                } else if player.position.y > 1.6 {
                    Vec2::new(1.8, 0.8)
                } else if let Some(panel) = panel {
                    // Approach the source-placed side gate from the near side.
                    Vec2::new(
                        panel.source_position.x as f32 / 65536.0 / 256.0,
                        panel.source_position.z as f32 / 65536.0 / 256.0 - 0.1,
                    )
                } else {
                    Vec2::new(2.4, -2.0)
                }
            } else if let Some(z) = script_gates.as_ref().and_then(|host|host.next_crossing_z()) {
                // Source whole-unit threshold; target one metre beyond it.
                // This waypoint changes input only, never callback state.
                Vec2::new(0.0,z as f32 / 256.0 + 1.0)
            } else {
                // Stage 14's 00404140 requires Z > 0.125.
                Vec2::new(0.0, 1.0)
            }
        } else if !stage11 {
            player.position
        } else if run.wave < 3 {
            Vec2::new(0.0, -4.0)
        } else if run.wave == 3 {
            Vec2::new(24.0, -11.0)
        } else {
            Vec2::new(0.0, 10.0)
        }
    }, |(_, _, body)| body.position);
    let offset = target - player.position;
    let distance = offset.length();
    // Align with the narrow source doorway before advancing. Eight-way
    // nearest-angle steering otherwise keeps pressing forward against a
    // frame when a small lateral offset is dwarfed by a distant waypoint.
    let align_crossing = nearest.is_none() && needs_gate
        && script_gates.as_ref().and_then(|host|host.next_crossing_z()).is_some()
        && player.position.x.abs() > 0.1;
    intent.movement = if align_crossing {
        screen_direction(Vec2::new(-player.position.x,0.0),camera.current)
    } else if distance > 0.7 {
        screen_direction(offset, camera.current)
    } else {
        Vec2::ZERO
    };
    intent.sprint = false;
    let action = if nearest.is_some() && distance < 1.15 && run.ticks % 28 == 0 {
        Some(AttackKind::Kick)
    } else if nearest.is_none() && needs_gate && run.ticks % 28 == 0
        && panels.iter().any(|prop| {
            let position=Vec2::new(prop.source_position.x as f32,prop.source_position.z as f32)
                / 65536.0 / 256.0;
            prop.kind==PropKind::Crate && prop.health>0 && prop.collision_code>2
                && position.distance(player.position)<1.15
        }) {
        // Use the ordinary attack path for a nearby breakable obstruction.
        Some(AttackKind::Kick)
    } else if !stage11 && nearest.is_none() && needs_gate && attackable_gate.is_some()
        && distance<0.8 && run.ticks%26==0 {
        Some(AttackKind::Punch)
    } else if stage11 && nearest.is_none() && run.wave < 3
        && player.position.y > -9.0 && player.position.x.abs() < 2.0
        && run.ticks % 26 == 0
    {
        Some(AttackKind::Punch)
    } else if stage_id == "12" && needs_gate && nearest.is_none()
        && panels.iter().any(|prop| {
            prop.kind == PropKind::BreakablePanel && prop.collision_code == 15
                && prop.source_position.x > 0
        })
        && player.position.y < 1.6 && distance < 1.15
        && run.ticks % 26 == 0
    {
        Some(AttackKind::Punch)
    } else {
        None
    };
    if let Some(action) = action {
        intent.queued_attack = Some(action);
        intent.queued_attack_expires_at = run.ticks + 13;
    }
}
