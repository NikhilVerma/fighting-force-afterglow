//! Stage-index-three source texture groups for static scene models.
//!
//! PC 00418f00 names group 11 STAGE14.PDT; 00412c00 binds the room
//! geometry to group 11 and its props to groups 70/71.

use crate::pc_asset_repository::AssetRepository;
use crate::pc_character_texture_pages::{Descriptor, TexturePages};
use crate::pc_terrain_texture_pixels::expand_pbl_words;

const TERRAIN_DESCRIPTOR_COUNT: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stage14GroupBase {
    pub group: u8,
    pub descriptor_base: usize,
}

pub struct Stage14SourceTextures {
    pub pages: Vec<Vec<u16>>,
    pub groups: Vec<Stage14GroupBase>,
    pub pdt_descriptors: Vec<Descriptor>,
}



fn texture_groups(repository: &AssetRepository) -> Result<Vec<(u8, &'static str)>, String> {
    #[cfg(feature = "owner-data")]
    {
        let mut groups =
            crate::pc_frontend_source_pages::installed_texture_groups(repository, "STAGE14.WAD")?;
        // This static atlas omits character banks, which CharacterAssets
        // packs separately. 00418f00 assigns slots 36 through 68 to actors.
        groups.retain(|(group, _)| !(36..=68).contains(group));
        if groups.is_empty() {
            return Err("Stage 14 has no static texture groups".into());
        }
        Ok(groups)
    }
    
}

pub fn load_stage14_source_textures(
    repository: &AssetRepository,
) -> Result<Stage14SourceTextures, String> {
    let records = texture_groups(repository)?;
    let mut pdt = TexturePages::default();
    let mut groups = Vec::with_capacity(records.len());
    for (group, record_name) in records {
        let record = repository.read_record("STAGE14.WAD", record_name)?;
        let offset = pdt.append_normal_group_for_stage(
            &record.region[..record.declared_len],
            &[0; 128],
            false,
            group,
            3,
        )?;
        groups.push(Stage14GroupBase {
            group,
            descriptor_base: TERRAIN_DESCRIPTOR_COUNT + offset,
        });
    }
    // Original 00429d40 reads past STG14.PBL's declared 16,896 bytes
    // into the following WAD allocation. Preserve that source read boundary.
    let terrain_record = repository.read_record("STAGE14.WAD", "STG14.PBL")?;
    let terrain_bytes = terrain_record
        .region
        .get(..512 + 256 * 256)
        .ok_or("STG14.PBL source region is shorter than the PC terrain read")?;
    let terrain = expand_pbl_words(terrain_bytes)?.to_vec();
    let mut pages = Vec::with_capacity(18);
    for page in 0..18 {
        pages.push(match page {
            0..=13 => pdt.source_page(page).ok_or("missing PC PDT page")?.to_vec(),
            16 => terrain.clone(),
            // 00447fa0 does not call the sky loader for the enclosed room.
            _ => vec![0; 256 * 256],
        });
    }
    Ok(Stage14SourceTextures {
        pages,
        groups,
        pdt_descriptors: pdt.descriptors,
    })
}


