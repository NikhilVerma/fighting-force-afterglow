//! PC street branches:00408070 (32A) and00408090 (32B).
//! Stage identity selects the recovered heading origin; focus, target choice
//! and smoothing retain their common game-wide owners.
use crate::{
    pc_camera::select_focus,
    pc_camera_target::{select_target, TargetSelectionInput},
    pc_stage_camera::{StageCameraFrame, StageCameraState, StageCameraStep},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Branch { A, B }

pub fn tick(state: &mut StageCameraState, exe: &[u8], frame: &StageCameraFrame,
    branch: Branch) -> Result<StageCameraStep, String> {
    if !(1..=2).contains(&frame.player_count) {
        return Err("PC player count must be one or two".into());
    }
    let movement_heading = state.smooth.heading;
    let [p0, p1] = frame.players;
    state.focus = select_focus(state.focus, p0.health > 0,
        frame.player_count == 2 && p1.health > 0, p0.x, p0.z, p1.x, p1.z);
    let (stage_index, origin) = match branch {
        Branch::A => (8, -0x0600_0000_i32),
        Branch::B => (9, -0x0200_0000_i32),
    };
    // SUB wraps at32bits, SAR precedes truncation to signed16 (AX).
    state.targets.heading = (origin.wrapping_sub(state.focus.x) >> 13) as i16;
    let target = select_target(exe, &TargetSelectionInput {
        stage_index, player_count: frame.player_count as i32,
        single_player_distance_flag: frame.single_player_distance_flag,
        focus_x: state.focus.x, focus_z: state.focus.z,
        focus_spread: state.focus.spread, heading: state.smooth.heading,
        first_player_x: p0.x, first_player_z: p0.z, actors: frame.enemies,
        nearby_mask: state.nearby_mask, nearby_hold: state.nearby_hold,
        pitch_override: frame.pitch_override, last_angle_distance: state.last_angle_distance,
    })?;
    state.targets.x = target.x;
    state.targets.y = target.y;
    state.targets.z = target.z;
    state.targets.pitch = target.pitch;
    state.nearby_mask = target.nearby_mask;
    state.nearby_hold = target.nearby_hold;
    state.last_angle_distance = target.last_angle_distance;
    Ok(StageCameraStep { movement_heading,
        render_offsets: state.smooth.step(state.targets), wave_unlocked: false })
}
