//! Stage 15 actor callbacks selected by the original PC callback table.
use super::{Body, Enemy, EnemyBrain, EnemyDeath, EnemyMotion, Fighter, MotionMath, VehicleBrain};
use crate::content::{CharacterId, MotionProfile, RootStep, StageBlueprint};
use crate::enemy_steering;
use crate::stage_flow::StageRun;
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ZengPlan {
    heading: u16,
    select: Option<EnemyMotion>,
}

/// The game-owned decision in PC 00418d80, expressed in source map units.
/// Clip playback and physical motion remain Bevy systems.
fn plan_zeng(
    clock: u64,
    x_source: i32,
    z_source: i32,
    heading: u16,
    clip_exhausted: bool,
    standing: bool,
) -> ZengPlan {
    let stand = clip_exhausted.then_some(EnemyMotion::Stand);
    if clock <= 0x12c {
        return ZengPlan { heading, select: stand };
    }
    let target_z = if clock <= 0x23a { 0x12c0 } else { 0x1450 };
    let dx = (x_source + 0x80).abs();
    let dz = (z_source - target_z).abs();
    let distance = dx.max(dz) + dx.min(dz) / 2;
    if distance <= 0x100 {
        return ZengPlan { heading, select: stand };
    }
    let bearing = enemy_steering::bearing_source(
        (x_source, z_source), (-0x80, target_z),
    );
    let error = bearing.wrapping_sub(heading.wrapping_mul(32)) as i16;
    let turn = ((i32::from(error) + 2) >> 2).clamp(-0x200, 0x200);
    let heading = ((i32::from(heading) * 32 + turn) >> 5 & 0x7ff) as u16;
    if !clip_exhausted && !standing {
        return ZengPlan { heading, select: None };
    }
    let select = if (0x3c1..0x440).contains(&heading) && distance > 0x200 {
        Some(EnemyMotion::Run)
    } else if heading < 0x600 {
        Some(EnemyMotion::Walk)
    } else {
        stand
    };
    ZengPlan { heading, select }
}

/// PC 00418d80 owns Zeng's path until its timed departure. It does not call
/// the suit chase/guard/attack planner during this stage.
pub fn drive_zeng(
    stage: Res<StageBlueprint>,
    run: Res<StageRun>,
    motion: Res<MotionProfile>,
    motion_math: Res<MotionMath>,
    time: Res<Time<Fixed>>,
    mut zeng: Query<(&CharacterId, &mut Fighter, &mut Body, &mut EnemyBrain),
        (With<Enemy>, Without<EnemyDeath>, Without<super::EnemyReaction>, Without<VehicleBrain>)>,
) {
    if stage.stage_id.as_str() != "15" { return; }
    let profile = motion.for_enemy(CharacterId::Zeng);
    for (character, mut fighter, mut body, mut brain) in &mut zeng {
        if *character != CharacterId::Zeng || fighter.health <= 0 { continue; }
        let steps = zeng_steps(profile, brain.motion);
        let plan = plan_zeng(
            run.ticks + 1,
            body.source_position.x >> 16,
            body.source_position.z >> 16,
            brain.heading_index,
            brain.motion_frame >= steps.len(),
            brain.motion == EnemyMotion::Stand,
        );
        brain.heading_index = plan.heading;
        fighter.facing = enemy_steering::facing(plan.heading);
        if let Some(selected) = plan.select {
            brain.motion = selected;
            brain.motion_frame = 0;
            brain.last_root = match selected {
                EnemyMotion::Run => profile.suit_run_entry,
                EnemyMotion::Walk => profile.suit_walk_entry,
                _ => RootStep::ZERO,
            };
        }
        let steps = zeng_steps(profile, brain.motion);
        if let Some(step) = steps.get(brain.motion_frame).copied() {
            body.velocity = motion_math.displacement(brain.last_root, brain.heading_index)
                / time.delta_secs();
            brain.last_root = step;
            brain.motion_frame += 1;
        } else {
            body.velocity = Vec2::ZERO;
        }
    }
}

fn zeng_steps(profile: &MotionProfile, motion: EnemyMotion) -> &[RootStep] {
    match motion {
        EnemyMotion::Run => &profile.suit_run_steps,
        EnemyMotion::Walk => &profile.suit_walk_steps,
        _ => &profile.suit_stand_steps,
    }
}

/// PC 00418d20 keeps Stage 15 type-12 Vamp on its current clip until clock
/// 660. The supplied descriptor has idle slot 0x45 and the opening spawns
/// carry no items, so an exhausted clip requests STBY1 through 0042d970.
/// From clock 660 onward the ordinary 00433780 enemy callback takes over.
pub fn drive_vamp(
    stage: Res<StageBlueprint>,
    run: Res<StageRun>,
    motion: Res<MotionProfile>,
    motion_math: Res<MotionMath>,
    time: Res<Time<Fixed>>,
    mut vamps: Query<(&CharacterId, &Fighter, &mut Body, &mut EnemyBrain),
        (With<Enemy>, Without<EnemyDeath>, Without<super::EnemyReaction>, Without<VehicleBrain>)>,
) {
    if stage.stage_id.as_str() != "15" || run.ticks + 1 >= 0x294 { return; }
    for (character, fighter, mut body, mut brain) in &mut vamps {
        if *character != CharacterId::Vamp || fighter.health <= 0 { continue; }
        let steps = &motion.for_enemy(CharacterId::Vamp).suit_stand_steps;
        if brain.motion_frame >= steps.len() {
            brain.motion = EnemyMotion::Stand;
            brain.motion_frame = 0;
            brain.last_root = RootStep::ZERO;
        }
        body.velocity = motion_math.displacement(brain.last_root, brain.heading_index)
            / time.delta_secs();
        brain.last_root = steps[brain.motion_frame];
        brain.motion_frame += 1;
    }
}

/// PC 00418f00 installs 00418d80 for actor type 14. At stage clock 0x276,
/// 00418d80 clears the actor slot and decrements the pending actor count
/// regardless of Zeng's health. Bevy progression counts live entities, so
/// retiring the entity is the corresponding state change.
pub fn retire_zeng(
    mut commands: Commands,
    stage: Res<StageBlueprint>,
    run: Res<StageRun>,
    zeng: Query<(Entity, &CharacterId), With<Enemy>>,
) {
    if stage.stage_id.as_str() != "15" || run.ticks + 1 != 0x276 {
        return;
    }
    for (entity, character) in &zeng {
        if *character == CharacterId::Zeng {
            commands.entity(entity).despawn();
            info!("PC Stage 15 Zeng callback retired actor at tick {}", run.ticks + 1);
        }
    }
}


