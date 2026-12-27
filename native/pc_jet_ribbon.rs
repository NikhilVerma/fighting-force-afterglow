//! Source448bc0 textured tapered quad. The caller supplies two already
//! projected points and authored endpoint widths; no software rasterizer.
use crate::{
    pc_actor_packets::{ActorDescriptor, ActorPolygon, INDEXED_SCENE_SPRITE},
    pc_projection::ProjectedPoint,
    pc_screen_clip::ClipVertex,
};
pub fn ribbon_quad(
    end: ProjectedPoint,
    start: ProjectedPoint,
    widths: [i16; 2],
    descriptor: ActorDescriptor,
    scale_x: f32,
) -> Option<ActorPolygon> {
    if end.outside || start.outside || end.depth <= 0 || start.depth <= 0 {
        return None;
    }
    let dx = start.x.wrapping_sub(end.x) as f32 * (1.0 / 65536.0);
    let dy = start.y.wrapping_sub(end.y) as f32 * (1.0 / 65536.0);
    let length = ((dx * dx) + (dy * dy)).sqrt();
    if length == 0.0 || !length.is_finite() {
        return None;
    }
    let nx = dx / length;
    let ny = dy / length;
    let [left, right, top, bottom] = descriptor.uv_bounds;
    let factor = ((right - left) * 128.0) * scale_x;
    let end_width = ((f32::from(widths[0]) * scale_x) * factor) / (end.depth as f32);
    let start_width = ((f32::from(widths[1]) * scale_x) * factor) / (start.depth as f32);
    let end_offset = [end_width * ny, -(end_width * nx)];
    let start_offset = [start_width * ny, -(start_width * nx)];
    let vertex = |point: ProjectedPoint, offset: [f32; 2], uv: [f32; 2]| ClipVertex {
        x: point.x as f32 + offset[0],
        y: point.y as f32 + offset[1],
        z: point.depth as f32 * f32::from_bits(0x37800d56),
        reciprocal_depth: 1.0 / (point.depth as f32),
        diffuse: 0x78ffffff,
        specular: 0xff000000,
        u: uv[0],
        v: uv[1],
    };
    Some(ActorPolygon {
        page: descriptor.page,
        flags: descriptor.flags | INDEXED_SCENE_SPRITE,
        vertices: vec![
            vertex(end, [-end_offset[0], -end_offset[1]], [left, top]),
            vertex(start, [-start_offset[0], -start_offset[1]], [right, top]),
            vertex(start, start_offset, [right, bottom]),
            vertex(end, end_offset, [left, bottom]),
        ],
    })
}
