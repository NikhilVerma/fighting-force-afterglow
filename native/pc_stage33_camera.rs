//! Stage33 camera004080b0: source heading and lower target-Z bound.
//! Stage identity selects the recovered heading origin; focus, target choice
//! and smoothing retain their common game-wide owners.
use crate::{
    pc_camera::select_focus,
    pc_camera_target::{select_target, TargetSelectionInput},
    pc_stage_camera::{StageCameraFrame, StageCameraState, StageCameraStep},
};

pub fn tick(state: &mut StageCameraState, exe: &[u8], frame: &StageCameraFrame,
) -> Result<StageCameraStep, String> {
    if !(1..=2).contains(&frame.player_count) {
        return Err("PC player count must be one or two".into());
    }
    let movement_heading = state.smooth.heading;
    let [p0, p1] = frame.players;
    state.focus = select_focus(state.focus, p0.health > 0,
        frame.player_count == 2 && p1.health > 0, p0.x, p0.z, p1.x, p1.z);
    state.targets.heading = (state.focus.x.wrapping_neg() >> 13) as i16;
    let target = select_target(exe, &TargetSelectionInput {
        stage_index:10, player_count: frame.player_count as i32,
        single_player_distance_flag: frame.single_player_distance_flag,
        focus_x: state.focus.x, focus_z: state.focus.z,
        focus_spread: state.focus.spread, heading: state.smooth.heading,
        first_player_x: p0.x, first_player_z: p0.z, actors: frame.enemies,
        nearby_mask: state.nearby_mask, nearby_hold: state.nearby_hold,
        pitch_override: frame.pitch_override, last_angle_distance: state.last_angle_distance,
    })?;
    state.targets.x = target.x;
    state.targets.y = target.y;
    state.targets.z = target.z.max(-0x1ef0_0000);
    state.targets.pitch = target.pitch;
    state.nearby_mask = target.nearby_mask;
    state.nearby_hold = target.nearby_hold;
    state.last_angle_distance = target.last_angle_distance;
    Ok(StageCameraStep { movement_heading,
        render_offsets: state.smooth.step(state.targets), wave_unlocked: false })
}
