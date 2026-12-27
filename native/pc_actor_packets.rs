//! PC `00427180 -> 00425c00` character face packet boundary.
//!
//! The loader supplies relocated face indices and PDT descriptor numbers.
//! Projection is supplied separately by the character skinning subsystem.

use crate::pc_screen_clip::{
    face_packet_polygons, ClipVertex, ClipViewport, FacePacketInput, ProjectedVertex,
};

#[derive(Clone, Copy, Debug)]
pub struct LoadedActorFace {
    pub corners: [i16; 4],
    pub flags: i16,
    pub descriptor: i16,
}

#[derive(Clone, Copy, Debug)]
pub struct ActorDescriptor {
    pub uv_bounds: [f32; 4],
    pub flags: u16,
    pub page: i16,
}

#[derive(Clone, Debug)]
pub struct ActorPolygon {
    pub page: i16,
    pub flags: u16,
    pub vertices: Vec<ClipVertex>,
}

/// Internal queue marker for 00445060's type-6 four-vertex screen sprite.
/// Lower bits retain the original PDT descriptor material flags.
pub const INDEXED_SCENE_SPRITE: u16 = 0x8000;
/// Internal marker for PC `004454a0` type-5 untextured point quads.
pub const INDEXED_PARTICLE_QUAD: u16 = 0x4000;

pub fn emit_actor_polygons(
    faces: &[LoadedActorFace],
    projected: &[ProjectedVertex],
    descriptors: &[ActorDescriptor],
    viewport: ClipViewport,
) -> Result<Vec<ActorPolygon>, &'static str> {
    let mut result = Vec::new();
    for face in faces {
        if face.descriptor < 0 {
            continue;
        }
        let descriptor = descriptors
            .get(face.descriptor as usize)
            .ok_or("actor face descriptor exceeds loaded PDT table")?;
        let input = FacePacketInput {
            indices: face.corners.map(|index| index as usize),
            two_sided: face.flags & 1 != 0,
            uv_bounds: descriptor.uv_bounds,
        };
        for vertices in face_packet_polygons(input, projected, viewport)? {
            for corner in 1..vertices.len() - 1 {
                result.push(ActorPolygon {
                    page: descriptor.page,
                    flags: descriptor.flags,
                    vertices: vec![vertices[0], vertices[corner], vertices[corner + 1]],
                });
            }
        }
    }
    Ok(result)
}

/// `00424aa0` stores each fan triangle at the head of one depth bin. The
/// runtime depth table is produced by PC `00424a50` during display setup.
pub fn sort_actor_polygons(
    polygons: &[ActorPolygon],
    depth_bins: &[i16],
) -> Result<Vec<ActorPolygon>, &'static str> {
    let mut bins: Vec<Vec<usize>> = vec![Vec::new(); 1024];
    for (index, polygon) in polygons.iter().enumerate() {
        let maximum = polygon.vertices.iter().fold(0.0_f32, |a, v| a.max(v.z));
        let table_index = (f64::from(maximum) * 65535.0).trunc() as usize;
        let bin = *depth_bins
            .get(table_index)
            .ok_or("depth lookup exceeds PC table")?;
        if !(0..1024).contains(&bin) {
            return Err("PC depth bin outside draw-list heads");
        }
        bins[bin as usize].push(index);
    }
    let mut ordered = Vec::with_capacity(polygons.len());
    for bin in bins {
        for index in bin.into_iter().rev() {
            ordered.push(polygons[index].clone());
        }
    }
    Ok(ordered)
}

#[derive(Clone, Debug)]
pub struct ActorDrawBatch {
    pub page: i16,
    /// PDT material flags for immediate draws; zero for the opaque buffer.
    pub flags: u16,
    pub vertices: Vec<ClipVertex>,
}

/// The `00424bc0` opaque buffer and `00424ed0` immediate type-2 branch.
/// Descriptor flag 8 takes the immediate branch without draining the opaque
/// buffer, which changes Direct3D call order even at a single depth bin.
pub fn flush_actor_polygons(
    ordered: &[ActorPolygon],
    initial_page: i16,
) -> Result<Vec<ActorDrawBatch>, &'static str> {
    let mut batches = Vec::new();
    let mut page = initial_page;
    let mut buffered = Vec::new();
    for polygon in ordered {
        if polygon.flags & (INDEXED_SCENE_SPRITE | INDEXED_PARTICLE_QUAD) != 0 {
            if polygon.vertices.len() != 4 {
                return Err("scene sprite packet is not a quad");
            }
            // 00424ed0 submits the type-6 sprite immediately. The opaque
            // 00424bc0 triangle buffer keeps its pending page until its
            // ordinary page switch or final flush.
            batches.push(ActorDrawBatch {
                page: polygon.page,
                flags: polygon.flags,
                vertices: polygon.vertices.clone(),
            });
            continue;
        }
        if polygon.vertices.len() != 3 {
            return Err("actor packet is not a fan triangle");
        }
        if polygon.flags != 0 {
            let mut vertices = polygon.vertices.clone();
            if polygon.flags & 8 != 0 {
                for vertex in &mut vertices {
                    vertex.diffuse |= 0xff00_0000;
                }
            }
            batches.push(ActorDrawBatch {
                page: polygon.page,
                flags: polygon.flags,
                vertices,
            });
            continue;
        }
        if page != polygon.page {
            if !buffered.is_empty() {
                batches.push(ActorDrawBatch {
                    page,
                    flags: 0,
                    vertices: std::mem::take(&mut buffered),
                });
            }
            page = polygon.page;
        }
        buffered.extend_from_slice(&polygon.vertices);
        if buffered.len() > 183 {
            batches.push(ActorDrawBatch {
                page,
                flags: 0,
                vertices: std::mem::take(&mut buffered),
            });
        }
    }
    batches.push(ActorDrawBatch {
        page,
        flags: 0,
        vertices: buffered,
    });
    Ok(batches)
}
