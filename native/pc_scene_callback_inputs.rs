//! Derived inputs used by PC scene callbacks `00409e90` and `00445d70`.

use crate::pc_collision_math::enemy_angle_and_distance;
use crate::pc_level_data::pe_offset;

/// PC 00445860 samples two signed entries from the original sine table for
/// the broken CAR1 body and the two loose pieces.
pub fn final_car_motion(exe: &[u8], phase: i16) -> Result<(i32, i32), String> {
    if phase < 0 { return Err("negative PC final-car render phase".into()); }
    let sample = |byte_offset: u32| -> Result<i32, String> {
        let at = pe_offset(exe, 0x0046_7f50 + byte_offset)?;
        let word = exe.get(at..at + 2).ok_or("short PC sine table")?;
        Ok(i32::from(i16::from_le_bytes([word[0], word[1]])))
    };
    let clamped = i32::from(phase).min(2) as u32;
    // Ghidra's PTR_DAT arithmetic is in four-byte pointer units.
    let vertical = (0x28 - ((sample(clamped * 0x200)? * 0x50) >> 16)) << 16;
    let turn = sample(u32::from(phase as u16) * 0x100)? >> 2;
    Ok((vertical, turn))
}


/// The callback replaces its render-snapshot phase for the first two global
/// frames using the low 16 bits returned by PC RNG `00453610`. PC `00440bc0`
/// refreshes that snapshot from the live object before every render.
pub fn effective_animation_phase(stored: u16, frame: i32, rng_phase: u16) -> u16 {
    if frame < 2 {
        rng_phase
    } else {
        stored
    }
}

/// `00409e90` selects a signed sample at `00467f50 + (((phase+frame)&127)*32)`
/// and shifts it by three for the callback's Z translation. Ghidra displays
/// `*8` on a four-byte pointer, which means a 32-byte address stride.
pub fn animated_z_offset_fixed(exe: &[u8], phase: u16, frame: i32) -> Result<i32, String> {
    let index = ((u32::from(phase).wrapping_add(frame as u32)) & 0x7f) as u32;
    let at = pe_offset(exe, 0x0046_7f50 + index * 32)?;
    let bytes = exe.get(at..at + 2).ok_or("short PC oscillation table")?;
    Ok(i32::from(i16::from_le_bytes([bytes[0], bytes[1]])) << 3)
}

/// `00445d70` faces the player using `00430f60` on truncated world units.
pub fn facing_player_y_angle(
    exe: &[u8],
    object_x_fixed: i32,
    object_z_fixed: i32,
    player_x_fixed: i32,
    player_z_fixed: i32,
) -> Result<i16, String> {
    Ok(enemy_angle_and_distance(
        exe,
        object_x_fixed >> 16,
        object_z_fixed >> 16,
        player_x_fixed >> 16,
        player_z_fixed >> 16,
    )?
    .angle_u16 as i16)
}
