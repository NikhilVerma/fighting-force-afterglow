//! PC `0044b1c0` textured logo quad used by the front menu.

use crate::pc_background_packet::BackgroundVertex;
use crate::pc_hud_font::{FontDescriptor, GlyphPacket};

pub fn logo_packet(
    x: i32, y: i32, descriptor: FontDescriptor, doubled: bool,
) -> GlyphPacket {
    let width = i32::from(descriptor.width) * if doubled { 2 } else { 1 };
    let height = i32::from(descriptor.height);
    let [u0, u1, v0, v1] = descriptor.uv;
    let vertex = |px: i32, py: i32, u: f32, v: f32| BackgroundVertex {
        x: px as f32, y: py as f32,
        z: f32::from_bits(0x38d1_b717), reciprocal_depth: 1.0,
        diffuse: 0xffff_ffff, specular: 0xff00_0000, u, v,
    };
    GlyphPacket { page: descriptor.page, flags: descriptor.flags,
        vertices: [
            vertex(x, y, u0, v0),
            vertex(x + width, y, u1, v0),
            vertex(x + width, y + height, u1, v1),
            vertex(x, y + height, u0, v1),
        ],
    }
}
