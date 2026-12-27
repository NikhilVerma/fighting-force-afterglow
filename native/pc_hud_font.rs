//! PC `00444830 -> 00432880 -> 00424aa0` HUD glyph packets.

use crate::pc_background_packet::{BackgroundVertex, BACKGROUND_INDICES};

#[derive(Clone, Copy, Debug)]
pub struct FontDescriptor {
    pub uv: [f32; 4],
    pub width: i16,
    pub height: i16,
    pub flags: i16,
    pub page: i16,
}

#[derive(Clone, Copy, Debug)]
pub struct GlyphPacket {
    pub page: i16,
    pub flags: i16,
    pub vertices: [BackgroundVertex; 4],
}

#[derive(Clone, Copy, Debug)]
pub struct GlyphIndexedDraw {
    pub page: i16,
    pub flags: i16,
    pub vertices: [BackgroundVertex; 4],
    pub indices: [u16; 6],
}

/// `00424aa0` inserts at the head of each depth bucket; `00424bc0` walks
/// buckets in ascending order and each bucket's linked list in LIFO order.
pub fn sort_queued_glyphs(
    packets: &[GlyphPacket],
    depth_bins: &[i16],
) -> Result<Vec<GlyphPacket>, &'static str> {
    let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); 1024];
    for (index, packet) in packets.iter().enumerate() {
        let maximum = packet.vertices.iter().fold(0.0_f32, |a, v| a.max(v.z));
        let table_index = (f64::from(maximum) * 65535.0).trunc() as usize;
        let bin = *depth_bins
            .get(table_index)
            .ok_or("glyph depth exceeds PC table")?;
        if !(0..1024).contains(&bin) {
            return Err("glyph depth bin exceeds draw list");
        }
        buckets[bin as usize].push(index);
    }
    let mut ordered = Vec::with_capacity(packets.len());
    for bucket in buckets {
        for index in bucket.into_iter().rev() {
            ordered.push(packets[index]);
        }
    }
    Ok(ordered)
}

/// The viewport-contained type-6 path of `00424ed0 -> 004046c0`.
/// Clipped glyphs require the separate original polygon clip path.
pub fn submit_queued_glyphs(
    ordered: &[GlyphPacket],
    scale_x: f32,
    scale_y: f32,
    right: f32,
    bottom: f32,
) -> Result<Vec<GlyphIndexedDraw>, &'static str> {
    let mut draws = Vec::with_capacity(ordered.len());
    for packet in ordered {
        let mut vertices = packet.vertices;
        for vertex in &mut vertices {
            vertex.x *= scale_x;
            vertex.y *= scale_y;
            if vertex.x < 0.0 || vertex.x > right || vertex.y < 0.0 || vertex.y > bottom {
                return Err("glyph crosses viewport clip boundary");
            }
        }
        draws.push(GlyphIndexedDraw {
            page: packet.page,
            flags: packet.flags,
            vertices,
            indices: BACKGROUND_INDICES,
        });
    }
    Ok(draws)
}

/// PC `00432880`; lowercase is converted to uppercase before indexing.
pub fn glyph_index(mut ascii: u8) -> usize {
    if ascii.is_ascii_lowercase() {
        ascii -= 0x20;
    }
    if matches!(ascii, b'[' | b']' | b'{' | b'}') {
        ascii = b' ';
    }
    match ascii {
        b'?' => 0x1e,
        b'.' => 0x1f,
        b'(' => 0x20,
        b')' => 0x21,
        b'$' => 0x23,
        b'%' => 0x24,
        b'^' => 0x25,
        b'-' => 0x33,
        b',' => 0x34,
        b'\'' => 0x35,
        b'!' => 0x36,
        b'_' => 0x37,
        b'<' => 0x38,
        b'#' => 0x39,
        b'=' => 0x3a,
        b'0'..=b'9' => (ascii - 10) as usize,
        _ => ascii.saturating_sub(b'A') as usize,
    }
}

/// Build the unscaled type-6 packets. `00424aa0` either queues or submits
/// them immediately according to `005ec4dc`; the HUD present path sets it.
pub fn text_packets(
    text: &[u8],
    mut x: i32,
    y: i32,
    font_base: usize,
    doubled: bool,
    descriptors: &[FontDescriptor],
    widths: &[i8],
) -> Result<Vec<GlyphPacket>, &'static str> {
    let mut packets = Vec::new();
    for &ascii in text {
        if ascii == b' ' {
            x += 6;
            continue;
        }
        let glyph = glyph_index(ascii);
        let descriptor = *descriptors
            .get(font_base + glyph * 2)
            .ok_or("font descriptor exceeds PC PDT table")?;
        let advance = *widths.get(glyph).ok_or("glyph width exceeds PC table")? as i32 + 1;
        let width = i32::from(descriptor.width) * if doubled { 2 } else { 1 };
        let x1 = x + width;
        let y1 = y + i32::from(descriptor.height);
        let [u0, u1, v0, v1] = descriptor.uv;
        let corner = |px: i32, py: i32, u: f32, v: f32| BackgroundVertex {
            x: px as f32,
            y: py as f32,
            z: f32::from_bits(0x38d1_b717),
            reciprocal_depth: f32::from_bits(0x3f7f_ff58),
            diffuse: 0xffff_ffff,
            specular: 0xff00_0000,
            u,
            v,
        };
        packets.push(GlyphPacket {
            page: descriptor.page,
            flags: descriptor.flags,
            vertices: [
                corner(x, y, u0, v0),
                corner(x1, y, u1, v0),
                corner(x1, y1, u1, v1),
                corner(x, y1, u0, v1),
            ],
        });
        x += advance;
    }
    Ok(packets)
}
