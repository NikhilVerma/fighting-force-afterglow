//! PC 0044a930 score buffer and 00444e80 numeric HUD glyph placement.

use crate::pc_hud_font::{text_packets, FontDescriptor, GlyphPacket};
use crate::pc_level_data::pe_offset;

/// 0044a930 writes five space-suppressed decimal columns and one final digit.
pub fn format_score(score: i32) -> Result<[u8; 6], String> {
    if !(0..=999_999).contains(&score) {
        return Err(format!("PC six-column score needs checking for {score}"));
    }
    let mut digits = [b'0'; 6];
    let mut value = score;
    for index in (0..6).rev() {
        digits[index] = b'0' + (value % 10) as u8;
        value /= 10;
    }
    let mut seen = false;
    for digit in digits.iter_mut().take(5) {
        if *digit != b'0' { seen = true; }
        if !seen { *digit = b' '; }
    }
    // 0044a930 writes literal 0x30 to the final column, without reading
    // the units digit. Original score awards are normally multiples of ten.
    digits[5] = b'0';
    Ok(digits)
}

/// Source `0046e9e0`: current digit × 10 plus the next byte's low nibble.
pub fn numeric_advances(exe: &[u8]) -> Result<[i8; 100], String> {
    let at = pe_offset(exe, 0x0046_e9e0)?;
    let bytes = exe.get(at..at + 100).ok_or("short PC numeric advance table")?;
    Ok(std::array::from_fn(|index| bytes[index] as i8))
}

/// The unscaled 00444e80 glyph stream. It uses the same digit descriptors
/// as 00444830, with a pair-dependent advance instead of the text width table.
pub fn numeric_packets(
    text: &[u8], mut x: i32, y: i32, font_base: usize,
    doubled: bool, descriptors: &[FontDescriptor], widths: &[i8],
    advances: &[i8; 100],
) -> Result<Vec<GlyphPacket>, String> {
    let mut packets = Vec::new();
    for (index, &ascii) in text.iter().enumerate() {
        if ascii == b' ' {
            x += 6;
            continue;
        }
        if !ascii.is_ascii_digit() {
            return Err(format!("PC numeric HUD byte {ascii} is not a digit"));
        }
        packets.extend(text_packets(&[ascii], x, y, font_base, doubled, descriptors, widths)
            .map_err(str::to_string)?);
        let next = text.get(index + 1).copied().unwrap_or(0);
        x += i32::from(advances[usize::from(ascii - b'0') * 10 + usize::from(next & 0x0f)]);
    }
    Ok(packets)
}
