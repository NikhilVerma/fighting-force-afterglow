//! Stage-index-five source texture groups from PC 00418f00/00447ff0.

use crate::pc_asset_repository::AssetRepository;
use crate::pc_campaign_texture_pages::CampaignTexturePages;
use crate::pc_character_texture_pages::Descriptor;
use crate::pc_assets::{self, CharacterTextureAtlas, RgbaSheet};
use crate::pc_terrain_texture_pixels::expand_pbl_words;

const TERRAIN_DESCRIPTOR_COUNT: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stage21GroupBase {
    pub group: u8,
    pub descriptor_base: usize,
}

pub struct Stage21SourceTextures {
    pub pages: Vec<Vec<u16>>,
    pub groups: Vec<Stage21GroupBase>,
    pub pdt_descriptors: Vec<Descriptor>,
}

pub fn load_stage21_source_textures(
    repository: &AssetRepository,
) -> Result<Stage21SourceTextures, String> {
    let source = CampaignTexturePages::load(repository, "21")?;
    let groups = source.groups.iter().map(|entry| Stage21GroupBase {
        group: entry.group,
        descriptor_base: TERRAIN_DESCRIPTOR_COUNT + entry.descriptor_base,
    }).collect();
    let pdt = source.pages;
    let terrain_record = repository.read_record("STAGE21.WAD", "STG21.PBL")?;
    let terrain_bytes = terrain_record
        .region
        .get(..512 + 256 * 256)
        .ok_or("STG21.PBL source region is shorter than PC 00429d40 read")?;
    let terrain = expand_pbl_words(terrain_bytes)?.to_vec();
    let sky_record = repository.read_record("STAGE21.WAD", "STG21.PDT")?;
    let sky_bytes = &sky_record.region[..sky_record.declared_len];
    let mut sky = Vec::with_capacity(256 * 256);
    for start in [0x20, 0x10040] {
        let half = sky_bytes
            .get(start..start + 0x10000)
            .ok_or("short Stage 21 sky page")?;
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
    Ok(Stage21SourceTextures {
        pages,
        groups,
        pdt_descriptors: pdt.descriptors,
    })
}

/// Resolve a character's local texture ordinals through the PC's stage-wide
/// descriptor table. OBJECT.PDT contains small alias records that refer to
/// pixels placed by preceding groups, so parsing it as an isolated PDT fails.
pub fn character_atlas(
    textures: &Stage21SourceTextures,
    group: u8,
    descriptor_span_records: usize,
) -> Result<CharacterTextureAtlas, String> {
    let base = textures.groups.iter().find(|row| row.group == group)
        .ok_or_else(|| format!("Stage 21 texture group {group} is missing"))?
        .descriptor_base
        .checked_sub(TERRAIN_DESCRIPTOR_COUNT)
        .ok_or("character group precedes terrain descriptors")?;
    let descriptors = textures.pdt_descriptors
        .get(base..base + descriptor_span_records * 2)
        .ok_or_else(|| format!("Stage 21 character group {group} is short"))?
        .iter()
        .map(|descriptor| pc_assets::pc_character_texture_pages::Descriptor {
            bounds: descriptor.bounds,
            size: descriptor.size,
            flags: descriptor.flags,
            page: descriptor.page,
        })
        .collect();
    let mut pixels = vec![0; 1024 * 1024 * 4];
    for (page, source) in textures.pages.iter().take(14).enumerate() {
        for (index, &word) in source.iter().enumerate() {
            let x = (page % 4) * 256 + index % 256;
            let y = (page / 4) * 256 + index / 256;
            let at = (y * 1024 + x) * 4;
            pixels[at..at + 4].copy_from_slice(&pc_assets::pc_rgb555_rgba(word));
        }
    }
    Ok(CharacterTextureAtlas {
        sheet: RgbaSheet { width: 1024, height: 1024, pixels },
        descriptors,
    })
}
