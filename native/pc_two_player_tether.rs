//! The PC's shared-camera player-distance guard at `00437b90`.
//!
//! This is called from `0044e970` before a WALK/RUN clip request. It tests
//! whether the player's projected forward point would separate the pair by
//! more than 1024 stage units on either axis. It does not move either player.

use crate::pc_actor_spawn::ACTOR_BYTES;
use crate::pc_collision_math::{cos, sin};
use crate::pc_player_animation_choice::base_movement_slot;

fn word(row: &[u8; ACTOR_BYTES], at: usize) -> i16 {
    i16::from_le_bytes(row[at..at + 2].try_into().unwrap())
}

fn int(row: &[u8; ACTOR_BYTES], at: usize) -> i32 {
    i32::from_le_bytes(row[at..at + 4].try_into().unwrap())
}

/// Integer square-root approximation from PC `004310b0`. The original takes
/// integer X/Z coordinates; squared distances that overflow signed 32 bits
/// are outside this bounded stage-player call.
fn pc_distance(x: i32, z: i32, other_x: i32, other_z: i32) -> Result<i32, String> {
    let dx = other_x.wrapping_sub(x).wrapping_abs();
    let dz = other_z.wrapping_sub(z).wrapping_abs();
    let square = dx.wrapping_mul(dx).wrapping_add(dz.wrapping_mul(dz));
    if square < 0 {
        return Err("PC player distance squared overflow".into());
    }
    if square == 0 {
        return Ok(0);
    }
    let highest = 31 - (square as u32).leading_zeros();
    let half = (highest / 2) as i32;
    let mut estimate = half | (1 << half);
    for _ in 0..4 {
        estimate = (square / estimate).wrapping_add(estimate) >> 1;
    }
    Ok(estimate)
}

/// Whether `00437b90` requests a forced idle transition for `player`.
/// The source reads only the first two 244-byte actor rows.
pub fn outside_shared_camera_tether(
    exe: &[u8],
    actors: &[[u8; ACTOR_BYTES]; 8],
    player: usize,
    player_count: usize,
) -> Result<bool, String> {
    if player >= 2 || !(1..=2).contains(&player_count) {
        return Err("PC tether expects one of two player slots".into());
    }
    let own = &actors[player];
    let other = &actors[1 - player];
    if player_count != 2 || word(own, 0x42) < 1 || word(other, 0x42) < 1 {
        return Ok(false);
    }
    let travel = match base_movement_slot(int(own, 0x0c)) {
        0x57 => Travel::Run,
        0x52 | 0x45 => Travel::Walk,
        0x9e => Travel::Jump {
            speed: int(own, 0x24),
        },
        _ => return Ok(false),
    };
    blocks_movement(
        exe,
        [int(own, 0x28), int(own, 0x30)],
        [int(other, 0x28), int(other, 0x30)],
        word(own, 0x38) as u16,
        travel,
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Travel {
    Walk,
    Run,
    Jump { speed: i32 },
}

/// PC 00437b90 applied to the two living fighters' fixed-point X/Z positions.
/// Movement back towards the other fighter always wins over the axis limit.
pub fn blocks_movement(
    exe: &[u8],
    [x, z]: [i32; 2],
    [other_x, other_z]: [i32; 2],
    heading: u16,
    travel: Travel,
) -> Result<bool, String> {
    let forward = match travel {
        Travel::Run => 0x160,
        Travel::Walk => 0x118,
        Travel::Jump { speed } => speed,
    };
    let proposed_x = x.wrapping_add(sin(exe, usize::from(heading))?.wrapping_mul(forward));
    let proposed_z = z.wrapping_sub(cos(exe, usize::from(heading))?.wrapping_mul(forward));
    let inside = |delta| (-0x0400_0000..=0x0400_0000).contains(&delta);
    if inside(proposed_x.wrapping_sub(other_x)) && inside(proposed_z.wrapping_sub(other_z)) {
        return Ok(false);
    }
    let previous = pc_distance(x >> 16, z >> 16, other_x >> 16, other_z >> 16)?;
    let projected = pc_distance(
        proposed_x >> 16,
        proposed_z >> 16,
        other_x >> 16,
        other_z >> 16,
    )?;
    Ok(projected >= previous)
}
