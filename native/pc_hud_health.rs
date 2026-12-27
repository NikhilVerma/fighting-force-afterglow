//! PC `00449ad0 -> 004463c0 -> 00424ed0` player health packet boundary.

use crate::pc_background_packet::{BackgroundVertex, BACKGROUND_INDICES};

#[derive(Clone, Copy, Debug)]
pub struct HealthInput {
    pub kind: i16,
    pub health: i16,
    pub displayed_health: i16,
    pub maximum_health: i16,
    pub flash: bool,
    pub x: i16,
    pub y: i16,
    pub scale_x: f32,
    pub scale_y: f32,
    pub descriptor_uv: [f32; 4],
    pub descriptor_width: i16,
    pub descriptor_height: i16,
    pub descriptor_flags: u16,
    pub descriptor_page: i16,
}

#[derive(Clone, Copy, Debug)]
pub struct HealthDraw {
    /// The PC texture descriptor page; -1 means the untextured fill.
    pub page: i16,
    pub flags: u16,
    pub vertices: [BackgroundVertex; 4],
    pub indices: [u16; 6],
}

fn quad(
    input: HealthInput,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    z_bits: u32,
    left_color: u32,
    right_color: u32,
    page: i16,
) -> HealthDraw {
    let [u0, u1, v0, v1] = input.descriptor_uv;
    let corner = |x: i32, y: i32, diffuse: u32, u: f32, v: f32| BackgroundVertex {
        x: (x as f32) * input.scale_x,
        y: (y as f32) * input.scale_y,
        z: f32::from_bits(z_bits),
        reciprocal_depth: 1.0,
        diffuse,
        specular: 0xff00_0000,
        u,
        v,
    };
    HealthDraw {
        page,
        flags: if page < 0 { 0 } else { input.descriptor_flags },
        vertices: [
            corner(x0, y0, left_color, u0, v0),
            corner(x1, y0, right_color, u1, v0),
            corner(x1, y1, right_color, u1, v1),
            corner(x0, y1, left_color, u0, v1),
        ],
        indices: BACKGROUND_INDICES,
    }
}

// Both player sides use the same units. A large health pool halves the
// horizontal scale for both the background and the displayed fill.
fn scaled_widths(maximum: i16, displayed: i16) -> (i32, i32, bool) {
    let half = (maximum >> 2) > 128;
    let shift = if half { 3 } else { 2 };
    (i32::from(maximum) >> shift, i32::from(displayed) >> shift, half)
}

pub fn health_bar_width(maximum: i16) -> usize {
    scaled_widths(maximum, maximum).0.max(0) as usize
}

/// `004463c0` divides quarter-health into 8-point background cells. The
/// display's final x/y scale is supplied by `00428600`.
pub fn health_draws(input: HealthInput) -> Vec<HealthDraw> {
    let (quarter_max, quarter_displayed, half_scale) =
        scaled_widths(input.maximum_health, input.displayed_health);
    let cell_count = (quarter_max >> 3).max(0) as usize;
    let x = i32::from(input.x);
    let y = i32::from(input.y);
    let mut draws = Vec::with_capacity(cell_count + 1);
    for cell in 0..cell_count {
        let left = x + (cell as i32) * 8;
        draws.push(quad(
            input,
            left,
            y,
            left + i32::from(input.descriptor_width),
            y + i32::from(input.descriptor_height),
            0x3951_b717,
            0xffff_ffff,
            0xffff_ffff,
            input.descriptor_page,
        ));
    }
    let (left_color, right_color) = health_palette(input,half_scale);
    draws.push(quad(
        input,
        x,
        y + 2,
        x + quarter_displayed,
        y + 6,
        0x38d1_b717,
        left_color,
        right_color,
        -1,
    ));
    draws
}

fn health_palette(input:HealthInput,half_scale:bool)->(u32,u32){
if input.flash {
        if input.kind == 0x35 {
            (0x0000_00ff, 0xffff_00ff)
        } else {
            (0xff40_4000, 0xffff_ff00)
        }
    } else if input.kind == 0x35 {
        (0x0000_00ff, 0xffff_80ff)
    } else {
        (
            if half_scale { 0xff00_8000 } else { 0xff80_0000 },
            0xffff_ff80,
        )
    }
}

///00446720 is a separate right-anchored source callback: cells advance left,
///UVs retain their source orientation, and fill endpoint colors reverse.
pub fn health_draws_right(input:HealthInput)->Vec<HealthDraw>{
    let (maximum, displayed, half) = scaled_widths(input.maximum_health, input.displayed_health);
    let cells=(maximum>>3).max(0)as usize;
    let x=i32::from(input.x);let y=i32::from(input.y);
    let mut draws=Vec::with_capacity(cells+1);
    for cell in 0..cells{
        let left=x-(cell as i32+1)*8;
        draws.push(quad(input,left,y,left+i32::from(input.descriptor_width),y+i32::from(input.descriptor_height),
            0x3951_b717,0xffff_ffff,0xffff_ffff,input.descriptor_page));
    }
    let(left,right)=health_palette(input,half);
    draws.push(quad(input,x-displayed,y+2,x,y+6,0x38d1_b717,right,left,-1));
    draws
}
