//! Stage61 camera00408320 with shared focus,target and smoothing.
use crate::{
    pc_camera::select_focus,
    pc_camera_target::{select_target, TargetSelectionInput},
    pc_collision_math::enemy_angle_and_distance,
    pc_scripted_sequence::ScriptedSequenceState,
    pc_stage_camera::{StageCameraFrame, StageCameraState, StageCameraStep},
};

/// Direct stage callback. The caller advances shared frame timers first.
pub fn tick(
    state: &mut StageCameraState,
    exe: &[u8],
    frame: &StageCameraFrame,
    sequence: &ScriptedSequenceState,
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
    state.targets.heading = if sequence.active {
        //00408320 truncates both sequence camera-point coordinates to shorts.
        let angle = enemy_angle_and_distance(
            exe,
            i32::from(sequence.camera_point[0] as i16),
            i32::from(sequence.camera_point[1] as i16),
            state.focus.x >> 16,
            state.focus.z >> 16,
        )?;
        state.last_angle_distance = angle.approximate_distance;
        angle.angle_u16 as i16
    } else if state.focus.x > 0x1000_0000 && state.focus.z < -0x0a00_0000 {
        ((state.focus.z.wrapping_add(0x0e00_0000) >> 13).wrapping_sub(0x4000)) as i16
    } else {
        ((0x0400_0000i32.wrapping_sub(state.focus.x)) >> 13).clamp(-0x4000, 0x4000) as i16
    };
    let selected = select_target(
        exe,
        &TargetSelectionInput {
            stage_index: 15,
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
            pitch_override: sequence.pitch_override,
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
    let render_offsets = state.smooth.step(state.targets);
    Ok(StageCameraStep {
        movement_heading,
        render_offsets,
        wave_unlocked: false,
    })
}
