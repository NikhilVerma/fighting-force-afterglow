//!Shared CPU resource loading for original in-engine scenes.
//!Timeline, render callbacks and live GPU ownership stay with their callers.
use crate::cinematic_track::CinematicTrack;
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository,
    pc_character_texture_pages::TexturePages,
    pc_level_data::{self, StageMap},
    pc_stage_scene_resources::{SceneModelCatalog, SceneModelSpec},
    pc_terrain_texture_pixels::expand_pbl_words,
};
use std::collections::BTreeMap;

pub(crate) struct ModelResource {
    pub id: i32,
    pub record: &'static str,
    pub group: u8,
}
pub(crate) struct TrackResource {
    pub record: &'static str,
    pub frames: usize,
}
pub(crate) struct ResourceRecipe<'a> {
    pub source_stage_index: i32,
    pub model_archive: &'static str,
    pub stage_archive: &'static str,
    pub groups: &'a [(u8, &'static str)],
    pub models: &'a [ModelResource],
    pub aliases: &'a [(i32, i32)],
    pub tracks: &'a [TrackResource],
    pub sky: &'static str,
    pub terrain: &'static str,
    pub map: &'static str,
    pub model_table: u32,
}
pub(crate) struct SceneResources {
    pub models: SceneModelCatalog,
    pub textures: TexturePages,
    pub group_bases: BTreeMap<u8, i16>,
    pub tracks: BTreeMap<&'static str, CinematicTrack>,
    pub terrain_tiles: [i16; 4096],
    pub terrain: Vec<u16>,
    pub sky: Vec<u16>,
    pub map: StageMap,
}
pub(crate) fn load(
    repo: &AssetRepository,
    exe: &[u8],
    recipe: ResourceRecipe<'_>,
) -> Result<SceneResources, String> {
    let mut textures = TexturePages::default();
    let mut group_bases = BTreeMap::new();
    let mut prior = None;
    for &(group, name) in recipe.groups {
        if prior.is_some_and(|previous| group <= previous) {
            return Err("cinematic PDT groups must retain ascending source order".into());
        }
        prior = Some(group);
        let source = repo.read_record(recipe.stage_archive, name)?;
        let base = textures.append_normal_group_for_stage(
            &source.region[..source.declared_len],
            &[0; 128],
            false,
            group,
            recipe.source_stage_index,
        )?;
        group_bases.insert(
            group,
            i16::try_from(base + 256).map_err(|_| "cinematic descriptor base overflow")?,
        );
    }
    let specs = recipe
        .models
        .iter()
        .map(|model| {
            Ok(SceneModelSpec {
                model_id: model.id,
                archive: recipe.model_archive,
                record: model.record,
                descriptor_group_base: *group_bases.get(&model.group).ok_or_else(|| {
                    format!(
                        "cinematic model{:x} has no source descriptor base for group{}",
                        model.id, model.group
                    )
                })?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let mut models = SceneModelCatalog::load(repo, &specs)?;
    for &(destination, source) in recipe.aliases {
        models.alias(destination, source)?;
    }
    for (id, model) in models.iter() {
        for face in &model.faces {
            if face.line {
                continue;
            }
            let index = usize::try_from(i32::from(face.descriptor_index) - 256)
                .map_err(|_| format!("cinematic model{id:x} face precedes PDT table"))?;
            let descriptor = textures
                .descriptors
                .get(index)
                .ok_or_else(|| format!("cinematic model{id:x} face outside PDT table"))?;
            if descriptor.page >= 14 {
                return Err(format!(
                    "cinematic model{id:x} face page outside packed PDT pages"
                ));
            }
        }
    }
    let mut tracks = BTreeMap::new();
    for spec in recipe.tracks {
        let source = repo.read_record(recipe.model_archive, spec.record)?;
        let track = CinematicTrack::parse(&source.region[..source.declared_len])?;
        if track.len() != spec.frames {
            return Err(format!(
                "{} has{} rows, source requires{}",
                spec.record,
                track.len(),
                spec.frames
            ));
        }
        if tracks.insert(spec.record, track).is_some() {
            return Err("duplicate cinematic track recipe".into());
        }
    }
    let pbl = repo.read_record(recipe.stage_archive, recipe.terrain)?;
    //429D40 reads the loaded allocation beyond short declared PBL records.
    let terrain = expand_pbl_words(
        pbl.region
            .get(..512 + 65536)
            .ok_or("cinematic PBL allocation truncated")?,
    )?
    .to_vec();
    let source = repo.read_record(recipe.stage_archive, recipe.sky)?;
    let mut sky = Vec::with_capacity(65536);
    for at in [0x20, 0x10040] {
        sky.extend(
            source
                .region
                .get(at..at + 0x10000)
                .ok_or("cinematic sky half truncated")?
                .chunks_exact(2)
                .map(|p| u16::from_le_bytes([p[0], p[1]])),
        );
    }
    let mpd = repo.read_record(recipe.stage_archive, recipe.map)?;
    let terrain_tiles =
        fighting_force_pc_core::pc_terrain_faces::map_tiles(&mpd.region[..mpd.declared_len])
            .ok_or("cinematic MPD terrain truncated")?;
    let map = pc_level_data::stage_map_with_model_table(
        exe,
        &mpd.region[..mpd.declared_len],
        recipe.model_table,
    )?;
    Ok(SceneResources {
        models,
        textures,
        group_bases,
        tracks,
        terrain_tiles,
        terrain,
        sky,
        map,
    })
}
