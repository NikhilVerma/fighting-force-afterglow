//! Typed original Stage FE opening-frame draw and request composition.

use crate::pc_frontend_draw_queue::FrontQueueDraw;
use crate::pc_frontend_render_requests::default_front_menu_requests;
use crate::pc_frontend_selection_frame::{FrontSelectionDraw, FrontSelectionFrame};
use crate::pc_frontend_selection_render_requests::FrontRenderRequest;
use crate::pc_frontend_sky_fill::FrontSkyFill;
use crate::pc_render_command_stream::RenderRequest;

/// Compose `00447a10`'s upper fill and the `00424aa0` queue for the original
/// opening menu. `initial_shade` is PC `DAT_00499974` at frame entry.
pub fn compose_opening_frame(
    upper_fill: FrontSkyFill,
    queue: Vec<FrontQueueDraw>,
    initial_shade: u32,
) -> Result<FrontSelectionFrame, &'static str> {
    let source_requests = default_front_menu_requests(&queue, initial_shade)?;
    let requests = source_requests.into_iter().map(|request| match request {
        RenderRequest::SetState { id, value } => FrontRenderRequest::SetState { id, value },
        RenderRequest::DrawTriangles { count } =>
            FrontRenderRequest::DrawPrimitive { kind: 4, count },
        RenderRequest::DrawIndexed { vertex_count, index_count } =>
            FrontRenderRequest::DrawIndexed { vertex_count, index_count },
    }).collect::<Vec<_>>();
    let mut draws = Vec::with_capacity(queue.len() + 1);
    draws.push(FrontSelectionDraw::Indexed {
        page: -1, flags: 0, vertices: upper_fill.vertices, indices: upper_fill.indices,
    });
    for item in queue {
        match item {
            FrontQueueDraw::Primitive(batch) if !batch.vertices.is_empty() =>
                draws.push(FrontSelectionDraw::Triangles {
                    page: batch.page, flags: batch.flags, vertices: batch.vertices,
                }),
            FrontQueueDraw::Primitive(_) => {},
            FrontQueueDraw::Indexed { draw, .. } =>
                draws.push(FrontSelectionDraw::Indexed {
                    page: draw.page, flags: draw.flags,
                    vertices: draw.vertices, indices: draw.indices,
                }),
            FrontQueueDraw::Line(_) => return Err("opening menu line is outside checked source branch"),
        }
    }
    let request_draws = requests.iter().filter(|request| matches!(request,
        FrontRenderRequest::DrawPrimitive { .. } | FrontRenderRequest::DrawIndexed { .. })).count();
    if request_draws != draws.len() {
        return Err("opening frame draw/request count differs");
    }
    Ok(FrontSelectionFrame { draws, requests })
}
