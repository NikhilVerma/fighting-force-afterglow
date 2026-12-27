//! Native Bevy mesh and texture conversion shared by PC stage scene loaders.

use bevy::{
    asset::RenderAssetUsages, mesh::VertexAttributeValues, prelude::*,
    render::render_resource::PrimitiveTopology,
};
use fighting_force_pc_core::{
    pc_assets::{self, RgbaSheet},
    pc_character_texture_pages::Descriptor,
    pc_mod_faces::ModGeometry,
};
use std::collections::BTreeSet;

const WORLD_SCALE: f32 = 1.0 / 256.0;
const PAGE_SIDE: usize = 256;
const ATLAS_SIDE: usize = 1024;
const ATLAS_COLUMNS: usize = 4;

pub fn source_page_atlas(pages: &[Vec<u16>]) -> Result<Vec<u8>, String> {
    if pages.len() < 14
        || pages[..14]
            .iter()
            .any(|page| page.len() != PAGE_SIDE * PAGE_SIDE)
    {
        return Err("stage source texture pages are incomplete".into());
    }
    let mut rgba = vec![0u8; ATLAS_SIDE * ATLAS_SIDE * 4];
    for (page, words) in pages.iter().take(14).enumerate() {
        for y in 0..PAGE_SIDE {
            for x in 0..PAGE_SIDE {
                let dest_x = (page % ATLAS_COLUMNS) * PAGE_SIDE + x;
                let dest_y = (page / ATLAS_COLUMNS) * PAGE_SIDE + y;
                let at = (dest_y * ATLAS_SIDE + dest_x) * 4;
                rgba[at..at + 4]
                    .copy_from_slice(&pc_assets::pc_rgb555_rgba(words[y * PAGE_SIDE + x]));
            }
        }
    }
    Ok(rgba)
}

/// Align raw MPD row/column order with PC 00423ea0's negated world indices.
pub fn world_aligned_terrain(sheet: &RgbaSheet) -> Result<Vec<u8>, String> {
    if sheet.width != sheet.height || !sheet.width.is_power_of_two() {
        return Err("stage terrain must be a square power-of-two image".into());
    }
    let side = sheet.width as usize;
    let mut pixels = vec![0; sheet.pixels.len()];
    for y in 0..side {
        for x in 0..side {
            let source_x = (side / 2 + side - x) % side;
            let source_y = (side / 2 + side - y) % side;
            let source = (source_y * side + source_x) * 4;
            let dest = (y * side + x) * 4;
            pixels[dest..dest + 4].copy_from_slice(&sheet.pixels[source..source + 4]);
        }
    }
    Ok(pixels)
}

/// A source descriptor always uses page-local UVs. A repacked atlas needs
/// the immutable per-descriptor source-to-packed transform captured at load.
/// Keep the source descriptor table separate from its repacked render copy.
#[derive(Clone, Debug, Default)]
pub enum DescriptorUvMapping {
    #[default]
    SourcePages,
    RepackedAtlas {
        transforms: Vec<DescriptorUvTransform>,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct DescriptorUvTransform {
    source_page: u16,
    // Full source image rectangle, not its initially cropped UV interval.
    source_image_min: [f32; 2],
    source_image_max: [f32; 2],
    scale: [f32; 2],
    offset: [f32; 2],
}

impl DescriptorUvMapping {
    /// Capture the mapping once, before animation modifies source bounds.
    /// Both tables use the existing (page+bound)/4 encoding; the modern
    /// packer emits page zero and four-times normalized sheet coordinates.
    pub fn repacked(source: &[Descriptor], packed: &[Descriptor]) -> Result<Self, String> {
        if source.len() != packed.len() {
            return Err("source and repacked descriptor counts differ".into());
        }
        let mut transforms = Vec::with_capacity(source.len());
        for (index, (source, packed)) in source.iter().zip(packed).enumerate() {
            let source_corners = descriptor_corners(source)?;
            let packed_corners = descriptor_corners(packed)?;
            let page = usize::from(source.page);
            let image_x = (source.bounds[0].min(source.bounds[1]) * 256.0).round() - 1.0;
            let image_y = (source.bounds[2].min(source.bounds[3]) * 256.0).round() - 1.0;
            let image_right = image_x + f32::from(source.size[0]);
            let image_bottom = image_y + f32::from(source.size[1]);
            if source.size.contains(&0)
                || image_x < 0.0
                || image_y < 0.0
                || image_right > 256.0
                || image_bottom > 256.0
            {
                return Err(format!(
                    "descriptor {index} has invalid source image coverage"
                ));
            }
            let source_image_min = [
                ((page % 4) as f32 * 256.0 + image_x) / 1024.0,
                ((page / 4) as f32 * 256.0 + image_y) / 1024.0,
            ];
            let source_image_max = [
                ((page % 4) as f32 * 256.0 + image_right) / 1024.0,
                ((page / 4) as f32 * 256.0 + image_bottom) / 1024.0,
            ];
            let mut scale = [0.0; 2];
            let mut offset = [0.0; 2];
            for axis in 0..2 {
                let old_start = source_corners[0][axis];
                let old_end = source_corners[2][axis];
                let new_start = packed_corners[0][axis];
                let new_end = packed_corners[2][axis];
                let old_extent = old_end - old_start;
                let new_extent = new_end - new_start;
                if old_extent == 0.0 {
                    if new_extent != 0.0 {
                        return Err(format!(
                            "descriptor {index} has an undefined repacked UV axis"
                        ));
                    }
                    scale[axis] = 0.0;
                    offset[axis] = new_start;
                } else {
                    scale[axis] = new_extent / old_extent;
                    offset[axis] = new_start - old_start * scale[axis];
                }
                if !scale[axis].is_finite() || !offset[axis].is_finite() {
                    return Err(format!(
                        "descriptor {index} has a non-finite repacked UV mapping"
                    ));
                }
            }
            transforms.push(DescriptorUvTransform {
                source_page: source.page,
                source_image_min,
                source_image_max,
                scale,
                offset,
            });
        }
        Ok(Self::RepackedAtlas { transforms })
    }

    /// Give static consumers the same starting UVs as a live mesh. PC
    /// callbacks may change just bounds and page, preserving the record's
    /// own dimensions and blend flags independently of which tile it reads.
    pub fn mapped_descriptor(&self, index: usize, source: &Descriptor) -> Result<Descriptor, String> {
        if matches!(self, Self::SourcePages) {
            return Ok(*source);
        }
        let [a, _, b, _] = self.corners(index, source)?;
        Ok(Descriptor {
            bounds: [a[0] * 4., b[0] * 4., a[1] * 4., b[1] * 4.],
            page: 0,
            ..*source
        })
    }

    fn corners(&self, index: usize, source: &Descriptor) -> Result<[[f32; 2]; 4], String> {
        let mut corners = descriptor_corners(source)?;
        if let Self::RepackedAtlas { transforms } = self {
            let transform = transforms
                .get(index)
                .ok_or_else(|| format!("descriptor {index} has no repacked UV mapping"))?;
            if transform.source_page != source.page {
                return Err(format!(
                    "animated descriptor {index} changed source page; repacking is required"
                ));
            }
            for corner in &mut corners {
                for axis in 0..2 {
                    if corner[axis] < transform.source_image_min[axis]
                        || corner[axis] >= transform.source_image_max[axis]
                    {
                        return Err(format!(
                            "animated descriptor {index} escaped its repacked source image; repacking is required"
                        ));
                    }
                    corner[axis] = corner[axis] * transform.scale[axis] + transform.offset[axis];
                    if !corner[axis].is_finite() {
                        return Err(format!(
                            "animated descriptor {index} overflowed its repacked UV mapping"
                        ));
                    }
                }
            }
        }
        Ok(corners)
    }
}

fn descriptor_corners(descriptor: &Descriptor) -> Result<[[f32; 2]; 4], String> {
    let [left, right, top, bottom] = descriptor.bounds;
    let page = usize::from(descriptor.page);
    if page >= 14 || descriptor.bounds.iter().any(|value| !value.is_finite()) {
        return Err(format!(
            "stage model has invalid source descriptor page/bounds ({page})"
        ));
    }
    let page_x = (page % ATLAS_COLUMNS) as f32;
    let page_y = (page / ATLAS_COLUMNS) as f32;
    Ok([
        [(page_x + left) / 4.0, (page_y + top) / 4.0],
        [(page_x + right) / 4.0, (page_y + top) / 4.0],
        [(page_x + right) / 4.0, (page_y + bottom) / 4.0],
        [(page_x + left) / 4.0, (page_y + bottom) / 4.0],
    ])
}

#[derive(Clone, Copy, Debug)]
struct FaceUvBinding {
    descriptor_index: usize,
    first_vertex: usize,
    two_sided: bool,
}

/// CPU ownership of which duplicated Bevy vertices consume each source PDT
/// descriptor. Indices are PDT-only; the terrain prefix ends at construction.
#[derive(Clone, Debug)]
pub struct ModelUvBindings {
    faces: Vec<FaceUvBinding>,
    vertex_count: usize,
}

impl ModelUvBindings {
    pub fn uses_descriptor(&self, index: usize) -> bool {
        self.faces.iter().any(|face| face.descriptor_index == index)
    }

    /// Refresh only vertices belonging to changed source descriptors. This
    /// mutates the existing UV attribute; positions, topology and flat normals
    /// are retained. Returns the number of UV vertices updated.
    ///
    /// Use SourcePages only with the original page atlas. Modern callers must
    /// pass the mapping captured by `DescriptorUvMapping::repacked` and the
    /// canonical SOURCE descriptors, not the repacked descriptor table.
    pub fn refresh(
        &self,
        mesh: &mut Mesh,
        source_descriptors: &[Descriptor],
        changed_descriptors: &[usize],
        mapping: &DescriptorUvMapping,
    ) -> Result<usize, String> {
        let changed: BTreeSet<_> = changed_descriptors.iter().copied().collect();
        let mut patches = Vec::new();
        for face in self
            .faces
            .iter()
            .filter(|face| changed.contains(&face.descriptor_index))
        {
            let descriptor = source_descriptors
                .get(face.descriptor_index)
                .ok_or_else(|| {
                    format!("stage model descriptor {} absent", face.descriptor_index)
                })?;
            let corners = mapping.corners(face.descriptor_index, descriptor)?;
            patches.push((*face, corners));
        }
        if patches.is_empty() {
            return Ok(0);
        }
        let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0)
        else {
            return Err("stage model UV attribute is absent or has changed type".into());
        };
        if uvs.len() != self.vertex_count {
            return Err("stage model topology changed after UV bindings were created".into());
        }
        let mut updated = 0;
        for (face, corners) in patches {
            let mut vertex = face.first_vertex;
            for winding in face_windings(face.two_sided) {
                for corner in winding {
                    uvs[vertex] = corners[corner];
                    vertex += 1;
                    updated += 1;
                }
            }
        }
        Ok(updated)
    }
}

fn face_windings(two_sided: bool) -> impl Iterator<Item = [usize; 6]> {
    [
        Some([0, 1, 2, 0, 2, 3]),
        two_sided.then_some([0, 2, 1, 0, 3, 2]),
    ]
    .into_iter()
    .flatten()
}

/// Convert decoded MOD faces to a Bevy mesh. Existing callers may pass either
/// ordinary page descriptors or the modern packer's encoded descriptors.
/// Animation callers should use `model_mesh_with_uv_bindings` instead.
pub fn model_mesh(
    geometry: &ModGeometry,
    descriptors: &[Descriptor],
    descriptor_base: usize,
) -> Result<Mesh, String> {
    model_mesh_with_uv_bindings(
        geometry,
        descriptors,
        descriptor_base,
        &DescriptorUvMapping::SourcePages,
    )
    .map(|(mesh, _)| mesh)
}

/// Build geometry and reusable UV destinations in one pass. Supply canonical
/// source descriptors and an explicit mapping for the texture image in use.
pub fn model_mesh_with_uv_bindings(
    geometry: &ModGeometry,
    source_descriptors: &[Descriptor],
    descriptor_base: usize,
    mapping: &DescriptorUvMapping,
) -> Result<(Mesh, ModelUvBindings), String> {
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    let mut faces = Vec::new();
    for face in &geometry.faces {
        if face.line {
            continue;
        }
        // 00425c00 skips a negative resolved descriptor before projection
        // or UV lookup. Native stage descriptors include an extra prefix,
        // so remove that prefix before testing the source sentinel.
        let Some(descriptor_index) = usize::try_from(face.descriptor_index).ok()
            .and_then(|index| index.checked_sub(descriptor_base)) else {
                continue;
            };
        let descriptor = source_descriptors
            .get(descriptor_index)
            .ok_or_else(|| format!("stage model descriptor {descriptor_index} absent"))?;
        let corners = mapping.corners(descriptor_index, descriptor)?;
        let two_sided = face.flags & 1 != 0;
        faces.push(FaceUvBinding {
            descriptor_index,
            first_vertex: positions.len(),
            two_sided,
        });
        // PC 00425c00 draws reverse winding only for MOD flag bit zero.
        for winding in face_windings(two_sided) {
            for corner in winding {
                let vertex = geometry.vertices[usize::from(face.indices[corner])];
                positions.push([
                    f32::from(vertex[0]) * WORLD_SCALE,
                    f32::from(vertex[1]) * WORLD_SCALE,
                    -f32::from(vertex[2]) * WORLD_SCALE,
                ]);
                uvs.push(corners[corner]);
            }
        }
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.compute_flat_normals();
    let bindings = ModelUvBindings {
        faces,
        vertex_count: mesh.count_vertices(),
    };
    Ok((mesh, bindings))
}
