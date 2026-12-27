//! Stage-index-two source texture groups for static scene models.
//!
//! PC 00418f00 names groups 9 and 10 as STAGE13.PDT and BACK13.PDT;
//! 00412a70 binds Stage 13 MOD records to those and common groups 70/71.

use crate::pc_asset_repository::AssetRepository;
use crate::pc_character_texture_pages::{Descriptor, TexturePages};
use crate::pc_terrain_texture_pixels::expand_pbl_words;

const TERRAIN_DESCRIPTOR_COUNT: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stage13GroupBase {
    pub group: u8,
    pub descriptor_base: usize,
}

pub struct Stage13SourceTextures {
    pub pages: Vec<Vec<u16>>,
    pub groups: Vec<Stage13GroupBase>,
    pub pdt_descriptors: Vec<Descriptor>,
}



fn texture_groups(repository: &AssetRepository) -> Result<Vec<(u8, &'static str)>, String> {
    #[cfg(feature = "owner-data")]
    {
        let mut groups =
            crate::pc_frontend_source_pages::installed_texture_groups(repository, "STAGE13.WAD")?;
        // 004292b0(0) with Hawk and an empty second slot. Retain the
        // installed Hawk entry in numeric order ahead of the enemy banks.
        groups.retain(|(group, _)| !(37..=40).contains(group));
        if !groups.iter().any(|&(group, _)| group == 36) {
            return Err("Stage 13 is missing the Hawk texture group".into());
        }
        Ok(groups)
    }
    
}

pub fn load_stage13_source_textures(
    repository: &AssetRepository,
) -> Result<Stage13SourceTextures, String> {
    let records = texture_groups(repository)?;
    let mut pdt = TexturePages::default();
    let mut groups = Vec::with_capacity(records.len());
    for (group, record_name) in records {
        let record = repository.read_record("STAGE13.WAD", record_name)?;
        let offset = pdt.append_normal_group_for_stage(
            &record.region[..record.declared_len],
            &[0; 128],
            false,
            group,
            2,
        )?;
        groups.push(Stage13GroupBase {
            group,
            descriptor_base: TERRAIN_DESCRIPTOR_COUNT + offset,
        });
    }
    let terrain_record = repository.read_record("STAGE13.WAD", "STG13.PBL")?;
    let terrain_bytes = terrain_record
        .region
        .get(..512 + 256 * 256)
        .ok_or("STG13.PBL source region is shorter than the PC terrain read")?;
    let terrain = expand_pbl_words(terrain_bytes)?.to_vec();
    let mut pages = Vec::with_capacity(18);
    for page in 0..18 {
        pages.push(match page {
            0..=13 => pdt.source_page(page).ok_or("missing PC PDT page")?.to_vec(),
            16 => terrain.clone(),
            // Stage 13's STG13.PDT is a PDT group, not a sky bitmap. The
            // enclosed hall has no source backdrop bound at this seam.
            _ => vec![0; 256 * 256],
        });
    }
    Ok(Stage13SourceTextures {
        pages,
        groups,
        pdt_descriptors: pdt.descriptors,
    })
}


