//! Stage 41/42 camera callback PC 004081f0, composed with shared camera rules.
use crate::pc_camera::select_focus;
use crate::pc_camera_target::{select_target, TargetSelectionInput};
use crate::pc_collision_math::enemy_angle_and_distance;
use crate::pc_stage_camera::{StageCameraFrame, StageCameraState, StageCameraStep};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SubwayCameraContext {
    /// PC campaign index 12 or 13, selecting Stage 41 or 42.
    pub campaign_index: i32,
    /// 00c5de60: above one selects the train-side camera anchor.
    pub respawn_count: i32,
    /// 00c5b578: any nonzero byte selects source X=0x1800, else0x1000.
    pub selected_side: i8,
}

/// Call after source focus selection/actor updates and before rendering.
/// This wrapper selects focus from the supplied actors just like the other
/// StageCameraState tick owners. All persistent data stays in `state` so a
/// normal snapshot preserves the response accumulators and nearby hold.
pub fn tick(
    state: &mut StageCameraState,
    exe: &[u8],
    frame: &StageCameraFrame,
    context: SubwayCameraContext,
) -> Result<StageCameraStep, String> {
    if !(1..=2).contains(&frame.player_count) {
        return Err("PC player count must be one or two".into());
    }
    if !matches!(context.campaign_index, 12 | 13) {
        return Err("subway camera requires PC campaign index 12 or 13".into());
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
    // Source subtracts as a dword, shifts, truncates to short, then performs
    // the final short subtraction. Preserve that order near angle wrapping.
    let heading = (0x1300_0000i32.wrapping_sub(state.focus.x) >> 13) as i16;
    state.targets.heading = heading.wrapping_sub(heading >> 3);
    let selected = select_target(
        exe,
        &TargetSelectionInput {
            stage_index: context.campaign_index,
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
    state.targets.x = selected.x.clamp(0x1000_0000, 0x1800_0000);
    state.targets.y = selected.y;
    state.targets.z = selected.z;
    state.targets.pitch = selected.pitch;
    state.nearby_mask = selected.nearby_mask;
    state.nearby_hold = selected.nearby_hold;
    state.last_angle_distance = selected.last_angle_distance;
    if context.respawn_count > 1 {
        let anchor_x = if context.selected_side == 0 {
            0x1000
        } else {
            0x1800
        };
        let angle = enemy_angle_and_distance(
            exe,
            anchor_x,
            0xe00,
            state.focus.x >> 16,
            state.focus.z >> 16,
        )?;
        state.targets.heading = (angle.angle_u16 as i16).wrapping_sub(i16::MIN);
        state.targets.x = anchor_x << 16;
        state.targets.z = 0x0e00_0000;
        state.last_angle_distance = angle.approximate_distance;
    }
    let render_offsets = state.smooth.step(state.targets);
    Ok(StageCameraStep {
        movement_heading,
        render_offsets,
        wave_unlocked: false,
    })
}
