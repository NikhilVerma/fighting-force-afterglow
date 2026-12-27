//! Typed Stage FE selection frame at original `00447a10 -> 00423ea0 -> 00424bc0`.
//!
//! The caller supplies source-generated sky, terrain phases, and ordered
//! front-queue draws. This composes original PC draw and state order without
//! passing captured Direct3D packet bytes into the runtime.

use crate::pc_background_packet::{BackgroundVertex, BACKGROUND_INDICES};
use crate::pc_frontend_draw_queue::FrontQueueDraw;
use crate::pc_frontend_line_draw::MenuLinePacket;
use crate::pc_frontend_render_requests::{default_front_menu_requests, front_sky_initial_shade};
use crate::pc_frontend_selection_render_requests::{
    selection_queue_requests, selection_sky_strip_requests, selection_terrain_requests,
    FrontRenderRequest,
};
use crate::pc_frontend_sky_fill::FrontSkyFill;
use crate::pc_render_command_stream::RenderRequest;
use crate::pc_screen_clip::ClipVertex;
use crate::pc_terrain_draws::TerrainDrawPhases;

#[derive(Clone, Debug)]
pub enum FrontSelectionDraw {
    Triangles {
        page: i16,
        flags: u16,
        vertices: Vec<ClipVertex>,
    },
    Indexed {
        page: i16,
        flags: i16,
        vertices: [BackgroundVertex; 4],
        indices: [u16; 6],
    },
    Line(MenuLinePacket),
}

#[derive(Clone, Debug)]
pub struct FrontSelectionFrame {
    pub draws: Vec<FrontSelectionDraw>,
    pub requests: Vec<FrontRenderRequest>,
}

/// Compose the full settled selection frame. `terrain.immediate` is emitted
/// before the queued actors/objects; `terrain.pending` is the residual direct
/// flush at the end of `00423ea0`, still before `00424bc0`'s front queue.
pub fn compose_selection_frame(
    sky_strip: [BackgroundVertex; 4],
    terrain: TerrainDrawPhases,
    queue: Vec<FrontQueueDraw>,
) -> Result<FrontSelectionFrame, &'static str> {
    let mut draws =
        Vec::with_capacity(1 + terrain.immediate.len() + terrain.pending.len() + queue.len());
    let mut requests = selection_sky_strip_requests();
    draws.push(FrontSelectionDraw::Indexed {
        page: 17,
        flags: 0,
        vertices: sky_strip,
        indices: BACKGROUND_INDICES,
    });
    let terrain_batches = terrain.immediate.into_iter().chain(terrain.pending);
    let mut terrain_counts = Vec::new();
    for batch in terrain_batches {
        terrain_counts.push(batch.vertices.len());
        draws.push(FrontSelectionDraw::Triangles {
            page: batch.page,
            flags: 0,
            vertices: batch.vertices,
        });
    }
    requests.extend(selection_terrain_requests(&terrain_counts)?);
    requests.extend(selection_queue_requests(&queue)?);
    for draw in queue {
        match draw {
            FrontQueueDraw::Primitive(batch) if !batch.vertices.is_empty() => {
                draws.push(FrontSelectionDraw::Triangles {
                    page: batch.page,
                    flags: batch.flags,
                    vertices: batch.vertices,
                })
            }
            FrontQueueDraw::Primitive(_) => {}
            FrontQueueDraw::Indexed { draw, .. } => draws.push(FrontSelectionDraw::Indexed {
                page: draw.page,
                flags: draw.flags,
                vertices: draw.vertices,
                indices: draw.indices,
            }),
            FrontQueueDraw::Line(line) => draws.push(FrontSelectionDraw::Line(line)),
        }
    }
    let request_draws = requests
        .iter()
        .filter(|request| {
            matches!(
                request,
                FrontRenderRequest::DrawPrimitive { .. } | FrontRenderRequest::DrawIndexed { .. }
            )
        })
        .count();
    if request_draws != draws.len() {
        return Err("selection frame draw/request count differs");
    }
    Ok(FrontSelectionFrame { draws, requests })
}

/// The source `00446c60` rectangle can clip to zero while the selection
/// camera moves. In that case `00424ed0` submits no sky-strip packet; terrain
/// and the depth queue retain their usual order. The optional upper fill is
/// independent and follows the same type-7 request branch as opening.
pub fn compose_selection_frame_without_strip(
    upper_fill: Option<FrontSkyFill>,
    terrain: TerrainDrawPhases,
    queue: Vec<FrontQueueDraw>,
    capability_60: u32,
    capability_70: u32,
) -> Result<FrontSelectionFrame, &'static str> {
    let mut draws = Vec::new();
    let mut requests = Vec::new();
    if let Some(upper) = upper_fill {
        let prefix = default_front_menu_requests(
            &[],
            front_sky_initial_shade(capability_60, capability_70),
        )?;
        requests.extend(prefix.into_iter().map(|request| match request {
            RenderRequest::SetState { id, value } => FrontRenderRequest::SetState { id, value },
            RenderRequest::DrawTriangles { count } => {
                FrontRenderRequest::DrawPrimitive { kind: 4, count }
            }
            RenderRequest::DrawIndexed {
                vertex_count,
                index_count,
            } => FrontRenderRequest::DrawIndexed {
                vertex_count,
                index_count,
            },
        }));
        draws.push(FrontSelectionDraw::Indexed {
            page: -1,
            flags: 0,
            vertices: upper.vertices,
            indices: upper.indices,
        });
    }
    let terrain_batches = terrain.immediate.into_iter().chain(terrain.pending);
    let mut counts = Vec::new();
    for batch in terrain_batches {
        counts.push(batch.vertices.len());
        draws.push(FrontSelectionDraw::Triangles {
            page: batch.page,
            flags: 0,
            vertices: batch.vertices,
        });
    }
    requests.extend(selection_terrain_requests(&counts)?);
    requests.extend(selection_queue_requests(&queue)?);
    for draw in queue {
        match draw {
            FrontQueueDraw::Primitive(batch) if !batch.vertices.is_empty() => {
                draws.push(FrontSelectionDraw::Triangles {
                    page: batch.page,
                    flags: batch.flags,
                    vertices: batch.vertices,
                })
            }
            FrontQueueDraw::Primitive(_) => {}
            FrontQueueDraw::Indexed { draw, .. } => draws.push(FrontSelectionDraw::Indexed {
                page: draw.page,
                flags: draw.flags,
                vertices: draw.vertices,
                indices: draw.indices,
            }),
            FrontQueueDraw::Line(line) => draws.push(FrontSelectionDraw::Line(line)),
        }
    }
    Ok(FrontSelectionFrame { draws, requests })
}

/// `00447a10` can submit a type-7 upper fill before the type-6 strip while
/// the selection camera is moving. This is visible in the original PC frame
/// 16; the settled frame 72 enters the strip branch directly. `initial_shade`
/// is the live `DAT_00499974` value before the upper fill, not a frame guess.
pub fn compose_selection_frame_with_upper_fill(
    upper_fill: FrontSkyFill,
    sky_strip: [BackgroundVertex; 4],
    terrain: TerrainDrawPhases,
    queue: Vec<FrontQueueDraw>,
    initial_shade: u32,
) -> Result<FrontSelectionFrame, &'static str> {
    let mut frame = compose_selection_frame(sky_strip, terrain, queue)?;
    let prefix = default_front_menu_requests(&[], initial_shade)?;
    let prefix = prefix.into_iter().map(|request| match request {
        RenderRequest::SetState { id, value } => FrontRenderRequest::SetState { id, value },
        RenderRequest::DrawTriangles { count } => {
            FrontRenderRequest::DrawPrimitive { kind: 4, count }
        }
        RenderRequest::DrawIndexed {
            vertex_count,
            index_count,
        } => FrontRenderRequest::DrawIndexed {
            vertex_count,
            index_count,
        },
    });
    frame.requests.splice(0..0, prefix);
    frame.draws.insert(
        0,
        FrontSelectionDraw::Indexed {
            page: -1,
            flags: 0,
            vertices: upper_fill.vertices,
            indices: upper_fill.indices,
        },
    );
    Ok(frame)
}

/// Source-capability entry point for early selection. `004256e0` sets the
/// initial sky shade on each `00447a10` call from the renderer's two PC
/// capability words; no frame-specific shade constant is needed.
pub fn compose_selection_frame_with_upper_fill_from_capabilities(
    upper_fill: FrontSkyFill,
    sky_strip: [BackgroundVertex; 4],
    terrain: TerrainDrawPhases,
    queue: Vec<FrontQueueDraw>,
    capability_60: u32,
    capability_70: u32,
) -> Result<FrontSelectionFrame, &'static str> {
    compose_selection_frame_with_upper_fill(
        upper_fill,
        sky_strip,
        terrain,
        queue,
        front_sky_initial_shade(capability_60, capability_70),
    )
}
