//! PC font width calculation `0044aeb0` for menu/score text placement.

use crate::pc_level_data::pe_offset;

pub fn text_width(exe: &[u8], text: &[u8]) -> Result<i32, String> {
    let mut width = 0;
    for &glyph in text.iter().take_while(|&&glyph| glyph != 0) {
        if glyph == b' ' || glyph == b'?' {
            width += 6;
            continue;
        }
        let index = if glyph < b'A' { i32::from(glyph) - 0x16 }
                    else { i32::from(glyph) - 0x41 };
        if index < 0 { return Err(format!("PC font width index {index} before table")); }
        let at = pe_offset(exe, 0x0046_ea68 + index as u32)?;
        let advance = *exe.get(at).ok_or("short PC font width table")? as i8;
        width += 1 + i32::from(advance);
    }
    Ok(width)
}
