//! PC `00447e10 -> 00424ed0` stage-zero type-5 background packet.
//!
//! `00428600` supplies the final width-minus-one and height-minus-one
//! viewport bounds. `00447e10` makes four vertices, and `00424ed0` scales
//! them before submitting a six-index fan to Direct3D.

pub const BACKGROUND_INDICES: [u16; 6] = [0, 1, 2, 0, 2, 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackgroundVertex {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub reciprocal_depth: f32,
    pub diffuse: u32,
    pub specular: u32,
    pub u: f32,
    pub v: f32,
}

/// The stage-zero path sets both UVs to zero. `color` is PC `0060d54c`.
pub fn stage_zero_background(right: f32, bottom: f32, color: u32) -> [BackgroundVertex; 4] {
    let diffuse = color | 0xff00_0000;
    let mut vertices = [BackgroundVertex {
        x: 0.0,
        y: 0.0,
        z: f32::from_bits(0x3f7f_ff58),
        reciprocal_depth: f32::from_bits(0x3780_0d56),
        diffuse,
        specular: 0xff00_0000,
        u: 0.0,
        v: 0.0,
    }; 4];
    vertices[1].x = right;
    vertices[2].x = right;
    vertices[2].y = bottom;
    vertices[3].y = bottom;
    vertices
}

/// PC `00446c60/00446dc0` output after `00424ed0` clips to the 320x240
/// logical viewport and applies the display's screen scale.
#[derive(Clone, Debug)]
pub struct SkyDraw {
    pub texture_page: Option<u16>,
    pub vertices: [BackgroundVertex; 4],
}

/// `004256e0`: camera pitch drives `DAT_00c67708`. The x87 `__ftol` path
/// truncates toward zero under the game's control word.
pub fn sky_horizon(pitch: i16) -> i32 {
    let angle = ((-i32::from(pitch) >> 5) & 0x7ff) * 0x168;
    let radians = f64::from(angle)
        * f64::from_bits(0x3f40_0200_4008_0100)
        * f64::from(f32::from_bits(0x3c8e_fa35));
    (radians.tan() * 256.0 + 120.0).trunc() as i32
}

fn clipped_sky_quad(
    rect: [f32; 4],
    uv: [f32; 4],
    colors: [u32; 4],
    scale: [f32; 2],
    bounds: [f32; 2],
    texture_page: Option<u16>,
) -> Option<SkyDraw> {
    let [x0, y0, x1, y1] = rect;
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let left = x0.max(0.0);
    let top = y0.max(0.0);
    let right = x1.min(bounds[0] / scale[0]);
    let bottom = y1.min(bounds[1] / scale[1]);
    if right <= left || bottom <= top {
        return None;
    }
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let [u0, v0, u1, v1] = uv;
    let u_left = lerp(u0, u1, (left - x0) / (x1 - x0));
    let u_right = lerp(u0, u1, (right - x0) / (x1 - x0));
    let v_top = lerp(v0, v1, (top - y0) / (y1 - y0));
    let v_bottom = lerp(v0, v1, (bottom - y0) / (y1 - y0));
    let vertex = |x: f32, y: f32, u: f32, v: f32, diffuse: u32| BackgroundVertex {
        x: x * scale[0],
        y: y * scale[1],
        z: f32::from_bits(0x3f7f_ff58),
        reciprocal_depth: f32::from_bits(0x3780_0d56),
        diffuse: diffuse | 0xff00_0000,
        specular: 0xff00_0000,
        u,
        v,
    };
    Some(SkyDraw {
        texture_page,
        vertices: [
            vertex(left, top, u_left, v_top, colors[0]),
            vertex(right, top, u_right, v_top, colors[1]),
            vertex(right, bottom, u_right, v_bottom, colors[2]),
            vertex(left, bottom, u_left, v_bottom, colors[3]),
        ],
    })
}

/// `00446f90`: an optional horizon fill followed by three repeating strips
/// from STG11.PDT at PC texture slot 0x11. The EXE constants at 0045e9b0..
/// 0045e9c0 are 128, -128, 1/256, -1/256, and -2 respectively.
pub fn stage_zero_sky(
    horizon: i32,
    heading: i16,
    fill_color: u32,
    scale: [f32; 2],
    bounds: [f32; 2],
) -> Vec<SkyDraw> {
    let mut draws = Vec::new();
    if horizon > 128 {
        if let Some(fill) = clipped_sky_quad(
            [0.0, (horizon - 288) as f32, 320.0, (horizon - 128) as f32],
            [0.0; 4],
            [0, 0, fill_color, fill_color],
            scale,
            bounds,
            None,
        ) {
            draws.push(fill);
        }
    }
    let scroll = ((i32::from(heading) >> 5) + 0xa0) as u32;
    let origin = (scroll & 0xff) as i32;
    let half = ((scroll as i32 >> 1) & 0x80) as f32;
    let lower = (horizon - 128) as f32;
    let upper = horizon as f32;
    let uv_rects = [
        [
            1.0 / 256.0,
            (half + 1.0) / 256.0,
            255.0 / 256.0,
            (half + 128.0) / 256.0,
        ],
        [
            1.0 / 256.0,
            (129.0 - half) / 256.0,
            255.0 / 256.0,
            (256.0 - half) / 256.0,
        ],
        [
            1.0 / 256.0,
            (half + 1.0) / 256.0,
            255.0 / 256.0,
            (half + 128.0) / 256.0,
        ],
    ];
    for (index, uv) in uv_rects.into_iter().enumerate() {
        let left = (origin + (index as i32 - 1) * 256) as f32;
        if let Some(strip) = clipped_sky_quad(
            [left, lower, left + 256.0, upper + 2.0],
            uv,
            [0xffff_ffff; 4],
            scale,
            bounds,
            Some(17),
        ) {
            draws.push(strip);
        }
    }
    draws
}
