//! Stage 41 texture groups selected by PC 00418f00 and 00414970.

use crate::pc_asset_repository::AssetRepository;
use crate::pc_campaign_texture_pages::CampaignTexturePages;
use crate::pc_character_texture_pages::Descriptor;
use crate::pc_terrain_texture_pixels::expand_pbl_words;

const TERRAIN_DESCRIPTOR_COUNT: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stage41GroupBase {
    pub group: u8,
    pub descriptor_base: usize,
}

pub struct Stage41SourceTextures {
    pub pages: Vec<Vec<u16>>,
    pub groups: Vec<Stage41GroupBase>,
    pub pdt_descriptors: Vec<Descriptor>,
}

pub fn load_stage41_source_textures(
    repository: &AssetRepository,
) -> Result<Stage41SourceTextures, String> {
    load_subway_source_textures(repository, "41")
}

/// 00448140/00448170 use each map's PBL and the inherited STG33A sky.
pub fn load_subway_source_textures(
    repository: &AssetRepository, stage: &str,
) -> Result<Stage41SourceTextures, String> {
    if !matches!(stage, "41" | "42") { return Err("unverified subway texture stage".into()); }
    let archive = format!("STAGE{stage}.WAD");
    let source = CampaignTexturePages::load(repository, stage)?;
    let groups = source
        .groups
        .iter()
        .map(|entry| Stage41GroupBase {
            group: entry.group,
            descriptor_base: TERRAIN_DESCRIPTOR_COUNT + entry.descriptor_base,
        })
        .collect();
    let textures = source.pages;
    let terrain_record = repository.read_record(&archive, &format!("STG{stage}.PBL"))?;
    let terrain_bytes = terrain_record
        .region
        .get(..512 + 256 * 256)
        .ok_or("STG41.PBL source region is shorter than the PC terrain read")?;
    let terrain = expand_pbl_words(terrain_bytes)?.to_vec();
    // PC 00448140 loads this inherited backdrop through 00429b10.
    let backdrop = repository.read_record(&archive, "STG33A.PDT")?;
    let bytes = &backdrop.region[..backdrop.declared_len];
    let mut sky = Vec::with_capacity(256 * 256);
    for start in [0x20, 0x10040] {
        let half = bytes
            .get(start..start + 0x10000)
            .ok_or("short Stage 41 inherited STG33A.PDT backdrop")?;
        sky.extend(
            half.chunks_exact(2)
                .map(|word| u16::from_le_bytes([word[0], word[1]])),
        );
    }
    let mut pages = Vec::with_capacity(18);
    for page in 0..18 {
        pages.push(match page {
            0..=13 => textures
                .source_page(page)
                .ok_or("missing PC PDT page")?
                .to_vec(),
            16 => terrain.clone(),
            17 => sky.clone(),
            _ => vec![0; 256 * 256],
        });
    }
    Ok(Stage41SourceTextures {
        pages,
        groups,
        pdt_descriptors: textures.descriptors,
    })
}
