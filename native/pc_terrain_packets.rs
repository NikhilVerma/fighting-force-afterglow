//! Terrain packet routing through PC `00425c00` and `004265b0`.
//!
//! Texture descriptors come from the stage atlas loader. The PC appends the
//! resulting fan triangles to the bucket named by the descriptor page.

use crate::pc_screen_clip::{
    face_packet_triangles, ClipViewport, FacePacketInput, PacketTriangle, ProjectedVertex,
};
use crate::pc_terrain_faces::TerrainFace;

#[derive(Clone, Copy, Debug)]
pub struct TerrainDescriptor {
    pub uv_bounds: [f32; 4],
    pub page: i16,
}

#[derive(Clone, Debug)]
pub struct TerrainTriangle {
    pub page: i16,
    pub vertices: PacketTriangle,
}

/// Preserve terrain face order, screen clipping, and texture bucket routing.
pub fn emit_terrain_triangles(
    faces: &[TerrainFace],
    projected: &[ProjectedVertex],
    descriptors: &[TerrainDescriptor],
    viewport: ClipViewport,
) -> Result<Vec<TerrainTriangle>, &'static str> {
    let mut output = Vec::new();
    for face in faces {
        if face.texture < 0 {
            continue;
        }
        let descriptor = descriptors
            .get(face.texture as usize)
            .ok_or("terrain face texture exceeds descriptor table")?;
        let input = FacePacketInput {
            indices: face.corners.map(|index| index as usize),
            two_sided: face.two_sided != 0,
            uv_bounds: descriptor.uv_bounds,
        };
        for vertices in face_packet_triangles(input, projected, viewport)? {
            output.push(TerrainTriangle {
                page: descriptor.page,
                vertices,
            });
        }
    }
    Ok(output)
}
