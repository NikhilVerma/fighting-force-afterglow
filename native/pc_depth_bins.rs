//! The 65,536-entry depth bucket table built by FFORCE.EXE 00424a50.
//!
//! The x87 loop starts with 1.0 and subtracts index * (-1/65536) after
//! storing each entry, so entry i uses 1 + i(i-1)/(2*65536). The quotient
//! truncates toward zero through 004535d0. This integer form is exact for
//! the supplied PC table, including all change boundaries.

pub fn build_depth_bins() -> Vec<i16> {
    (0..65536_i64)
        .map(|index| {
            let denominator = 131072 + index * (index - 1);
            ((1024 * 131072) / denominator) as i16
        })
        .collect()
}
