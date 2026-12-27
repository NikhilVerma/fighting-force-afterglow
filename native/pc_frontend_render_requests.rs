//! PC Stage FE Direct3D request order from `00424ed0` and `00424bc0`.
//!
//! The upper fill is a type-7 packet, gradient text is type 8, the logo is
//! type 6, and opaque map triangles use `00424bc0`'s buffered type-2 path.
//! Texture values are native page slots plus one; the backend resolves them.

use crate::pc_frontend_draw_queue::{FrontQueueDraw, FrontSpriteSource};
use crate::pc_render_command_stream::RenderRequest;

/// `00447a10 -> 004256e0 -> 00424ea0` sets sky shade before the first
/// type-7 fill. The two inputs are PC capability globals `0046bc60` and
/// `0046bc70`; the supplied original captures use the zero/zero branch.
pub fn front_sky_initial_shade(capability_60: u32, capability_70: u32) -> u32 {
    if capability_60 == 0 && capability_70 == 0 { 1 } else { 2 }
}

fn set(out: &mut Vec<RenderRequest>, id: u32, value: u32) {
    out.push(RenderRequest::SetState { id, value });
}

fn reset_blend(out: &mut Vec<RenderRequest>) {
    set(out, 0x1b, 0);
    set(out, 0x1b, 0);
    set(out, 0x15, 2);
    set(out, 0x21, 0);
}

fn page(page: i16) -> Result<u32, &'static str> {
    u32::try_from(page)
        .map(|number| number + 1)
        .map_err(|_| "front draw has invalid texture page")
}

pub fn default_front_menu_requests(
    draws: &[FrontQueueDraw],
    initial_shade: u32,
) -> Result<Vec<RenderRequest>, &'static str> {
    let mut out = Vec::new();
    let mut shade = initial_shade;
    // `00446dc0` submits an untextured type-7 quad through `00424ed0`.
    // In case 7, 00424ed0 restores the prior shade and runs its shared
    // reset label, producing the second 0x21=0 request.
    if shade != 2 {
        set(&mut out, 9, 2);
        shade = 2;
    }
    set(&mut out, 1, 0);
    out.push(RenderRequest::DrawIndexed {
        vertex_count: 4,
        index_count: 6,
    });
    if shade != initial_shade {
        set(&mut out, 9, initial_shade);
        shade = initial_shade;
    }
    reset_blend(&mut out);
    set(&mut out, 0x21, 0);
    for draw in draws {
        match draw {
            FrontQueueDraw::Primitive(batch) => {
                if batch.vertices.is_empty() {
                    continue;
                }
                if batch.flags != 0 {
                    return Err("front map primitive requires immediate material branch");
                }
                set(&mut out, 1, page(batch.page)?);
                out.push(RenderRequest::DrawTriangles {
                    count: batch.vertices.len() as u32,
                });
            }
            FrontQueueDraw::Indexed { draw, source } => {
                let needed_shade = match source {
                    FrontSpriteSource::LogoType6 => 1,
                    FrontSpriteSource::GradientType8 => 2,
                    FrontSpriteSource::OrdinaryType6 =>
                        return Err("ordinary selection text needs selection render requests"),
                    FrontSpriteSource::SliderFillType7 | FrontSpriteSource::SliderTrackType5 =>
                        return Err("Options slider needs selection render requests"),
                };
                let old_shade = shade;
                if shade != needed_shade {
                    set(&mut out, 9, needed_shade);
                    shade = needed_shade;
                }
                if draw.flags & 3 != 0 {
                    return Err("front sprite blend-capability branch is unverified");
                }
                set(&mut out, 1, page(draw.page)?);
                out.push(RenderRequest::DrawIndexed {
                    vertex_count: draw.vertices.len() as u32,
                    index_count: draw.indices.len() as u32,
                });
                if shade != old_shade {
                    set(&mut out, 9, old_shade);
                    shade = old_shade;
                }
                reset_blend(&mut out);
            }
            FrontQueueDraw::Line(_) =>
                return Err("selection line needs selection render requests"),
        }
    }
    Ok(out)
}
