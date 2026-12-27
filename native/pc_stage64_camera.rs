//! PC00408630: hover-bike tracking or a scripted point, then shared targeting.
use crate::{
    pc_camera::select_focus,
    pc_camera_target::{select_target, TargetSelectionInput},
    pc_collision_math::{sin, enemy_angle_and_distance},
    pc_hover_bike_camera::{CameraItem, HoverBikeTracking},
    pc_stage_camera::{StageCameraFrame, StageCameraState, StageCameraStep},
};

/// The tracking timer is the source's shared pitch/hold value. Script commands
/// write that same state before this callback; an active target leaves it alone.
pub fn tick(
    state: &mut StageCameraState, exe: &[u8], frame: &StageCameraFrame,
    tracking: &mut HoverBikeTracking, items: &[CameraItem; 64], clock: u32,
    scripted_target: Option<[i32; 2]>,
) -> Result<StageCameraStep, String> {
    if !(1..=2).contains(&frame.player_count) {
        return Err("PC player count must be one or two".into());
    }
    let movement_heading = state.smooth.heading;
    let [p0, p1] = frame.players;
    state.focus = select_focus(state.focus, p0.health > 0,
        frame.player_count == 2 && p1.health > 0, p0.x, p0.z, p1.x, p1.z);
    let bob = if let Some(point) = scripted_target {
        // Unlike Stage61, 00408630 passes both point coordinates as full ints.
        let bearing = enemy_angle_and_distance(exe, point[0], point[1],
            state.focus.x >> 16, state.focus.z >> 16)?;
        state.targets.heading = bearing.angle_u16 as i16;
        state.last_angle_distance = bearing.approximate_distance;
        true
    } else {
        let fallback = i16::MIN.wrapping_sub((state.focus.x >> 13) as i16);
        let tracked = tracking.track_nearby(exe, [state.focus.x, state.focus.z], items, fallback)?;
        state.targets.heading = tracked.heading;
        if let Some(distance) = tracked.angle_distance { state.last_angle_distance = distance; }
        tracking.timer < 1
    };
    let selected = select_target(exe, &TargetSelectionInput {
        stage_index: 18, player_count: frame.player_count as i32,
        single_player_distance_flag: frame.single_player_distance_flag,
        focus_x: state.focus.x, focus_z: state.focus.z, focus_spread: state.focus.spread,
        heading: movement_heading, first_player_x: p0.x, first_player_z: p0.z,
        actors: frame.enemies, nearby_mask: state.nearby_mask, nearby_hold: state.nearby_hold,
        pitch_override: tracking.timer, last_angle_distance: state.last_angle_distance,
    })?;
    state.targets.x = selected.x;
    state.targets.y = selected.y;
    state.targets.z = selected.z.min(0x0dc00000);
    state.targets.pitch = selected.pitch;
    if bob { state.targets.y = state.targets.y.wrapping_add(
        sin(exe, ((clock & 255) * 8) as usize)?.wrapping_mul(0x40)); }
    state.nearby_mask = selected.nearby_mask;
    state.nearby_hold = selected.nearby_hold;
    state.last_angle_distance = selected.last_angle_distance;
    Ok(StageCameraStep { movement_heading,
        render_offsets: state.smooth.step(state.targets), wave_unlocked: false })
}
