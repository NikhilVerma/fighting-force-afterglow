//! Borrowed immutable presentation data shared by all original campaign scenes.
//! No ownership transfer, scene clock, player identity remap or resource cloning.
use crate::{
    campaign_scene_assets::CampaignSceneResources, cinematic_assets::NativeCinematicAssets,
};
use fighting_force_pc_core::{
    pc_character_texture_pages::TexturePages, pc_stage_scene_resources::SceneModelCatalog,
};
#[derive(Clone, Copy)]
pub(crate) struct SceneRenderResources<'a> {
    pub source_stage_index: i32,
    pub models: &'a SceneModelCatalog,
    pub textures: &'a TexturePages,
    pub terrain_tiles: &'a [i16; 4096],
    pub terrain: &'a [u16],
    pub sky: &'a [u16],
}
impl<'a> SceneRenderResources<'a> {
    pub(crate) fn from_ending(a: &'a NativeCinematicAssets) -> Self {
        Self {
            source_stage_index: a.cinematic.index(),
            models: &a.models,
            textures: &a.textures,
            terrain_tiles: &a.terrain_tiles,
            terrain: &a.terrain,
            sky: &a.sky,
        }
    }
    pub(crate) fn from_campaign(a: &'a CampaignSceneResources) -> Self {
        let r = &a.resources;
        Self {
            source_stage_index: a.source_stage_index,
            models: &r.models,
            textures: &r.textures,
            terrain_tiles: &r.terrain_tiles,
            terrain: &r.terrain,
            sky: &r.sky,
        }
    }
    pub(crate) fn validate_identity(self) -> Result<u8, String> {
        let index = u8::try_from(self.source_stage_index)
            .map_err(|_| "invalid scene presentation identity")?;
        if !(27..=34).contains(&index) {
            return Err("presentation identity is not an original campaign scene".into());
        }
        Ok(index)
    }
}
