//! Explicit native finale resource factory. No numbered-stage aliases or video host.
use super::cinematic_track::CinematicTrack;
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository, pc_character_texture_pages::TexturePages,
    pc_level_data::StageMap, pc_stage_scene_resources::SceneModelCatalog,
};
use crate::intro_c1_descriptor::catalog::{self, Scene, SceneCatalog};
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cinematic {
    Island,
    Prison,
}
pub(crate) use fighting_force_pc_core::pc_cinematic_model_draw::ModelDraw;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ModelBinding {
    pub id: i32,
    pub record: &'static str,
    pub group: u8,
    pub draw: ModelDraw,
}
impl Cinematic {
    pub(crate) fn index(self) -> i32 {
        match self {
            Self::Island => 33,
            Self::Prison => 34,
        }
    }
    pub(crate) fn duration(self) -> usize {
        match self {
            Self::Island => 800,
            Self::Prison => 600,
        }
    }
    fn catalog(self) -> Result<&'static SceneCatalog, String> {
        catalog::scene(match self {
            Self::Island => Scene::Island,
            Self::Prison => Scene::Prison,
        })
    }
    /// Track records in the PC's slot order. Slot 0 is the opening camera.
    pub(crate) fn tracks(self) -> Result<&'static [&'static str], String> {
        Ok(&self.catalog()?.tracks)
    }
    /// Loader order. Every draw callback must be one that the renderer knows.
    pub(crate) fn models(self) -> Result<&'static [ModelBinding], String> {
        static BINDINGS: [OnceLock<Vec<ModelBinding>>; 2] = [const { OnceLock::new() }; 2];
        let slot = &BINDINGS[self as usize];
        if let Some(rows) = slot.get() {
            return Ok(rows);
        }
        let rows = self.catalog()?.models.iter()
            .map(|&(id, record, group, callback)| {
                let draw = ModelDraw::from_callback_address(callback)
                    .ok_or_else(|| format!("cinematic model{id:x} has unknown draw callback{callback:x}"))?;
                Ok(ModelBinding { id, record, group, draw })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(slot.get_or_init(|| rows))
    }
    fn archives(self) -> (&'static str, &'static str) {
        match self {
            Self::Island => ("MODELSC9.WAD", "STAGEC9.WAD"),
            Self::Prison => ("MODELC11.WAD", "STAGEC11.WAD"),
        }
    }
}
///Every geometry descriptor index includes the original terrain prefix256.
///The shared PDT descriptors omit that prefix, matching stage_scene_mesh's API.
pub(crate) struct NativeCinematicAssets {
    pub cinematic: Cinematic,
    pub models: SceneModelCatalog,
    pub textures: TexturePages,
    pub group_bases: BTreeMap<u8, i16>,
    pub tracks: BTreeMap<&'static str, CinematicTrack>,
    pub terrain_tiles: [i16; 4096],
    pub terrain: Vec<u16>,
    pub sky: Vec<u16>,
    pub map: StageMap,
    pub static_models: Vec<i32>,
}
impl NativeCinematicAssets {
    pub(crate) fn load(
        repo: &AssetRepository,
        exe: &[u8],
        cinematic: Cinematic,
    ) -> Result<Self, String> {
        let (model_wad, stage_wad) = cinematic.archives();
        let scene = cinematic.catalog()?;
        let [sky_name, pbl_name, mpd_name] = scene.terrain;
        let groups = scene.textures(repo, stage_wad)?;
        let models = cinematic
            .models()?
            .iter()
            .map(|m| crate::cinematic_resource_loader::ModelResource {
                id: m.id,
                record: m.record,
                group: m.group,
            })
            .collect::<Vec<_>>();
        let frames = if cinematic == Cinematic::Island {
            600
        } else {
            300
        };
        let tracks = scene
            .tracks
            .iter()
            .map(|&record| crate::cinematic_resource_loader::TrackResource { record, frames })
            .collect::<Vec<_>>();
        let crate::cinematic_resource_loader::SceneResources {
            models,
            textures,
            group_bases,
            tracks,
            terrain_tiles,
            terrain,
            sky,
            map,
        } = crate::cinematic_resource_loader::load(
            repo,
            exe,
            crate::cinematic_resource_loader::ResourceRecipe {
                source_stage_index: cinematic.index(),
                model_archive: model_wad,
                stage_archive: stage_wad,
                groups: &groups,
                models: &models,
                aliases: &[],
                tracks: &tracks,
                sky: sky_name,
                terrain: pbl_name,
                map: mpd_name,
                model_table: scene.model_table,
            },
        )?;
        //The table is a mesh lookup, not a list of objects to spawn at zero.
        let static_models = match cinematic {
            Cinematic::Island => vec![0x1bc, 0x1bf],
            Cinematic::Prison => vec![0x1c3],
        };
        Ok(Self {
            cinematic,
            models,
            textures,
            group_bases,
            tracks,
            terrain_tiles,
            terrain,
            sky,
            map,
            static_models,
        })
    }
}


