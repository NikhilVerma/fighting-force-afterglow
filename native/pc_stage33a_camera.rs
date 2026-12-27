//! Source004080e0 street camera with shared focus, target and smoothing owners.
use crate::{
    pc_camera::select_focus,
    pc_camera_target::{select_target, TargetSelectionInput},
    pc_collision_math::sin,
    pc_stage_camera::{StageCameraFrame, StageCameraState, StageCameraStep},
    pc_stage_control::PlayerGate,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CameraEffects {
    pub pitch_override: i32,
}

pub fn tick(
    state: &mut StageCameraState,
    effects: &mut CameraEffects,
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
    let players = PlayerGate {
        player_count: frame.player_count as i32,
        positions: [(p0.x, p0.z), (p1.x, p1.z)],
        health: [p0.health, p1.health],
    };
    let default_heading = ((-0x03000000_i32).wrapping_sub(state.focus.x) >> 13) as i16;
    state.targets.heading = if !players.crossed_z(0x12000000) {
        default_heading
    } else if players.past_x(-0x06000000) {
        0x4000_i16.wrapping_sub((state.focus.z.wrapping_sub(0x16800000) >> 13) as i16)
    } else {
        //00404080(0): solo uses strict >, co-op ignores dead players.
        let past_right = if frame.player_count == 1 {
            p0.x > 0
        } else {
            !(p0.health > 0 && p0.x < 0) && !(p1.health > 0 && p1.x < 0)
        };
        if past_right {
            ((state.focus.z.wrapping_sub(0x16800000) >> 13) as i16).wrapping_sub(0x4000)
        } else {
            default_heading
        }
    };
    let target = select_target(
        exe,
        &TargetSelectionInput {
            stage_index: 11,
            player_count: frame.player_count as i32,
            single_player_distance_flag: frame.single_player_distance_flag,
            focus_x: state.focus.x,
            focus_z: state.focus.z,
            focus_spread: state.focus.spread,
            heading: state.smooth.heading,
            first_player_x: p0.x,
            first_player_z: p0.z,
            actors: frame.enemies,
            nearby_mask: state.nearby_mask,
            nearby_hold: state.nearby_hold,
            pitch_override: effects.pitch_override,
            last_angle_distance: state.last_angle_distance,
        },
    )?;
    state.targets.x = target.x;
    state.targets.y = target.y;
    state.targets.z = target.z;
    state.targets.pitch = target.pitch;
    state.nearby_mask = target.nearby_mask;
    state.nearby_hold = target.nearby_hold;
    state.last_angle_distance = target.last_angle_distance;
    if state.targets.x > 0x03000000 {
        let excess = state.targets.x.wrapping_sub(0x03000000);
        state.targets.x = 0x03000000;
        let index = (((state.targets.heading as i32) >> 5).wrapping_add(0x200) & 0x7ff) as usize;
        state.targets.z = state
            .targets
            .z
            .wrapping_sub(sin(exe, index)?.wrapping_mul(excess >> 15));
    }
    effects.pitch_override = if state.targets.z > -0x0c800000 && state.targets.z < -0x01900000 {
        0x200
    } else {
        0
    };
    Ok(StageCameraStep {
        movement_heading,
        render_offsets: state.smooth.step(state.targets),
        wave_unlocked: false,
    })
}
