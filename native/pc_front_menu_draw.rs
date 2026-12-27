//! PC `0042f3b0` front-menu overlay positions in its 320x240 coordinate space.
//! Text widths come from the original font subsystem at `0044aeb0`.

use crate::pc_menu_font::text_width;

pub const CENTER_X: i32 = 0xa0;
pub const LOGO_X: i32 = 0x60;
pub const LOGO_Y: i32 = 0x10;
pub const SELECTED_PALETTE: u32 = 0x0046_c4a8;
pub const ORDINARY_PALETTE: u32 = 0x0046_c4b8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FrontMenuText {
    pub option: usize,
    pub x: i32,
    pub y: i32,
    pub palette_va: u32,
}

/// Exactly the regular three-option draw order for `00c6d2a8 == 2`.
pub fn regular_layout(widths: &[i32], selected: usize) -> Vec<FrontMenuText> {
    let first_y = 0x8a - (widths.len() as i32) * 10;
    widths.iter().enumerate().map(|(option, width)| FrontMenuText {
        option,
        x: CENTER_X - (width >> 1),
        y: first_y + (option as i32) * 0x14,
        palette_va: if option == selected { SELECTED_PALETTE }
                    else { ORDINARY_PALETTE },
    }).collect()
}

pub fn regular_layout_for_text(
    exe: &[u8], options: &[&[u8]], selected: usize,
) -> Result<Vec<FrontMenuText>, String> {
    let widths = options.iter().map(|text| text_width(exe, text))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(regular_layout(&widths, selected))
}
