//! Stage-index-one RGB555 source pages and PDT bindings from PC 004292b0.
//!
//! The original loader installs the STG12.PBL terrain atlas before these PDT
//! groups. Its 256 terrain descriptors occupy the first descriptor slots.

use crate::pc_asset_repository::AssetRepository;
use crate::pc_character_texture_pages::{Descriptor, TexturePages};
use crate::pc_terrain_texture_pixels::expand_pbl_words;

pub const TERRAIN_DESCRIPTOR_COUNT: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stage12GroupBase {
    pub group: u8,
    pub record: &'static str,
    pub descriptor_base: usize,
}

pub struct Stage12SourceTextures {
    /// Pages 0–13 are PDT, 16 is STG12.PBL, and 17 is STG12.PDT.
    pub pages: Vec<Vec<u16>>,
    /// These bases include the 256 terrain descriptors written first.
    pub groups: Vec<Stage12GroupBase>,
    /// PDT descriptors only; add TERRAIN_DESCRIPTOR_COUNT to index these.
    pub pdt_descriptors: Vec<Descriptor>,
}



fn texture_groups(repository: &AssetRepository) -> Result<Vec<(u8, &'static str)>, String> {
    #[cfg(feature = "owner-data")]
    {
        let mut groups =
            crate::pc_frontend_source_pages::installed_texture_groups(repository, "STAGE12.WAD")?;
        // 004292b0(0) with Hawk and an empty second slot. Retain the
        // installed Hawk entry in numeric order ahead of the enemy banks.
        groups.retain(|(group, _)| !(37..=40).contains(group));
        if !groups.iter().any(|&(group, _)| group == 36) {
            return Err("Stage 12 is missing the Hawk texture group".into());
        }
        Ok(groups)
    }
    
}

pub fn load_stage12_source_textures(
    repository: &AssetRepository,
) -> Result<Stage12SourceTextures, String> {
    let records = texture_groups(repository)?;
    let mut pdt = TexturePages::default();
    let mut groups = Vec::with_capacity(records.len());
    for (group, name) in records {
        let record = repository.read_record("STAGE12.WAD", name)?;
        let offset = pdt.append_normal_group_for_stage(
            &record.region[..record.declared_len], &[0; 128], false, group, 1,
        )?;
        groups.push(Stage12GroupBase {
            group,
            record: name,
            descriptor_base: TERRAIN_DESCRIPTOR_COUNT + offset,
        });
    }
    let terrain_record = repository.read_record("STAGE12.WAD", "STG12.PBL")?;
    // The supplied STG12.PBL declares only 49,664 bytes. Original 00429d40
    // nevertheless reads 512 palette bytes plus 65,536 index bytes from its
    // pointer, continuing into the next record in the WAD allocation. Keep
    // this read at the file-layout boundary so a standalone mod record must
    // explicitly supply the full source region.
    let terrain_bytes = terrain_record.region.get(..512 + 256 * 256)
        .ok_or("STG12.PBL source region is shorter than PC terrain read")?;
    let terrain = expand_pbl_words(terrain_bytes)?.to_vec();
    let sky_record = repository.read_record("STAGE12.WAD", "STG12.PDT")?;
    let sky_bytes = &sky_record.region[..sky_record.declared_len];
    let mut sky = Vec::with_capacity(256 * 256);
    for start in [0x20, 0x10040] {
        let payload = sky_bytes.get(start..start + 0x10000)
            .ok_or("short PC STG12.PDT sky page")?;
        sky.extend(payload.chunks_exact(2)
            .map(|word| u16::from_le_bytes([word[0], word[1]])));
    }
    let mut pages = Vec::with_capacity(18);
    for page in 0..18 {
        pages.push(match page {
            0..=13 => pdt.source_page(page).ok_or("missing PC PDT page")?.to_vec(),
            16 => terrain.clone(),
            17 => sky.clone(),
            _ => vec![0; 256 * 256],
        });
    }
    Ok(Stage12SourceTextures { pages, groups, pdt_descriptors: pdt.descriptors })
}


