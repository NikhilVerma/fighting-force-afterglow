//! Source text submission for the PC Stage FE Options callback `0042fc30`.
//!
//! This boundary preserves the original strings, logical 320x240 placement,
//! and selected-row color phase. The surrounding street, sliders, and final
//! depth queue are separate Stage FE presentation work.

use crate::pc_collision_math::sin;
use crate::pc_front_options::FrontOptions;
use crate::pc_background_packet::BackgroundVertex;
use crate::pc_frontend_font_draw::gradient_text_packets;
use crate::pc_frontend_draw_queue::FrontSpriteSource;
use crate::pc_frontend_text::FrontendTextCatalog;
use crate::pc_hud_font::{text_packets, FontDescriptor, GlyphPacket};
use crate::pc_hud_font_widths::original_font_widths;
use crate::pc_level_data::pe_offset;
use crate::pc_menu_font::text_width;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OptionsTextRow {
    pub row: usize,
    pub x: i32,
    pub y: i32,
    pub text: Vec<u8>,
    pub selected: bool,
}

fn line(text: &FrontendTextCatalog, index: usize) -> Result<&[u8], String> {
    text.line(index).ok_or_else(|| format!("PC Options language line {index} missing"))
}

fn exe_string(exe: &[u8], va: u32) -> Result<Vec<u8>, String> {
    let start = pe_offset(exe, va)?;
    let rest = exe.get(start..).ok_or("PC Options string pointer outside image")?;
    let len = rest.iter().position(|&byte| byte == 0)
        .ok_or("unterminated PC Options string")?;
    Ok(rest[..len].to_vec())
}

fn team_value(exe: &[u8], choice: u32, language: usize) -> Result<Vec<u8>, String> {
    if choice > 1 || language > 2 {
        return Err("PC Options team setting or language outside source table".into());
    }
    let at = pe_offset(exe, 0x0046_c4c8 + ((language * 2) as u32 + choice) * 4)?;
    let ptr = u32::from_le_bytes(exe.get(at..at + 4)
        .ok_or("short PC Options team text pointer")?.try_into().unwrap());
    exe_string(exe, ptr)
}

fn centered(exe: &[u8], text: &[u8]) -> Result<i32, String> {
    Ok(0xa0 - (text_width(exe, text)? >> 1))
}

/// `0042fc30` normal English layout. Cheat rows and translated language
/// layouts have their own executable indices and are kept out of this
/// checked first path.
pub fn normal_english_rows(
    exe: &[u8], text: &FrontendTextCatalog, options: &FrontOptions,
) -> Result<Vec<OptionsTextRow>, String> {
    if options.cheat_flags & 2 != 0 {
        return Err("PC Options cheat-row draw layout is not joined".into());
    }
    if options.difficulty > 2 || options.selected < 0 || options.selected >= 7 {
        return Err("PC Options row or difficulty outside source layout".into());
    }
    let mut difficulty = line(text, 69)?.to_vec();
    difficulty.push(b' ');
    difficulty.extend_from_slice(line(text, 70 + options.difficulty as usize)?);
    let values = [
        difficulty,
        line(text, 84)?.to_vec(),
        line(text, 85)?.to_vec(),
        line(text, 73)?.to_vec(),
        line(text, 83)?.to_vec(),
        line(text, 87)?.to_vec(),
        line(text, 88)?.to_vec(),
    ];
    let mut rows = Vec::with_capacity(8);
    for (row, value) in values.into_iter().enumerate() {
        let width = text_width(exe, &value)?;
        // `0042ff79` centers each volume label against a width extended by
        // 0x40 for the slider. Integer half-width shifts the text left 0x20.
        let centered_x = 0xa0 - ((width + if row == 1 || row == 2 { 0x40 } else { 0 }) >> 1);
        rows.push(OptionsTextRow {
            row, x: centered_x, y: 0x80 - 7 * 0xc + row as i32 * 0x12,
            text: value, selected: options.selected as usize == row,
        });
        if row == 5 {
            rows.push(OptionsTextRow {
                row, x: (width - (width >> 1)) + 0xaa,
                y: 0x80 - 7 * 0xc + row as i32 * 0x12,
                text: team_value(exe, options.team_choice, 0)?,
                selected: options.selected as usize == row,
            });
        }
    }
    Ok(rows)
}

fn selected_palette(exe: &[u8], phase: u16) -> Result<[u8; 12], String> {
    let phases = [usize::from(phase), (usize::from(phase) + 0x200) & 0x7ff,
        usize::from(phase.wrapping_sub(0x200)) & 0x7ff,
        usize::from(phase.wrapping_sub(0x400)) & 0x7ff];
    let mut palette = [0; 12];
    for (band, index) in phases.into_iter().enumerate() {
        let value = (sin(exe, index)? >> 11) as i8 as u8;
        palette[band * 3..band * 3 + 3].fill(value);
    }
    Ok(palette)
}

pub fn normal_english_glyphs(
    exe: &[u8], text: &FrontendTextCatalog, options: &FrontOptions,
    pre_callback_tint_phase: u16, font_base: usize,
    descriptors: &[FontDescriptor],
) -> Result<Vec<GlyphPacket>, String> {
    let title = line(text, 68)?;
    let widths = original_font_widths(exe)?;
    let mut glyphs = text_packets(title, centered(exe, title)?, 0x14,
        font_base, false, descriptors, &widths).map_err(str::to_string)?;
    let ordinary = [0xf8; 12];
    let selected = selected_palette(exe, pre_callback_tint_phase)?;
    for row in normal_english_rows(exe, text, options)? {
        glyphs.extend(gradient_text_packets(exe, &row.text, row.x, row.y,
            if row.selected { selected } else { ordinary },
            font_base, false, descriptors)?);
    }
    Ok(glyphs)
}

/// `004460c0` submits a narrow fill (type 7) followed by the full track
/// (type 5) for each volume row. UV fields are unused by these solid quads.
pub fn normal_english_volume_bars(
    exe: &[u8], text: &FrontendTextCatalog, options: &FrontOptions,
    alternate_bar_color: bool,
) -> Result<Vec<GlyphPacket>, String> {
    let mut packets = Vec::with_capacity(4);
    for (line_index, y, value) in [
        (84, 64, options.settings_word >> 24),
        (85, 81, (options.settings_word >> 16) & 0xff),
    ] {
        let width = text_width(exe, line(text, line_index)?)? + 0x40;
        let x = (width >> 1) + 0x68;
        let vertex = |x: i32, y: i32, z: f32, diffuse: u32| BackgroundVertex {
            x: x as f32, y: y as f32, z, reciprocal_depth: 1.0,
            diffuse, specular: 0, u: 0.0, v: 0.0,
        };
        if value >> 2 > 0 {
            let end = x + (value >> 2) as i32 + 1;
            let color = if alternate_bar_color { 0x40 } else { 0xff };
            let bright = if alternate_bar_color { 0xff } else { 0xffff00 };
            packets.push(GlyphPacket { page: -1, flags: 4, vertices: [
                vertex(x + 1, y + 1, f32::from_bits(0x38d1_b717), color),
                vertex(end, y + 1, f32::from_bits(0x38d1_b717), bright),
                vertex(end, y + 5, f32::from_bits(0x38d1_b717), bright),
                vertex(x + 1, y + 5, f32::from_bits(0x38d1_b717), color),
            ] });
        }
        packets.push(GlyphPacket { page: -1, flags: 4, vertices: [
            vertex(x, y, f32::from_bits(0x3951_b717), 0),
            vertex(x + 0x42, y, f32::from_bits(0x3951_b717), 0),
            vertex(x + 0x42, y + 6, f32::from_bits(0x3951_b717), 0),
            vertex(x, y + 6, f32::from_bits(0x3951_b717), 0),
        ] });
    }
    Ok(packets)
}

/// Preserve `0042fc30` submission order through the shared depth queue.
/// Each volume row submits its fill and track before its label; `00424aa0`
/// reverses packets within a depth bucket, so flattening all text first
/// changes both the draw order and the solid/text render-state sequence.
pub fn normal_english_ordered_packets(
    exe: &[u8], text: &FrontendTextCatalog, options: &FrontOptions,
    pre_callback_tint_phase: u16, font_base: usize,
    descriptors: &[FontDescriptor],
) -> Result<Vec<(GlyphPacket, FrontSpriteSource)>, String> {
    let glyphs = normal_english_glyphs(exe, text, options,
        pre_callback_tint_phase, font_base, descriptors)?;
    let bars = normal_english_volume_bars(exe, text, options, false)?;
    let rows = normal_english_rows(exe, text, options)?;
    let count_glyphs = |line: &[u8]| line.iter().take_while(|&&byte| byte != 0)
        .filter(|&&byte| byte != b' ').count();
    let title_count = count_glyphs(line(text, 68)?);
    let title = glyphs.get(..title_count)
        .ok_or("PC Options title glyph count disagrees with source text")?;
    let mut result = Vec::with_capacity(glyphs.len() + bars.len());
    result.extend(title.iter().copied()
        .map(|glyph| (glyph, FrontSpriteSource::OrdinaryType6)));
    let mut glyph_at = title_count;
    let mut bar_at = 0;
    for row in rows {
        if row.row == 1 || row.row == 2 {
            let value = if row.row == 1 { options.settings_word >> 24 }
                else { (options.settings_word >> 16) & 0xff };
            if value >> 2 > 0 {
                result.push((*bars.get(bar_at).ok_or("missing PC Options slider fill")?,
                    FrontSpriteSource::SliderFillType7));
                bar_at += 1;
            }
            result.push((*bars.get(bar_at).ok_or("missing PC Options slider track")?,
                FrontSpriteSource::SliderTrackType5));
            bar_at += 1;
        }
        let count = count_glyphs(&row.text);
        result.extend(glyphs.get(glyph_at..glyph_at + count)
            .ok_or("PC Options row glyph count disagrees with source text")?.iter().copied()
            .map(|glyph| (glyph, FrontSpriteSource::GradientType8)));
        glyph_at += count;
    }
    if glyph_at != glyphs.len() || bar_at != bars.len() {
        return Err("PC Options text/bar packet count disagrees with source rows".into());
    }
    Ok(result)
}
