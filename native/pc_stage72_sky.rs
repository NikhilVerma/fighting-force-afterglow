//!447840 and446C60/446DC0/446EB0 packet construction before424ED0.
//!Native viewport clipping consumes these quads; no source clip/register buffer.
use crate::pc_background_packet::BackgroundVertex;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Upper,
    Texture,
    Lower,
}
#[derive(Clone, Debug)]
pub struct Packet {
    pub layer: Layer,
    pub vertices: [BackgroundVertex; 4],
}
fn quad(layer: Layer, rect: [f32; 4], uv: [f32; 4], colors: [u32; 4], scale: [f32; 2]) -> Packet {
    let [x0, y0, x1, y1] = rect;
    let [u0, v0, u1, v1] = uv;
    let vertex = |x: f32, y: f32, u: f32, v: f32, color: u32| BackgroundVertex {
        x: x * scale[0],
        y: y * scale[1],
        z: f32::from_bits(0x3f7fff58),
        reciprocal_depth: f32::from_bits(0x37800d56),
        diffuse: color | 0xff000000,
        specular: 0xff000000,
        u,
        v,
    };
    Packet {
        layer,
        vertices: [
            vertex(x0, y0, u0, v0, colors[0]),
            vertex(x1, y0, u1, v0, colors[1]),
            vertex(x1, y1, u1, v1, colors[2]),
            vertex(x0, y1, u0, v1, colors[3]),
        ],
    }
}
///`projection_center_y` is4256E0's currentC67708 output (sky_horizon),
///not an independently invented camera or a copied Stage72 clock.
pub fn packets(
    offset: i32,
    projection_center_y: i32,
    heading: i16,
    fill_color: u32,
    scale: [f32; 2],
) -> Vec<Packet> {
    let horizon = (offset >> 9)
        .wrapping_add(64)
        .wrapping_add(projection_center_y);
    let mut out = Vec::new();
    if horizon.wrapping_sub(128) > 0 {
        let top = horizon.wrapping_sub(256).min(0);
        //446DC0 adds two to the caller's h-126 endpoint.
        out.push(quad(
            Layer::Upper,
            [0., top as f32, 320., horizon.wrapping_sub(126) as f32 + 2.],
            [0.; 4],
            [0, 0, fill_color, fill_color],
            scale,
        ));
    }
    let scroll = ((i32::from(heading) >> 5) + 0x100) as u32;
    let origin = (scroll & 255) as i32;
    let half = ((scroll as i32 >> 1) & 128) as f32;
    let uvs = [
        [
            1. / 256.,
            (half + 1.) / 256.,
            255. / 256.,
            (half + 128.) / 256.,
        ],
        [
            1. / 256.,
            (129. - half) / 256.,
            255. / 256.,
            (256. - half) / 256.,
        ],
        [
            1. / 256.,
            (half + 1.) / 256.,
            255. / 256.,
            (half + 128.) / 256.,
        ],
    ];
    for (index, uv) in uvs.into_iter().enumerate() {
        let left = origin + (index as i32 - 1) * 256;
        out.push(quad(
            Layer::Texture,
            [
                left as f32,
                horizon.wrapping_sub(128) as f32,
                (left + 256) as f32,
                horizon as f32 + 2.,
            ],
            uv,
            [0xffffffff; 4],
            scale,
        ));
    }
    //446EB0's caller endpoint256 receives the same two-pixel extension.
    out.push(quad(
        Layer::Lower,
        [0., horizon as f32, 320., 258.],
        [0.; 4],
        [0; 4],
        scale,
    ));
    out
}
