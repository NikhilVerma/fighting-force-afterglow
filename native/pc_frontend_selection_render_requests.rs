//! Settled Stage FE selection requests from PC `00424ed0` and `00424bc0`.
//!
//! This boundary begins after the helicopter's first 27 draws, when the PC
//! shade state is already 1. It emits the queued actor, scene, marker, and
//! ordinary type-6 glyph requests without retaining PC texture handles.

use crate::pc_frontend_draw_queue::{FrontQueueDraw, FrontSpriteSource};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FrontRenderRequest {
    SetState { id: u32, value: u32 },
    DrawPrimitive { kind: u32, count: u32 },
    DrawIndexed { vertex_count: u32, index_count: u32 },
}

fn set(requests: &mut Vec<FrontRenderRequest>, id: u32, value: u32) {
    requests.push(FrontRenderRequest::SetState { id, value });
}

fn blend_enable(requests: &mut Vec<FrontRenderRequest>) {
    set(requests, 0x1b, 1);
    set(requests, 0x1b, 1);
    set(requests, 0x15, 4);
}

fn blend_reset(requests: &mut Vec<FrontRenderRequest>) {
    set(requests, 0x1b, 0);
    set(requests, 0x1b, 0);
    set(requests, 0x15, 2);
    set(requests, 0x21, 0);
}

fn texture(page: i16) -> Result<u32, &'static str> {
    u32::try_from(page).map(|page| page + 1)
        .map_err(|_| "selection draw has negative texture page")
}

/// Render-state and draw requests for the source-generated post-helicopter
/// selection queue. `00424ed0` restores blend state even for immediate
/// materials whose blend-enable bits are clear. Marker lines use its type-0
/// branch and only set the untextured handle before DrawPrimitive(LINELIST).
pub fn selection_queue_requests(
    draws: &[FrontQueueDraw],
) -> Result<Vec<FrontRenderRequest>, &'static str> {
    let mut requests = Vec::new();
    for draw in draws {
        match draw {
            FrontQueueDraw::Primitive(batch) => {
                if batch.vertices.is_empty() { continue; }
                if batch.vertices.len() % 3 != 0 {
                    return Err("selection triangle batch has nontriangle vertex count");
                }
                if batch.flags & 3 != 0 { blend_enable(&mut requests); }
                set(&mut requests, 1, texture(batch.page)?);
                requests.push(FrontRenderRequest::DrawPrimitive {
                    kind: 4, count: batch.vertices.len() as u32,
                });
                if batch.flags != 0 { blend_reset(&mut requests); }
            }
            FrontQueueDraw::Indexed { draw, source } => {
                let solid = matches!(source,
                    FrontSpriteSource::SliderFillType7 | FrontSpriteSource::SliderTrackType5);
                if matches!(source, FrontSpriteSource::GradientType8 |
                    FrontSpriteSource::SliderFillType7) {
                    set(&mut requests, 9, 2);
                }
                if draw.flags & 3 != 0 { blend_enable(&mut requests); }
                set(&mut requests, 1, if solid { 0 } else { texture(draw.page)? });
                requests.push(FrontRenderRequest::DrawIndexed {
                    vertex_count: draw.vertices.len() as u32,
                    index_count: draw.indices.len() as u32,
                });
                if matches!(source, FrontSpriteSource::GradientType8 |
                    FrontSpriteSource::SliderFillType7) {
                    set(&mut requests, 9, 1);
                }
                // `00424ed0` case 5 (solid slider track) returns after its
                // texture bind and draw. Type 7 fill takes the reset path.
                if !matches!(source, FrontSpriteSource::SliderTrackType5) {
                    blend_reset(&mut requests);
                    if matches!(source, FrontSpriteSource::SliderFillType7) {
                        set(&mut requests, 0x21, 0);
                    }
                }
            }
            FrontQueueDraw::Line(line) => {
                if line.primitive_type != 2 || line.state_words != [0, 0] {
                    return Err("selection line is outside checked PC type-0 branch");
                }
                set(&mut requests, 1, 0);
                requests.push(FrontRenderRequest::DrawPrimitive { kind: 2, count: 2 });
            }
        }
    }
    Ok(requests)
}

/// `00447a10` submits the visible type-6 sky strip before `00423ea0`.
/// The strip's page-17 texture maps to native binding 18.
pub fn selection_sky_strip_requests() -> Vec<FrontRenderRequest> {
    let mut requests = Vec::new();
    set(&mut requests, 1, 18);
    requests.push(FrontRenderRequest::DrawIndexed {
        vertex_count: 4,
        index_count: 6,
    });
    requests.extend(selection_after_sky_strip_requests());
    requests
}

/// `00424ed0` runs this reset after drawing the visible type-6 strip.
pub fn selection_after_sky_strip_requests() -> Vec<FrontRenderRequest> {
    let mut requests = Vec::new();
    blend_reset(&mut requests);
    requests
}

/// `00423ea0` flushes each page-16 terrain bucket through `00424bc0`,
/// then draws its residual three-vertex bucket. Both paths bind page 16.
pub fn selection_terrain_requests(
    vertex_counts: &[usize],
) -> Result<Vec<FrontRenderRequest>, &'static str> {
    let mut requests = Vec::with_capacity(vertex_counts.len() * 2);
    for &count in vertex_counts {
        if count == 0 || count % 3 != 0 {
            return Err("terrain batch has nontriangle vertex count");
        }
        set(&mut requests, 1, 17);
        requests.push(FrontRenderRequest::DrawPrimitive {
            kind: 4,
            count: count as u32,
        });
    }
    Ok(requests)
}
