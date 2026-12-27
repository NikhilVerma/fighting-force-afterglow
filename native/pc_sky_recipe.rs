//! 447A10 campaign sky dispatch and its 446F90/447480/447660/446A80 packets.
//! Optional distance fog is an explicit native presentation policy at the caller.
use crate::pc_background_packet::BackgroundVertex;
pub use crate::pc_stage72_sky::{Layer, Packet};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recipe {
    None,
    Black,
    Flat,
    Panorama,
    FullPage,
    Park { raised: bool },
    Aircraft,
    Lift,
}
impl Recipe {
    /// Campaign index, not a filename whitelist. `optional_fog` selects the
    /// source optional-fog branch; the current native renderer passes false.
    pub fn for_campaign(index: u8, optional_fog: bool) -> Result<Self, String> {
        Ok(match index {
            0 | 5 | 6 | 15 | 20 if optional_fog => Self::Flat,
            0 | 5 | 6 | 15 | 16 | 18 | 20 | 21 => Self::Panorama,
            1 => Self::None,
            2 | 3 | 22 | 24 => Self::Black,
            4 => Self::FullPage,
            7 | 10 | 12 | 13 | 14 | 19 => Self::Flat,
            8 | 9 => Self::Park { raised: true },
            11 => Self::Park { raised: false },
            17 => Self::Aircraft,
            23 => Self::Lift,
            _ => return Err(format!("unverified campaign sky index {index}")),
        })
    }
    pub fn textured(self) -> bool {
        matches!(
            self,
            Self::Panorama | Self::FullPage | Self::Park { .. } | Self::Aircraft | Self::Lift
        )
    }
}
fn quad(layer: Layer, rect: [i32; 4], uv: [f32; 4], colors: [u32; 4], scale: [f32; 2]) -> Packet {
    let [x, y, r, b] = rect;
    let [u, v, s, t] = uv;
    let vertex = |x: i32, y: i32, u: f32, v: f32, color: u32| BackgroundVertex {
        x: x as f32 * scale[0],
        y: y as f32 * scale[1],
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
            vertex(x, y, u, v, colors[0]),
            vertex(r, y, s, v, colors[1]),
            vertex(r, b, s, t, colors[2]),
            vertex(x, b, u, t, colors[3]),
        ],
    }
}
/// `aircraft_scroll` is the already-advanced presentation owner; `lift_offset`
/// is the actual Stage72 shared motion owner. Neither is a render-frame clock.
pub fn packets(
    recipe: Recipe,
    center: i32,
    heading: i16,
    gradient: u32,
    flat: u32,
    aircraft_scroll: i32,
    lift_offset: i32,
    scale: [f32; 2],
) -> Vec<Packet> {
    if recipe == Recipe::Lift {
        return crate::pc_stage72_sky::packets(lift_offset, center, heading, gradient, scale);
    }
    let mut out = Vec::new();
    match recipe {
        Recipe::None => return out,
        Recipe::Black | Recipe::Flat => {
            out.push(quad(
                Layer::Lower,
                [0, 0, 320, if recipe == Recipe::Black { 258 } else { 240 }],
                [0.; 4],
                [if recipe == Recipe::Black { 0 } else { flat }; 4],
                scale,
            ));
            return out;
        }
        _ => {}
    }
    let (h, top, gradient_top, gradient_end, color, scroll, full) = match recipe {
        Recipe::FullPage => (
            center + 192,
            center - 64,
            center - 256,
            center - 61,
            0x301820,
            i32::from(heading) >> 5,
            true,
        ),
        Recipe::Park { raised } => {
            let h = center + if raised { 24 } else { 0 };
            (
                h,
                h - 128,
                h - 256,
                h - 126,
                gradient,
                (i32::from(heading) >> 5) + 160,
                false,
            )
        }
        Recipe::Aircraft => (
            center + 44,
            center - 84,
            center - 212,
            center - 82,
            gradient,
            (aircraft_scroll >> 16) + (i32::from(heading) >> 5),
            false,
        ),
        _ => (
            center,
            center - 128,
            center - 288,
            center - 126,
            gradient,
            (i32::from(heading) >> 5) + 160,
            false,
        ),
    };
    if top > 0 {
        out.push(quad(
            Layer::Upper,
            [0, gradient_top, 320, gradient_end],
            [0.; 4],
            [0, 0, color, color],
            scale,
        ));
    }
    // Aircraft lower fill precedes its texture in the real packet stream.
    if recipe == Recipe::Aircraft {
        out.push(quad(
            Layer::Lower,
            [0, h, 320, 257],
            [0.; 4],
            [0xff001040; 4],
            scale,
        ));
    }
    let origin = scroll & 255;
    let half = ((scroll >> 1) & 128) as f32;
    for i in 0..3 {
        let x = origin + (i - 1) * 256;
        let uv = if full {
            [1. / 256., 1. / 256., 255. / 256., 255. / 256.]
        } else if i == 1 {
            [
                1. / 256.,
                (129. - half) / 256.,
                255. / 256.,
                (256. - half) / 256.,
            ]
        } else {
            [
                1. / 256.,
                (half + 1.) / 256.,
                255. / 256.,
                (half + 128.) / 256.,
            ]
        };
        out.push(quad(
            Layer::Texture,
            [x, top, x + 256, h + 2],
            uv,
            [u32::MAX; 4],
            scale,
        ));
    }
    if matches!(recipe, Recipe::Park { .. }) {
        out.push(quad(
            Layer::Lower,
            [0, h, 320, h + 66],
            [0.; 4],
            [0; 4],
            scale,
        ));
    }
    out
}
/// 446A80 source wrapping accumulator. Trig lookup stays at the EXE boundary.
pub fn advance_aircraft_scroll(scroll: i32, sine: i16) -> i32 {
    scroll.wrapping_add(i32::from(sine).wrapping_mul(-8))
}
/// EXE lookup belonging to446A80, isolated from presentation state.
pub fn aircraft_scroll_step(exe: &[u8], scroll: i32, heading: i16) -> Result<i32, String> {
    let index = ((i32::from(heading) >> 5) & 0x7ff) as usize;
    let at = crate::pc_level_data::pe_offset(exe, 0x467f50 + index as u32 * 2)?;
    let b = exe
        .get(at..at + 2)
        .ok_or("short EXE aircraft sky sine table")?;
    Ok(advance_aircraft_scroll(
        scroll,
        i16::from_le_bytes([b[0], b[1]]),
    ))
}

/// Explicit cinematic branch of PC 447A10. These are cinematic identities,
/// never campaign aliases. C11's terrain lifetime is owned by the caller.
pub fn cinematic_packets(index:u8, center:i32, heading:i16, gradient:u32,
    optional_fog:bool, flat:u32, scale:[f32;2])->Result<Vec<Packet>,String>{
    if index==34{return Ok(vec![quad(Layer::Lower,[0,0,320,258],[0.;4],[0;4],scale)])}
    if index==27||index==28{
        return Ok(packets(if optional_fog{Recipe::Flat}else{Recipe::Panorama},center,heading,gradient,flat,0,0,scale))
    }
    if !(29..=33).contains(&index){return Err(format!("unverified cinematic sky index {index}"))}
    if optional_fog{return Ok(vec![quad(Layer::Lower,[0,0,320,240],[0.;4],[flat;4],scale)])}
    // 447140 differs from 446F90: unsigned heading scroll and upper half only.
    let mut out=Vec::new();
    if center>128{out.push(quad(Layer::Upper,[0,center-256,320,center-126],[0.;4],[0,0,gradient,gradient],scale));}
    let u=((heading as u16 >>5)&255) as i32;
    for x in [u-256,u,u+256]{out.push(quad(Layer::Texture,[x,center-128,x+256,center+2],
        [1./256.,1./256.,255./256.,127./256.],[0xffffff;4],scale));}
    Ok(out)
}
