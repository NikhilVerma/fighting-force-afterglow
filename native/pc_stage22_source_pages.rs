//! Stage-index-six source texture groups from PC 00418f00/00448020.

use crate::pc_asset_repository::AssetRepository;
use crate::pc_character_texture_pages::{Descriptor, TexturePages};
use crate::pc_terrain_texture_pixels::expand_pbl_words;

const TERRAIN_DESCRIPTOR_COUNT: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stage22GroupBase {
    pub group: u8,
    pub descriptor_base: usize,
}

pub struct Stage22SourceTextures {
    pub pages: Vec<Vec<u16>>,
    pub groups: Vec<Stage22GroupBase>,
    pub pdt_descriptors: Vec<Descriptor>,
}

/// PC 004132e0 binds road geometry to group 14, props to 70 and break parts
/// to 71. Hawk is the preloaded player. Keep group order because aliases
/// inherit the preceding descriptor placement.
fn texture_groups(repository: &AssetRepository) -> Result<Vec<(u8, &'static str)>, String> {
    #[cfg(feature = "owner-data")]
    {
        let mut groups =
            crate::pc_frontend_source_pages::installed_texture_groups(repository, "STAGE22.WAD")?;
        groups.retain(|(group, _)| !(37..=40).contains(group));
        Ok(groups)
    }
    
}

pub fn load_stage22_source_textures(
    repository: &AssetRepository,
) -> Result<Stage22SourceTextures, String> {
    let records = texture_groups(repository)?;
    let mut pdt = TexturePages::default();
    let mut groups = Vec::with_capacity(records.len());
    for (group, record_name) in records {
        let record = repository.read_record("STAGE22.WAD", record_name)?;
        let offset = pdt.append_normal_group_for_stage(
            &record.region[..record.declared_len],
            &[0; 128],
            false,
            group,
            6,
        )?;
        groups.push(Stage22GroupBase {
            group,
            descriptor_base: TERRAIN_DESCRIPTOR_COUNT + offset,
        });
    }
    let terrain_record = repository.read_record("STAGE22.WAD", "STG22.PBL")?;
    let terrain_bytes = terrain_record
        .region
        .get(..512 + 256 * 256)
        .ok_or("STG22.PBL source region is shorter than PC 00429d40 read")?;
    let terrain = expand_pbl_words(terrain_bytes)?.to_vec();
    let sky_record = repository.read_record("STAGE22.WAD", "STG21.PDT")?;
    let sky_bytes = &sky_record.region[..sky_record.declared_len];
    let mut sky = Vec::with_capacity(256 * 256);
    for start in [0x20, 0x10040] {
        let half = sky_bytes
            .get(start..start + 0x10000)
            .ok_or("short Stage 22 inherited sky page")?;
        sky.extend(half.chunks_exact(2).map(|word| u16::from_le_bytes([word[0], word[1]])));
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
    Ok(Stage22SourceTextures {
        pages,
        groups,
        pdt_descriptors: pdt.descriptors,
    })
}
