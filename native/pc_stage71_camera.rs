//! Stage71 camera004088d0 with shared focus,target and smoothing.
use crate::{
    pc_camera::select_focus,
    pc_camera_target::{select_target, TargetSelectionInput},
    pc_stage_camera::{StageCameraFrame, StageCameraState, StageCameraStep},
};

/// Direct stage callback. The caller advances shared frame timers first.
pub fn tick(
    state: &mut StageCameraState,
    exe: &[u8],
    frame: &StageCameraFrame,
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
    // Original dword subtraction wraps before arithmetic shift and short store.
    state.targets.heading = (-0x0180_0000i32).wrapping_sub(state.focus.x).wrapping_shr(13) as i16;
    let selected = select_target(
        exe,
        &TargetSelectionInput {
            stage_index: 22,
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
    //4088D0 clamps target depth AFTER4043D0 and BEFORE its sole404200.
    state.targets.z=state.targets.z.max(-0x19a0_0000);
    let render_offsets = state.smooth.step(state.targets);
    Ok(StageCameraStep {
        movement_heading,
        render_offsets,
        wave_unlocked: false,
    })
}
