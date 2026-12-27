//! Stage63 camera00408410 target composition and smoothing; world effects are returned.
use crate::{
    pc_camera::select_focus,
    pc_camera_target::{select_target, TargetSelectionInput},
    pc_collision_math::sin,
    pc_hover_bike_camera::{CameraItem, HoverBikeTracking},
    pc_stage_camera::{StageCameraFrame, StageCameraState, StageCameraStep},
};

/// Direct stage callback. The caller advances shared frame timers first.
pub fn tick(
    state: &mut StageCameraState,
    exe: &[u8],
    frame: &StageCameraFrame,
    tracking: &mut HoverBikeTracking,
    items: &[CameraItem; 64],
    clock: u32,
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
    let tracked = tracking.tick_stage63(exe, [state.focus.x, state.focus.z], items)?;
    state.targets.heading = tracked.heading;
    if let Some(distance) = tracked.angle_distance {
        state.last_angle_distance = distance;
    }
    let selected = select_target(
        exe,
        &TargetSelectionInput {
            stage_index: 17,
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
            pitch_override: tracking.timer,
            last_angle_distance: state.last_angle_distance,
        },
    )?;
    state.targets.x = selected.x;
    state.targets.y = selected.y;
    state.targets.z = selected.z.max(-0x1db0_0000);
    state.targets.pitch = selected.pitch;
    if tracking.timer < 1 {
        let bob = sin(exe, ((clock & 255) * 8) as usize)?.wrapping_mul(0x40);
        state.targets.y = state.targets.y.wrapping_add(bob);
    }
    state.nearby_mask = selected.nearby_mask;
    state.nearby_hold = selected.nearby_hold;
    state.last_angle_distance = selected.last_angle_distance;
    let render_offsets = state.smooth.step(state.targets);
    Ok(StageCameraStep {
        movement_heading,
        render_offsets,
        wave_unlocked: tracking.timer < 1
            && frame.stage_state == 1
            && frame.wave_lock
            && frame.wave_gate_open,
    })
}
