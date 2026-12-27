//! Shared page assembly for source-selected stage PDT/PBL/backdrop resources.

use crate::pc_asset_repository::AssetRepository;
use crate::pc_campaign_texture_pages::CampaignTexturePages;
use crate::pc_character_texture_pages::Descriptor;
use crate::pc_terrain_texture_pixels::expand_pbl_words;

const TERRAIN_DESCRIPTOR_COUNT: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CampaignGroupBase {
    pub group: u8,
    pub descriptor_base: usize,
}

pub struct CampaignSourceTextures {
    pub pages: Vec<Vec<u16>>,
    pub groups: Vec<CampaignGroupBase>,
    pub pdt_descriptors: Vec<Descriptor>,
}

pub fn load_campaign_source_textures(
    repository: &AssetRepository,
    stage: &str,
    backdrop_record: &str,
) -> Result<CampaignSourceTextures, String> {
    load_campaign_source_textures_inner(repository,stage,Some(backdrop_record))
}

///448320/448370 reset the source surfaces and load terrain without429B10.
///An available STG11.PDT in the archive is not an active backdrop selection.
pub fn load_campaign_source_textures_without_backdrop(repository:&AssetRepository,stage:&str)->Result<CampaignSourceTextures,String>{
    load_campaign_source_textures_inner(repository,stage,None)
}
fn load_campaign_source_textures_inner(repository:&AssetRepository,stage:&str,backdrop_record:Option<&str>)->Result<CampaignSourceTextures,String>{
    let archive = format!("STAGE{stage}.WAD");
    let source = CampaignTexturePages::load(repository, stage)?;
    let groups = source
        .groups
        .iter()
        .map(|entry| CampaignGroupBase {
            group: entry.group,
            descriptor_base: TERRAIN_DESCRIPTOR_COUNT + entry.descriptor_base,
        })
        .collect();
    let textures = source.pages;
    let terrain_record = repository.read_record(&archive, &format!("STG{stage}.PBL"))?;
    let terrain_bytes = terrain_record
        .region
        .get(..512 + 256 * 256)
        .ok_or("stage PBL source region is shorter than the PC terrain read")?;
    let terrain = expand_pbl_words(terrain_bytes)?.to_vec();
    // Recovered stage loaders select this backdrop through00429b10.
    let mut sky=vec![0;256*256];
    if let Some(backdrop_record)=backdrop_record{
        let backdrop = repository.read_record(&archive, backdrop_record)?;
        let bytes = &backdrop.region[..backdrop.declared_len];
        sky.clear();
        for start in [0x20, 0x10040] {
            let half=bytes.get(start..start+0x10000).ok_or("short source backdrop")?;
            sky.extend(half.chunks_exact(2).map(|word|u16::from_le_bytes([word[0],word[1]])));
        }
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
    Ok(CampaignSourceTextures {
        pages,
        groups,
        pdt_descriptors: textures.descriptors,
    })
}
