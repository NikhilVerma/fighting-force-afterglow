//! The PC 00443a20 hand matrix used before an actor's carried MOD draw.
//!
//! The input is the copied 0x238-byte render pose. Its hand matrices can be
//! older than the animation angles projected for the body on this frame.

use crate::pc_collision_math::{cos, sin};
use crate::pc_scene_matrix::SceneMatrix;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HeldModelAdjustment {
    /// Six signed words at 00c61fc0 + (model_id - 0x1dc) * 12.
    pub words: [i16; 6],
}

fn fixed_matrix(pose: &[u8], left_hand: bool) -> Result<SceneMatrix, String> {
    // 00443a20 points local_18 at pose+0x34: right first, then left at +4.
    let at = if left_hand { 4 } else { 0x34 };
    let source = pose.get(at..at + 48).ok_or("short PC hand pose matrix")?;
    let mut matrix = [[0.0_f32; 4]; 3];
    for (index, cell) in matrix.iter_mut().flatten().enumerate() {
        let word = i32::from_le_bytes(source[index * 4..index * 4 + 4]
            .try_into().unwrap());
        // 004019a0 -> 00401010: FILD i32, FMUL 1/65536, FSTP f32.
        *cell = (word as f64 / 65536.0) as f32;
    }
    Ok(SceneMatrix(matrix))
}

pub(crate) fn rotate_z(matrix: &mut SceneMatrix, exe: &[u8], angle: i32) -> Result<(), String> {
    let index = ((angle / 32) & 0x7ff) as usize;
    let s = sin(exe, index)? as f64 / 32768.0;
    let c = cos(exe, index)? as f64 / 32768.0;
    for row in &mut matrix.0 {
        let x = row[0] as f64;
        let y = row[1] as f64;
        row[1] = (y * c - x * s) as f32;
        row[0] = (y * s + x * c) as f32;
    }
    Ok(())
}

/// 00443a20: load the hand matrix through 004019a0, lower by 12 world units,
/// rotate Y by 0x1800, then apply the model's six-word adjustment table.
pub fn held_model_matrix(
    exe: &[u8], pose: &[u8], left_hand: bool,
    adjustment: HeldModelAdjustment,
) -> Result<SceneMatrix, String> {
    let mut matrix = fixed_matrix(pose, left_hand)?;
    matrix.translate([0, -12 * 65536, 0]);
    matrix.rotate_y(exe, 0x1800).map_err(str::to_string)?;
    let [x_turn, z_turn, y_turn, x, y, z] = adjustment.words;
    if z_turn != 0 { rotate_z(&mut matrix, exe, -(z_turn as i32))?; }
    if y_turn != 0 { matrix.rotate_y(exe, y_turn as i32).map_err(str::to_string)?; }
    if x_turn != 0 { matrix.rotate_x(exe, x_turn as i32).map_err(str::to_string)?; }
    matrix.translate([(x as i32) << 16, (y as i32) << 16, (z as i32) << 16]);
    Ok(matrix)
}
