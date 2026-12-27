//! PC `0044a6c0` transform-table reset used by flagged `00410210`.

pub const TRANSFORM_ROW_BYTES: usize = 8;
pub const RESET_ROWS: usize = 18;
pub const RESET_BYTES: usize = TRANSFORM_ROW_BYTES * RESET_ROWS;

/// The caller resolves the PC transform-table index to its mutable row data.
/// Each of 18 rows has its first three 16-bit fields cleared; its final
/// 16-bit field and all following rows are retained.
pub fn reset_transform_rows(bytes: &mut [u8]) -> Result<(), String> {
    if bytes.len() < RESET_BYTES {
        return Err(format!(
            "PC 0044a6c0 needs {RESET_BYTES} transform bytes, got {}",
            bytes.len()
        ));
    }
    for row in bytes[..RESET_BYTES].chunks_exact_mut(TRANSFORM_ROW_BYTES) {
        row[..6].fill(0);
    }
    Ok(())
}
