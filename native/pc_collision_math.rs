//! Integer angle and distance helpers from PC FUN_00430ff0 and FUN_00431080.
//!
//! FUN_00430ff0 writes its approximate distance to DAT_00c7504c while
//! returning an 11-bit angle. We return both values to avoid hidden state.

use crate::pc_level_data::pe_offset;

const ANGLE_XOR_TABLE_VA: u32 = 0x0046_d660;
const ANGLE_BASE_TABLE_VA: u32 = 0x0046_d670;
const ENEMY_ANGLE_XOR_TABLE_VA: u32 = 0x0046_d640;
const ENEMY_ANGLE_BASE_TABLE_VA: u32 = 0x0046_d650;
const SINE_TABLE_VA: u32 = 0x0046_7f50;
const COSINE_TABLE_VA: u32 = 0x0046_8350;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AngleDistance {
    pub angle_index: usize,
    pub approximate_distance: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnemyAngleDistance {
    /// 00430f60 returns a full 16-bit turn, unlike 00430ff0's 11-bit index.
    pub angle_u16: u16,
    pub approximate_distance: i32,
}

fn read_i16(exe: &[u8], va: u32) -> Result<i32, String> {
    let at = pe_offset(exe, va)?;
    let row = exe.get(at..at + 2).ok_or("short PC trigonometry table")?;
    Ok(i16::from_le_bytes([row[0], row[1]]) as i32)
}

fn read_i32(exe: &[u8], va: u32) -> Result<i32, String> {
    let at = pe_offset(exe, va)?;
    let row = exe.get(at..at + 4).ok_or("short PC angle table")?;
    Ok(i32::from_le_bytes([row[0], row[1], row[2], row[3]]))
}

pub fn sin(exe: &[u8], angle_index: usize) -> Result<i32, String> {
    read_i16(exe, SINE_TABLE_VA + ((angle_index & 0x7ff) * 2) as u32)
}

pub fn cos(exe: &[u8], angle_index: usize) -> Result<i32, String> {
    read_i16(exe, COSINE_TABLE_VA + ((angle_index & 0x7ff) * 2) as u32)
}

/// FUN_00431080 uses max(|dx|,|dz|) + floor(min(|dx|,|dz|)/2).
pub fn approximate_distance(x: i32, z: i32, target_x: i32, target_z: i32) -> i32 {
    let dx = target_x.wrapping_sub(x).wrapping_abs();
    let dz = target_z.wrapping_sub(z).wrapping_abs();
    if dz < dx {
        dx.wrapping_add(dz >> 1)
    } else {
        dz.wrapping_add(dx >> 1)
    }
}

/// FUN_00430ff0, disassembled at 0x00430ff0..0x00431078. The two small
/// quadrant tables and the returned angle are read from the supplied EXE.
pub fn angle_and_distance(
    exe: &[u8],
    x: i32,
    z: i32,
    target_x: i32,
    target_z: i32,
) -> Result<AngleDistance, String> {
    let delta_z = target_z.wrapping_sub(z);
    let delta_x = target_x.wrapping_sub(x);
    let quadrant = usize::from(delta_z < 0) + 2 * usize::from(delta_x < 0);
    let abs_z = delta_z.wrapping_abs();
    let abs_x = delta_x.wrapping_abs();
    let base = read_i32(exe, ANGLE_BASE_TABLE_VA + (quadrant * 4) as u32)?;
    let xor = read_i32(exe, ANGLE_XOR_TABLE_VA + (quadrant * 4) as u32)?;
    let (distance, ratio) = if abs_x > abs_z {
        let distance = abs_x.wrapping_add(abs_z >> 1);
        let ratio = abs_z.wrapping_shl(13) / abs_x;
        (distance, ratio ^ 0x3fff)
    } else {
        let distance = abs_z.wrapping_add(abs_x >> 1);
        let divisor = if abs_z == 0 { 1 } else { abs_z };
        (distance, abs_x.wrapping_shl(13) / divisor)
    };
    let angle_index = ((base.wrapping_add(ratio) ^ xor) >> 5 & 0x7ff) as usize;
    Ok(AngleDistance {
        angle_index,
        approximate_distance: distance,
    })
}

/// FUN_00430f60 uses the neighboring PC quadrant tables and preserves the
/// full 16-bit angle consumed by enemy facing and target scoring.
pub fn enemy_angle_and_distance(
    exe: &[u8],
    x: i32,
    z: i32,
    target_x: i32,
    target_z: i32,
) -> Result<EnemyAngleDistance, String> {
    let delta_z = target_z.wrapping_sub(z);
    let delta_x = target_x.wrapping_sub(x);
    let quadrant = usize::from(delta_z < 0) + 2 * usize::from(delta_x < 0);
    let abs_z = delta_z.wrapping_abs();
    let abs_x = delta_x.wrapping_abs();
    let base = read_i32(exe, ENEMY_ANGLE_BASE_TABLE_VA + (quadrant * 4) as u32)?;
    let xor = read_i32(exe, ENEMY_ANGLE_XOR_TABLE_VA + (quadrant * 4) as u32)?;
    let (distance, ratio) = if abs_x > abs_z {
        (
            abs_x.wrapping_add(abs_z >> 1),
            (abs_z.wrapping_shl(13) / abs_x) ^ 0x3fff,
        )
    } else {
        let divisor = if abs_z == 0 { 1 } else { abs_z };
        (
            abs_z.wrapping_add(abs_x >> 1),
            abs_x.wrapping_shl(13) / divisor,
        )
    };
    Ok(EnemyAngleDistance {
        angle_u16: (base.wrapping_add(ratio) ^ xor) as u16,
        approximate_distance: distance,
    })
}
