//! PC `0044a6f0`'s player SPECIAL MOD trail for callback mode 2.
//!
//! The caller supplies `0043a750`'s joint-zero world point. This boundary
//! owns the actor's trail counter and the 18 mutable MOD vertex rows.

use crate::pc_collision_math::{cos, enemy_angle_and_distance, sin};
use crate::pc_transform_reset::{RESET_BYTES, TRANSFORM_ROW_BYTES};

const ROWS: usize = 18;

fn put_triplet(row: &mut [u8], xyz: [i16; 3]) {
    for (axis, value) in xyz.into_iter().enumerate() {
        row[axis * 2..axis * 2 + 2].copy_from_slice(&value.to_le_bytes());
    }
}

fn advance_rows(
    rows: &mut [u8],
    counter: i16,
    leading: [i16; 3],
    trailing: [i16; 3],
    step: i16,
    mode: i16,
) -> Result<(i16, i16), String> {
    if rows.len() < RESET_BYTES {
        return Err("PC SPECIAL transform has fewer than 18 rows".into());
    }
    if counter <= 0 {
        return Err("PC SPECIAL motion requires an active trail counter".into());
    }
    if counter == 1 {
        for pair in rows[..RESET_BYTES].chunks_exact_mut(2 * TRANSFORM_ROW_BYTES) {
            put_triplet(&mut pair[..TRANSFORM_ROW_BYTES], leading);
            put_triplet(&mut pair[TRANSFORM_ROW_BYTES..], trailing);
        }
    } else {
        for row in 0..ROWS - 2 {
            let next = (row + 2) * TRANSFORM_ROW_BYTES;
            let current = row * TRANSFORM_ROW_BYTES;
            rows.copy_within(next..next + 6, current);
        }
        put_triplet(&mut rows[16 * TRANSFORM_ROW_BYTES..], leading);
        put_triplet(&mut rows[17 * TRANSFORM_ROW_BYTES..], trailing);
    }
    if (counter >> 2) > 7 {
        Ok((0, 0))
    } else {
        Ok((counter.wrapping_add(step), mode))
    }
}

/// The PC 0044a6f0 mode-1 trail follows a joint-4 attack point. Its two
/// vertices straddle the direction computed by 00430f60 and the original
/// sine/cosine tables; the caller supplies 00438fb0's world point.
pub fn advance_mode_one(
    exe: &[u8],
    rows: &mut [u8],
    counter: i16,
    actor_position: [i32; 3],
    joint_four_world: [i32; 3],
) -> Result<(i16, i16), String> {
    let dx = joint_four_world[0].wrapping_sub(actor_position[0]) >> 16;
    let dy = joint_four_world[1].wrapping_sub(actor_position[1]) >> 16;
    let dz = joint_four_world[2].wrapping_sub(actor_position[2]) >> 16;
    let direction = enemy_angle_and_distance(exe, 0, 0, dx, dz)?.angle_u16;
    let index = (usize::from(direction) >> 5) & 0x7ff;
    let sine = sin(exe, index)?;
    let cosine = cos(exe, index)?;
    let leading = [
        dx.wrapping_add(sine >> 9) as i16,
        dy as i16,
        dz.wrapping_sub(cosine >> 9) as i16,
    ];
    let trailing = [
        leading[0].wrapping_sub((sine.wrapping_mul(0xc0) >> 16) as i16),
        leading[1],
        leading[2].wrapping_add((cosine.wrapping_mul(0xc0) >> 16) as i16),
    ];
    advance_rows(rows, counter, leading, trailing, 1, 1)
}

/// Mode 2 is selected by the observed flagged Hawk `00410350` callback.
/// Counter 1 fills nine pairs; subsequent ticks shift the first 16 rows
/// forward, then append two vertices. The fourth word of every row survives.
pub fn advance_mode_two(
    rows: &mut [u8],
    counter: i16,
    actor_position: [i32; 3],
    actor_height: i32,
    joint_zero_world: [i32; 3],
) -> Result<(i16, i16), String> {
    let delta: [i16; 3] = std::array::from_fn(|axis| {
        (joint_zero_world[axis].wrapping_sub(actor_position[axis]) >> 16) as i16
    });
    let height = (actor_height >> 16) as i16;
    let trailing = [
        ((i32::from(delta[0]) * 5) >> 3) as i16,
        height.wrapping_add(((i32::from(delta[1].wrapping_sub(height)) * 5) >> 3) as i16),
        ((i32::from(delta[2]) * 5) >> 3) as i16,
    ];
    advance_rows(rows, counter, delta, trailing, 2, 2)
}

/// PC 0044f634: trail style (+0x64), rather than movement speed, selects age step.
pub fn trail_age_step(exe: &[u8], style: u16) -> Result<i16, String> {
    let at = crate::pc_level_data::pe_offset(exe, 0x0046efd0 + u32::from(style) * 4)?;
    let row = exe.get(at..at+2).ok_or("short PC trail timing table")?;
    Ok(i16::from_le_bytes([row[0], row[1]]))
}
