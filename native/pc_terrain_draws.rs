//! PC `00423ea0 -> 00425c00 -> 004265b0` terrain texture buckets.
//!
//! The packet emitter retains polygon boundaries. The original flush check
//! runs after a polygon, so a clipped fan can take a bucket past 120 vertices.

use crate::pc_screen_clip::{
    face_packet_polygons, ClipVertex, ClipViewport, FacePacketInput, ProjectedVertex,
};
use crate::pc_terrain_faces::TerrainFace;
use crate::pc_terrain_packets::TerrainDescriptor;

/// `DAT_0046bc74` in the supplied FFORCE.EXE normal display path.
pub const NORMAL_TERRAIN_FLUSH_VERTICES: usize = 120;

#[derive(Clone, Debug)]
pub struct TerrainDrawBatch {
    pub page: i16,
    pub vertices: Vec<ClipVertex>,
}

#[derive(Clone, Debug)]
pub struct TerrainDrawPhases {
    /// Calls issued while `00423ea0` is still traversing terrain polygons.
    pub immediate: Vec<TerrainDrawBatch>,
    /// Buckets retained for the later `00424bc0` frame-end flush.
    pub pending: Vec<TerrainDrawBatch>,
}

/// The PC keeps texture-page buckets; `flush_threshold` is the observed
/// `004265b0` threshold (120 TL vertices in the first-stage normal mode).
/// Pending buckets are emitted at the later `00424bc0` frame flush.
pub fn terrain_draw_phases(
    faces: &[TerrainFace],
    projected: &[ProjectedVertex],
    descriptors: &[TerrainDescriptor],
    viewport: ClipViewport,
    flush_threshold: usize,
) -> Result<TerrainDrawPhases, &'static str> {
    if flush_threshold == 0 || flush_threshold % 3 != 0 {
        return Err("terrain flush threshold must be a positive triangle count");
    }
    let mut buckets: Vec<Vec<ClipVertex>> = vec![Vec::new(); 18];
    let mut draws = Vec::new();
    for face in faces {
        if face.texture < 0 {
            continue;
        }
        let descriptor = descriptors
            .get(face.texture as usize)
            .ok_or("terrain face texture exceeds descriptor table")?;
        let page = usize::try_from(descriptor.page).map_err(|_| "negative terrain texture page")?;
        let bucket = buckets
            .get_mut(page)
            .ok_or("terrain texture page exceeds PC bucket count")?;
        let polygons = face_packet_polygons(
            FacePacketInput {
                indices: face.corners.map(|index| index as usize),
                two_sided: face.two_sided != 0,
                uv_bounds: descriptor.uv_bounds,
            },
            projected,
            viewport,
        )?;
        for polygon in polygons {
            for corner in 1..polygon.len() - 1 {
                bucket.extend_from_slice(&[polygon[0], polygon[corner], polygon[corner + 1]]);
            }
            if bucket.len() >= flush_threshold {
                draws.push(TerrainDrawBatch {
                    page: descriptor.page,
                    vertices: std::mem::take(bucket),
                });
            }
        }
    }
    let pending = buckets
        .into_iter()
        .enumerate()
        .filter_map(|(page, bucket)| {
            (!bucket.is_empty()).then_some(TerrainDrawBatch {
                page: page as i16,
                vertices: bucket,
            })
        })
        .collect();
    Ok(TerrainDrawPhases {
        immediate: draws,
        pending,
    })
}

/// The controlled opening snapshot has no pending terrain bucket. Reject
/// other frames until the caller composes their later frame-end flush.
pub fn terrain_draw_batches(
    faces: &[TerrainFace],
    projected: &[ProjectedVertex],
    descriptors: &[TerrainDescriptor],
    viewport: ClipViewport,
    flush_threshold: usize,
) -> Result<Vec<TerrainDrawBatch>, &'static str> {
    let phases = terrain_draw_phases(faces, projected, descriptors, viewport, flush_threshold)?;
    if !phases.pending.is_empty() {
        return Err("terrain buckets remain for frame-end flush");
    }
    Ok(phases.immediate)
}
