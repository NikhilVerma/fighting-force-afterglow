//! Stage FE upper sky fill from PC `00447a10 -> 00446dc0 -> 00424ed0`.
//!
//! This is the default menu branch when both `0046bc60/0046bc70` are zero.
//! The scrolling sky quad can be fully outside the viewport while this fill
//! remains visible. RGB555 conversion belongs to the original sky resource.

use crate::pc_background_packet::{sky_horizon, BackgroundVertex, BACKGROUND_INDICES};

#[derive(Clone, Debug, PartialEq)]
pub struct FrontSkyFill {
    pub vertices: [BackgroundVertex; 4],
    pub indices: [u16; 6],
}

/// `00429b10` places this color in `0060d540` from the first STGFE.PDT word.
pub fn sky_fill_rgb(sky_word: u16) -> u32 {
    let word = u32::from(sky_word);
    ((word & 0x3e0 | (word & 0x1f) << 13) << 6) | ((word >> 7) & 0xf8)
}

/// Produce the visible portion of `00446dc0`'s logical (0,0)-(320,horizon-256)
/// rectangle. The helper adds two logical units to the lower edge before
/// `00424ed0` clips it to the 320x240 viewport. The four output corners use
/// the original clipped polygon order: lower-left, upper-left, upper-right,
/// lower-right. UVs are zero because the packet selects no texture.
pub fn default_menu_upper_fill(
    pitch: i16,
    sky_word: u16,
    scale: [f32; 2],
    screen_bounds: [f32; 2],
) -> Option<FrontSkyFill> {
    let horizon = sky_horizon(pitch);
    if horizon <= 256 { return None; }
    let original_bottom = (horizon - 256 + 2) as f32;
    let logical_right = 320.0_f32.min(screen_bounds[0] / scale[0]);
    let logical_bottom = 240.0_f32.min(screen_bounds[1] / scale[1]).min(original_bottom);
    if logical_right <= 0.0 || logical_bottom <= 0.0 { return None; }
    let full_color = sky_fill_rgb(sky_word);
    let proportion = logical_bottom / original_bottom;
    let bottom_color = [16, 8, 0].into_iter().fold(0xff00_0000_u32, |value, shift| {
        let channel = ((full_color >> shift) & 0xff) as f32;
        value | ((channel * proportion).trunc() as u32) << shift
    });
    let vertex = |x: f32, y: f32, diffuse: u32| BackgroundVertex {
        x: x * scale[0], y: y * scale[1],
        z: f32::from_bits(0x3f7f_ff58),
        reciprocal_depth: f32::from_bits(0x3780_0d56),
        diffuse, specular: 0xff00_0000,
        u: 0.0, v: 0.0,
    };
    let vertices = if logical_bottom < original_bottom {
        // `004046c0` clips the lower edge and returns the new lower-left first.
        [vertex(0.0, logical_bottom, bottom_color),
         vertex(0.0, 0.0, 0xff00_0000),
         vertex(logical_right, 0.0, 0xff00_0000),
         vertex(logical_right, logical_bottom, bottom_color)]
    } else {
        // An entirely visible type-7 rectangle retains source corner order.
        [vertex(0.0, 0.0, 0xff00_0000),
         vertex(logical_right, 0.0, 0xff00_0000),
         vertex(logical_right, logical_bottom, full_color | 0xff00_0000),
         vertex(0.0, logical_bottom, full_color | 0xff00_0000)]
    };
    Some(FrontSkyFill {
        vertices,
        indices: BACKGROUND_INDICES,
    })
}

/// `00447a10` Stage FE case 0x1a submits one scrolling `00446c60`
/// rectangle after the upper fill. Its PC texture page is 17.
pub fn default_menu_sky_strip(
    camera_x: i32,
    yaw: i16,
    pitch: i16,
    scale: [f32; 2],
    screen_bounds: [f32; 2],
) -> Option<[BackgroundVertex; 4]> {
    let horizon = sky_horizon(pitch);
    let scroll = ((camera_x >> 8)
        .wrapping_add(i32::from(yaw).wrapping_mul(-0x400))
        .wrapping_add(-0x200000)) >> 16;
    let x0 = (-scroll) as f32;
    let y0 = (horizon - 0x100) as f32;
    let x1 = (0x100 - scroll) as f32;
    let y1 = (horizon + 2) as f32; // `00446c60`: +2 helper edge
    let left = x0.max(0.0);
    let top = y0.max(0.0);
    let right = x1.min(320.0).min(screen_bounds[0] / scale[0]);
    let bottom = y1.min(240.0).min(screen_bounds[1] / scale[1]);
    if left >= right || top >= bottom { return None; }
    let uv_at = |coordinate: f32, start: f32, end: f32| -> f32 {
        let low = f32::from_bits(0x3b80_0000);
        let high = f32::from_bits(0x3f7f_0000);
        low + (high - low) * ((coordinate - start) / (end - start))
    };
    let u_left = uv_at(left, x0, x1);
    let u_right = uv_at(right, x0, x1);
    let v_top = uv_at(top, y0, y1);
    let v_bottom = uv_at(bottom, y0, y1);
    let vertex = |x: f32, y: f32, u: f32, v: f32| BackgroundVertex {
        x: x * scale[0], y: y * scale[1],
        z: f32::from_bits(0x3f7f_ff58),
        reciprocal_depth: f32::from_bits(0x3780_0d56),
        diffuse: 0xffff_ffff, specular: 0xff00_0000, u, v,
    };
    // `004046c0` puts an inserted lower-left corner first when the bottom
    // edge crosses the viewport. Otherwise it retains the type-6 source
    // corner order, even when the upper edge is clipped.
    if bottom < y1 {
        Some([vertex(left, bottom, u_left, v_bottom),
              vertex(left, top, u_left, v_top),
              vertex(right, top, u_right, v_top),
              vertex(right, bottom, u_right, v_bottom)])
    } else {
        Some([vertex(left, top, u_left, v_top),
              vertex(right, top, u_right, v_top),
              vertex(right, bottom, u_right, v_bottom),
              vertex(left, bottom, u_left, v_bottom)])
    }
}
