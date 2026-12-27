//! Original PC front-end atlas and STGFE terrain/sky source words.
//!
//! 0042ec10 selects stage 0x1a and calls 00443810(1), which reaches the
//! group-ordered 004292b0 atlas builder. Its 00448390 callback loads the
//! STGFE.PDT sky and STGFE.PBL terrain through 00429b10/00429d40.

use crate::pc_asset_repository::AssetRepository;
use crate::pc_character_texture_pages::TexturePages;
use crate::pc_terrain_texture_pixels::expand_pbl_words;

#[cfg(feature = "owner-data")]
#[path = "pc_local_scene_textures.rs"]
mod installed;

#[cfg(feature = "owner-data")]
pub(crate) use installed::groups as installed_texture_groups;

/// 0042ec10 passes 1 to 004292b0, which then skips the player-kind filter.
/// Every texture group present in the front-end archive loads.
pub fn frontend_texture_groups(
    repository: &AssetRepository,
) -> Result<Vec<(u8, &'static str)>, String> {
    #[cfg(feature = "owner-data")]
    {
        installed_texture_groups(repository, "STAGEFE.WAD")
    }
    
}

pub fn load_frontend_atlas(repository: &AssetRepository) -> Result<TexturePages, String> {
    let mut pages = TexturePages::default();
    for (group, name) in frontend_texture_groups(repository)? {
        let record = repository.read_record("STAGEFE.WAD", name)?;
        pages.append_normal_group_for_stage(
            &record.region[..record.declared_len], &[0; 128], false, group, 0x1a,
        )?;
    }
    Ok(pages)
}

pub fn load_frontend_source_pages(repository: &AssetRepository) -> Result<Vec<Vec<u16>>, String> {
    let atlas = load_frontend_atlas(repository)?;
    let pbl = repository.read_record("STAGEFE.WAD", "STGFE.PBL")?;
    let terrain = expand_pbl_words(&pbl.region[..pbl.declared_len])?;
    let sky = repository.read_record("STAGEFE.WAD", "STGFE.PDT")?;
    let source = &sky.region[..sky.declared_len];
    let mut sky_page = Vec::with_capacity(256 * 256);
    for start in [0x20, 0x10040] {
        let words = source.get(start..start + 0x10000).ok_or("short STGFE.PDT sky page")?;
        sky_page.extend(words.chunks_exact(2).map(|word| u16::from_le_bytes([word[0], word[1]])));
    }
    let mut pages = Vec::with_capacity(18);
    for page in 0..18 {
        pages.push(match page {
            0..=13 => atlas.source_page(page).ok_or("missing PC PDT page")?.to_vec(),
            16 => terrain.clone(),
            17 => sky_page.clone(),
            _ => vec![0; 256 * 256],
        });
    }
    Ok(pages)
}
