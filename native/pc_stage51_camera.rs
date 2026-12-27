//! Train-interior camera004082b0 using shared focus,target and smoothing.
use crate::{
    pc_camera::select_focus,
    pc_camera_target::{select_target, TargetSelectionInput},
    pc_collision_math::sin,
    pc_stage_camera::{StageCameraFrame, StageCameraState, StageCameraStep},
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TrainCameraEffects {
    pub shake_timer: i32,
}
impl TrainCameraEffects {
    ///0043b000 advances the shared timer before camera dispatch.
    pub fn advance_timer(&mut self) {
        if self.shake_timer > 0 {
            self.shake_timer -= 1;
        }
    }
}

/// Direct stage callback. The caller advances shared frame timers first.
pub fn tick(
    state: &mut StageCameraState,
    effects: &mut TrainCameraEffects,
    exe: &[u8],
    frame: &StageCameraFrame,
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
    let phase = (clock & 255) as usize;
    if phase == 0 && effects.shake_timer == 0 {
        effects.shake_timer = 8;
    }
    //004082d6 shifts the byte clock by4 bytes: sine-table index clock*8.
    //Both terms are truncated/added as shorts after the dword negation/shift.
    let bob = (sin(exe, phase * 8)? as i16) >> 6;
    state.targets.heading = ((state.focus.x.wrapping_neg() >> 13) as i16).wrapping_add(bob);
    let selected = select_target(
        exe,
        &TargetSelectionInput {
            stage_index: 14,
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
    state.targets.x = 0;
    state.targets.y = selected.y;
    state.targets.z = selected.z.max(-0x1f40_0000);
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
