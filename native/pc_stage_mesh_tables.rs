//! Stage mesh texture descriptors and depth bins from original PC resources.
//!
//! The first 256 terrain descriptors are owned by 00429d40. They precede
//! the ordinary 004292b0 PDT groups in the PC table.

use crate::pc_actor_packets::ActorDescriptor;
use crate::pc_asset_repository::AssetRepository;
use crate::pc_character_texture_pages::TexturePages;
use crate::pc_depth_bins::build_depth_bins;
use crate::pc_terrain_descriptors::{terrain_descriptors, TERRAIN_DESCRIPTOR_COUNT};

pub struct StageTextureGroup<'a> {
    pub group: u8,
    pub record: &'a str,
}

pub struct StageMeshTables {
    pub descriptors: Vec<ActorDescriptor>,
    /// Original 004292b0 descriptor width/height halfwords for screen sprites.
    pub descriptor_sizes: Vec<[u16; 2]>,
    pub depth_bins: Vec<i16>,
    pub group_bases: Vec<(u8, usize)>,
}

pub fn build_stage_mesh_tables(
    repository: &AssetRepository, archive: &str,
    groups: &[StageTextureGroup<'_>], stage_index: i32,
    terrain_descriptor_count: usize,
) -> Result<StageMeshTables, String> {
    let mut pages = TexturePages::default();
    let mut group_bases = Vec::with_capacity(groups.len());
    for group in groups {
        let source = repository.read_record(archive, group.record)?;
        let bytes = source.region.get(..source.declared_len)
            .ok_or("PDT record exceeds source region")?;
        let base = pages.append_normal_group_for_stage(
            bytes, &[0; 128], false, group.group, stage_index,
        )?;
        group_bases.push((group.group, base + terrain_descriptor_count));
    }
    let mut descriptors = Vec::with_capacity(terrain_descriptor_count + pages.descriptors.len());
    let mut descriptor_sizes = vec![[0; 2]; terrain_descriptor_count];
    if terrain_descriptor_count == TERRAIN_DESCRIPTOR_COUNT {
        descriptors.extend(terrain_descriptors());
    } else {
        descriptors.resize(terrain_descriptor_count, ActorDescriptor {
            uv_bounds: [0.0; 4], flags: 0, page: -1,
        });
    }
    descriptors.extend(pages.descriptors.iter().map(|descriptor| ActorDescriptor {
        uv_bounds: descriptor.bounds,
        flags: descriptor.flags,
        page: descriptor.page as i16,
    }));
    descriptor_sizes.extend(pages.descriptors.iter().map(|descriptor| descriptor.size));
    Ok(StageMeshTables {
        descriptors,
        descriptor_sizes,
        depth_bins: build_depth_bins(),
        group_bases,
    })
}
