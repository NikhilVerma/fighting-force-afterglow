//! Gradient GAMEFONT packets from PC `00444a20` menu text submission.

use crate::pc_background_packet::BackgroundVertex;
use crate::pc_hud_font::{glyph_index, FontDescriptor, GlyphPacket};
use crate::pc_level_data::pe_offset;
use crate::pc_menu_font::text_width;

fn signed(byte: u8) -> i32 { i32::from(byte as i8) }

fn color(red: i32, green: i32, blue: i32) -> u32 {
    red.wrapping_add(0x1ff0).wrapping_mul(0x80000) as u32
        | green.wrapping_add(0x10).wrapping_mul(0x800) as u32
        | blue.wrapping_mul(8).wrapping_add(0x80) as u32
        | 0xff00_0000
}

/// `palette` is the twelve-byte selected/ordinary ramp at `0046c4a8/b8`.
pub fn gradient_text_packets(
    exe: &[u8], text: &[u8], mut x: i32, y: i32,
    palette: [u8; 12], font_base: usize, doubled: bool,
    descriptors: &[FontDescriptor],
) -> Result<Vec<GlyphPacket>, String> {
    let total = text_width(exe, text)?;
    if total == 0 { return Ok(Vec::new()); }
    let mut pen = 0;
    let mut packets = Vec::new();
    let mut carry = [signed(palette[0]), signed(palette[1]), signed(palette[2]),
        signed(palette[6]), signed(palette[7]), signed(palette[8])];
    for &ascii in text.iter().take_while(|&&ascii| ascii != 0) {
        if ascii == b' ' {
            pen += 6;
            x += 6;
            continue;
        }
        let glyph = glyph_index(ascii);
        let descriptor = *descriptors.get(font_base + glyph * 2)
            .ok_or("PC menu font descriptor exceeds PDT table")?;
        let width = i32::from(descriptor.width) * if doubled { 2 } else { 1 };
        let height = i32::from(descriptor.height);
        let interpolate = |from: usize, to: usize| -> i32 {
            (signed(palette[from]) +
                (signed(palette[to]) - signed(palette[from])) * pen / total) as i8 as i32
        };
        let top_right = [interpolate(0, 3), interpolate(1, 4), interpolate(2, 5)];
        let bottom_right = [interpolate(6, 9), interpolate(7, 10), interpolate(8, 11)];
        let top_start = color(carry[0], carry[1], carry[2]);
        let top_end = color(top_right[0], top_right[1], top_right[2]);
        let bottom_start = color(carry[3], carry[4], carry[5]);
        let bottom_end = color(bottom_right[0], bottom_right[1], bottom_right[2]);
        let [u0, u1, v0, v1] = descriptor.uv;
        let vertex = |px: i32, py: i32, diffuse: u32, u: f32, v: f32| BackgroundVertex {
            x: px as f32, y: py as f32,
            z: f32::from_bits(0x38d1_b717),
            reciprocal_depth: f32::from_bits(0x3f7f_ff58),
            diffuse, specular: 0xff00_0000, u, v,
        };
        packets.push(GlyphPacket { page: descriptor.page,
            flags: descriptor.flags,
            vertices: [
                vertex(x, y, top_start, u0, v0),
                vertex(x + width, y, top_end, u1, v0),
                vertex(x + width, y + height, bottom_end, u1, v1),
                vertex(x, y + height, bottom_start, u0, v1),
            ],
        });
        carry = [top_right[0], top_right[1], top_right[2],
            bottom_right[0], bottom_right[1], bottom_right[2]];
        // The glyph loop uses a separate table at 0046e950. For `?`, this
        // differs from the 0046ea68 total-width scan; preserve that offset.
        let advance_at = pe_offset(exe, 0x0046_e950 + glyph as u32)?;
        let advance = 1 + i32::from(*exe.get(advance_at)
            .ok_or("short PC glyph advance table")? as i8);
        pen += advance;
        x += advance;
    }
    Ok(packets)
}
