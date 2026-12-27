//! Stage FE texture descriptor order from 0042ec10/00448390.
//!
//! The front end calls 004292b0 before 00429d40. This reverses the terrain
//! and ordinary-PDT order used by the first-stage mesh-table helper.

use crate::pc_actor_packets::ActorDescriptor;
use crate::pc_asset_repository::AssetRepository;
use crate::pc_depth_bins::build_depth_bins;
use crate::pc_frontend_source_pages::frontend_texture_groups;
use crate::pc_stage_mesh_tables::StageMeshTables;
use crate::pc_terrain_descriptors::{terrain_descriptors, TERRAIN_DESCRIPTOR_COUNT};
use crate::pc_character_texture_pages::TexturePages;

pub fn build_frontend_mesh_tables(repository: &AssetRepository) -> Result<StageMeshTables, String> {
    let mut pages = TexturePages::default();
    let groups = frontend_texture_groups(repository)?;
    let mut group_bases = Vec::with_capacity(groups.len());
    for (group, name) in groups {
        let source = repository.read_record("STAGEFE.WAD", name)?;
        let base = pages.append_normal_group_for_stage(
            &source.region[..source.declared_len], &[0; 128], false, group, 0x1a,
        )?;
        group_bases.push((group, base));
    }
    let mut descriptors: Vec<_> = pages.descriptors.iter().map(|descriptor| ActorDescriptor {
        uv_bounds: descriptor.bounds,
        flags: descriptor.flags,
        page: descriptor.page as i16,
    }).collect();
    let mut descriptor_sizes: Vec<_> = pages.descriptors.iter().map(|descriptor| descriptor.size).collect();
    descriptors.extend(terrain_descriptors());
    descriptor_sizes.resize(descriptor_sizes.len() + TERRAIN_DESCRIPTOR_COUNT, [0; 2]);
    Ok(StageMeshTables {
        descriptors, descriptor_sizes, group_bases,
        depth_bins: build_depth_bins(),
    })
}
