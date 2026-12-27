//! PC frustum gate 004020e0 / 004016a0 for model callbacks.
//!
//! Both source modes use the translated matrix's X and Z values and compare
//! their ratio with 64-bit EXE constants. The original normal-mode values
//! are zero minimum Z and a strict 1.5 horizontal ratio.

use crate::pc_level_data::pe_offset;

fn exe_f64(exe: &[u8], va: u32) -> Result<f64, String> {
    let at = pe_offset(exe, va)?;
    let bytes: [u8; 8] = exe.get(at..at + 8)
        .ok_or("short PC visibility constant")?.try_into().unwrap();
    Ok(f64::from_le_bytes(bytes))
}

/// `matrix_mode == 0` selects 004016a0; any other mode uses 004020e0's
/// alternate matrix and constants. `matrix` is the selected current matrix.
pub fn visible(exe: &[u8], matrix: [[f32; 4]; 3], matrix_mode: i32)
    -> Result<bool, String>
{
    let (depth_va, ratio_va) = if matrix_mode == 0 {
        (0x0045_e014, 0x0045_e018)
    } else {
        (0x0045_e03c, 0x0045_e040)
    };
    let depth = f64::from(matrix[2][3]);
    let horizontal = f64::from(matrix[0][3]);
    let ratio = (horizontal / depth).abs();
    // The x87 `fcomp; fnstsw ax; test ah,1` branch accepts C0=1. C0 is
    // also set for unordered 0/0, so the PC returns visible at the origin.
    Ok(depth >= exe_f64(exe, depth_va)?
        && (ratio.is_nan() || ratio < exe_f64(exe, ratio_va)?))
}
