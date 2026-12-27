//! Boss arena cameras: PC 004087f0 (JET) and 00408860 (Vulkan).
use crate::{
    pc_camera::select_focus,
    pc_camera_target::{select_target, TargetSelectionInput},
    pc_collision_math::enemy_angle_and_distance,
    pc_stage_camera::{StageCameraFrame, StageCameraState, StageCameraStep},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BossArena {
    Jet,
    Vulkan,
    FinalZeng,
}
pub fn tick(
    state: &mut StageCameraState,
    exe: &[u8],
    frame: &StageCameraFrame,
    arena: BossArena,
) -> Result<StageCameraStep, String> {
    if !(1..=2).contains(&frame.player_count) {
        return Err("PC player count must be one or two".into());
    }
    let movement_heading = state.smooth.heading;
    let [p0, p1] = frame.players;
    state.focus = select_focus(
        state.focus,
        p0.health > 0,
        frame.player_count == 2 && p1.health > 0,
        p0.x,
        p0.z,
        p1.x,
        p1.z,
    );
    let fixed_jet_heading = arena == BossArena::Jet && frame.wave_lock;
    state.targets.heading = if fixed_jet_heading {
        0x4000i16.wrapping_sub((state.focus.z.wrapping_add(0x05a00000) >> 13) as i16)
    } else {
        // Source reads actor slot2 even if that slot is dead or absent.
        let boss = frame.enemies[0];
        let angle = enemy_angle_and_distance(
            exe,
            boss.x >> 16,
            boss.z >> 16,
            state.focus.x >> 16,
            state.focus.z >> 16,
        )?;
        state.last_angle_distance = angle.approximate_distance;
        angle.angle_u16 as i16
    };
    let selected = select_target(
        exe,
        &TargetSelectionInput {
            stage_index: match arena {BossArena::Jet=>20,BossArena::Vulkan=>21,BossArena::FinalZeng=>24},
            player_count: frame.player_count as i32,
            single_player_distance_flag: frame.single_player_distance_flag,
            focus_x: state.focus.x,
            focus_z: state.focus.z,
            focus_spread: state.focus.spread,
            heading: movement_heading,
            first_player_x: p0.x,
            first_player_z: p0.z,
            actors: frame.enemies,
            nearby_mask: state.nearby_mask,
            nearby_hold: state.nearby_hold,
            pitch_override: frame.pitch_override,
            last_angle_distance: state.last_angle_distance,
        },
    )?;
    state.targets.x = selected.x;
    state.targets.y = selected.y;
    state.targets.z = selected.z;
    state.targets.pitch = selected.pitch;
    state.nearby_mask = selected.nearby_mask;
    state.nearby_hold = selected.nearby_hold;
    state.last_angle_distance = selected.last_angle_distance;
    // JET while its script lock is one smooths once. Released JET and Vulkan smooth twice;
    // Vulkan clamps the target X between those two integration steps.
    if !fixed_jet_heading {
        state.smooth.step(state.targets);
        if arena == BossArena::Vulkan {
            state.targets.x = state.targets.x.clamp(-0x10700000, 0x0ec00000);
        }
    }
    let render_offsets = state.smooth.step(state.targets);
    Ok(StageCameraStep {
        movement_heading,
        render_offsets,
        wave_unlocked: false,
    })
}
