//! Translation of FFORCE.EXE 004043d0, the PC camera target selector.
//!
//! The caller supplies focus and actor state from the stage frame. Integer
//! trigonometry comes from the supplied executable through pc_collision_math.

use crate::pc_collision_math::{cos, enemy_angle_and_distance, sin};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CameraActor {
    pub actor_type: i16,
    pub health: i16,
    pub x: i32,
    pub z: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TargetSelectionInput {
    pub stage_index: i32,
    pub player_count: i32,
    pub single_player_distance_flag: bool,
    pub focus_x: i32,
    pub focus_z: i32,
    pub focus_spread: i32,
    pub heading: i16,
    pub first_player_x: i32,
    pub first_player_z: i32,
    pub actors: [CameraActor; 6],
    pub nearby_mask: i32,
    pub nearby_hold: i32,
    pub pitch_override: i32,
    /// Last `00c7504c` value, retained if no live enemy is scanned.
    pub last_angle_distance: i32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TargetSelectionOutput {
    /// `00c6d31c`, target X in 16.16 stage units.
    pub x: i32,
    /// `00c6d324`, target height in 16.16 stage units.
    pub y: i32,
    /// `00c6d328`, target Z in 16.16 stage units.
    pub z: i32,
    /// `00c74cf2`.
    pub pitch: i16,
    /// `00c6622c`, bits 2–7 correspond to actors 2–7.
    pub nearby_mask: i32,
    /// `00c6d320`, frames retaining the nearby camera setting.
    pub nearby_hold: i32,
    /// `00c7504c`, side effect of angle helper 00430f60.
    pub last_angle_distance: i32,
}

/// The liveness check at 00437430 for first-level actors 2–7.
pub fn actor_live(actor: CameraActor) -> bool {
    actor.actor_type != -1 && actor.health > 0
}

pub fn select_target(
    exe: &[u8],
    input: &TargetSelectionInput,
) -> Result<TargetSelectionOutput, String> {
    let angle_index = ((i32::from(input.heading) >> 5) & 0x7ff) as usize;
    let radius =
        if input.stage_index != 0xe && input.player_count == 1 && input.single_player_distance_flag
        {
            0x800
        } else {
            input.focus_spread.wrapping_add(0x500)
        };
    let x = input
        .focus_x
        .wrapping_add(sin(exe, angle_index)?.wrapping_mul(radius));
    let z = input
        .focus_z
        .wrapping_sub(cos(exe, angle_index)?.wrapping_mul(radius));

    let mut nearby_mask = input.nearby_mask;
    let mut last_angle_distance = input.last_angle_distance;
    for (slot, actor) in input.actors.iter().copied().enumerate() {
        let bit = 1_i32 << (slot + 2);
        if !actor_live(actor) {
            nearby_mask &= !bit;
            continue;
        }
        let angle = enemy_angle_and_distance(
            exe,
            input.first_player_x >> 16,
            input.first_player_z >> 16,
            actor.x >> 16,
            actor.z >> 16,
        )?;
        last_angle_distance = angle.approximate_distance;
        let relative = (angle.angle_u16 as i16).wrapping_sub(input.heading);
        let near_front_or_back =
            (-0x1800 < relative && relative < 0x1800) || (relative > 0x6800 || relative < -0x6800);
        if last_angle_distance < 0x180 && near_front_or_back {
            nearby_mask |= bit;
        }
        let outside_range = last_angle_distance > 0x200;
        let side_angle =
            (0x1c00 < relative && relative < 0x6400) || (-0x6400 < relative && relative < -0x1c00);
        if outside_range || side_angle {
            nearby_mask &= !bit;
        }
    }

    let mut nearby_hold = input.nearby_hold;
    let (mut y, mut pitch) = if nearby_mask == 0 && nearby_hold < 1 && input.pitch_override >= 0 {
        (0xfec0_0000_u32 as i32, 0xc00_i16)
    } else {
        if nearby_mask == 0 {
            if nearby_hold > 0 {
                nearby_hold -= 1;
            }
        } else {
            nearby_hold = 0x3c;
        }
        if input.stage_index == 0xe {
            (0xfec0_0000_u32 as i32, 0xe00_i16)
        } else {
            (0xfe40_0000_u32 as i32, 0x1200_i16)
        }
    };
    if input.pitch_override > 0 {
        y = 0xfec0_0000_u32 as i32;
        pitch = input.pitch_override as i16;
    }
    Ok(TargetSelectionOutput {
        x,
        y,
        z,
        pitch,
        nearby_mask,
        nearby_hold,
        last_angle_distance,
    })
}
