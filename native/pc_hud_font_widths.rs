//! Signed advance table read by PC 00444830 at executable VA 0046e950.
use crate::pc_level_data::pe_offset;

pub fn original_font_widths(exe: &[u8]) -> Result<[i8; 64], String> {
    let at = pe_offset(exe, 0x0046e950)?;
    let bytes = exe.get(at..at + 64).ok_or("short PC font width table")?;
    Ok(std::array::from_fn(|index| bytes[index] as i8))
}
