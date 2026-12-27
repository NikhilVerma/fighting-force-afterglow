//! Stage 31 texture groups selected by PC 00418f00 and 00413660.

use crate::pc_asset_repository::AssetRepository;
use crate::pc_campaign_texture_pages::CampaignTexturePages;
use crate::pc_character_texture_pages::Descriptor;
use crate::pc_terrain_texture_pixels::expand_pbl_words;

const TERRAIN_DESCRIPTOR_COUNT: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stage31GroupBase {
    pub group: u8,
    pub descriptor_base: usize,
}

pub struct Stage31SourceTextures {
    pub pages: Vec<Vec<u16>>,
    pub groups: Vec<Stage31GroupBase>,
    pub pdt_descriptors: Vec<Descriptor>,
}

pub fn load_stage31_source_textures(
    repository: &AssetRepository,
) -> Result<Stage31SourceTextures, String> {
    let source = CampaignTexturePages::load(repository, "31")?;
    let groups = source.groups.iter().map(|entry| Stage31GroupBase {
        group: entry.group,
        descriptor_base: TERRAIN_DESCRIPTOR_COUNT + entry.descriptor_base,
    }).collect();
    let textures = source.pages;
    let terrain_record = repository.read_record("STAGE31.WAD", "STG31.PBL")?;
    let terrain_bytes = terrain_record
        .region
        .get(..512 + 256 * 256)
        .ok_or("STG31.PBL source region is shorter than the PC terrain read")?;
    let terrain = expand_pbl_words(terrain_bytes)?.to_vec();
    let mut pages = Vec::with_capacity(18);
    for page in 0..18 {
        pages.push(match page {
            0..=13 => textures
                .source_page(page)
                .ok_or("missing PC PDT page")?
                .to_vec(),
            16 => terrain.clone(),
            // The backdrop page needs a Stage 31 presentation comparison.
            _ => vec![0; 256 * 256],
        });
    }
    Ok(Stage31SourceTextures {
        pages,
        groups,
        pdt_descriptors: textures.descriptors,
    })
}
