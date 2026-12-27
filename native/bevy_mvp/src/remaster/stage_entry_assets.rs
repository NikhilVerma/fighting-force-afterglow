//! Immutable CPU assets prepared alongside an authoritative stage recipe.
//! GPU entities and persistent high scores are deliberately not owned here.
use super::PreparedStageEntry;
use crate::{
    effect_visual, game_audio, impact_visual, post_game_visual, presentation, sky_visual,
    source_hud, stage_scene_visual, stage_visual,
};
use fighting_force_pc_core::pc_asset_repository::AssetRepository;
use std::path::Path;
pub(crate) struct PreparedStageAssets {
    // Sealed only after all source receipts have produced the accepted descriptor.
    pub(super) accepted: Option<super::LoadedStageEntry>,
    pub audio: game_audio::GameAudio,
    pub art: presentation::GameArt,
    pub hud: source_hud::SourceHudArt,
    pub impacts: impact_visual::ImpactArt,
    pub effects: effect_visual::EffectVisualAssets,
    pub scenery11: Option<stage_visual::StageVisualAssets>,
    pub scenery: Option<stage_scene_visual::StageSceneAssets>,
    pub sky: Option<sky_visual::SkyArt>,
    pub post_game: post_game_visual::PostGameArt,
}
impl PreparedStageAssets {
    pub(super) fn prepare(
        repository: &AssetRepository,
        root: &Path,
        entry: &PreparedStageEntry,
        modern: bool,
        audio_enabled: bool,
        silent_probe: bool,
    ) -> Result<Self, String> {
        let stage = &entry.stage.stage_id;
        let exe = entry.collision.executable();
        // Preserve startup's optional audio-bank policy and enabled/probe flags.
        let audio = match game_audio::GameAudio::from_stage(
            repository,
            exe,
            stage,
            audio_enabled,
            silent_probe,
        ) {
            Ok(audio) => audio,
            Err(error) => {
                eprintln!("Stage {} audio bank unavailable: {error}", stage.as_str());
                game_audio::GameAudio::empty(false)
            }
        };
        let art = presentation::GameArt::from_stage(repository, stage)?;
        let hud = source_hud::SourceHudArt::from_stage(repository, root, stage)?;
        let impacts = impact_visual::ImpactArt::from_stage(repository, stage)?;
        let effects = effect_visual::EffectVisualAssets::from_stage(repository, root, stage)?;
        let scenery11 = if stage.as_str() == "11" {
            let assets = if let Some(pair) = &entry.pair {
                stage_visual::StageVisualAssets::from_pc_with_shared_textures(repository, root, &pair.pages)?
            } else {
                stage_visual::StageVisualAssets::from_pc(repository, root)?
            };
            Some(if modern {
                assets.with_modern_atlases()?
            } else {
                assets
            })
        } else {
            None
        };
        let scenery = if stage.as_str() != "11" {
            let assets = stage_scene_visual::StageSceneAssets::from_initialized_stage(
                repository,
                root,
                stage,
                entry.initial_world.as_ref(),
            )?;
            Some(if modern {
                assets.with_modern_atlas()?
            } else {
                assets
            })
        } else {
            None
        };
        let sky = sky_visual::SkyArt::optional_from_stage(repository, stage)?;
        // Validate immutable language bytes without replacing the live score store/session.
        let (language, _) = repository.read_wad("ENGLISH.WAD")?;
        fighting_force_pc_core::pc_frontend_text::FrontendTextCatalog::from_language_wad(
            &language,
        )?;
        let post_game = post_game_visual::PostGameArt::load(repository, exe)?;
        Ok(Self {
            accepted: None,
            audio,
            art,
            hud,
            impacts,
            effects,
            scenery11,
            scenery,
            sky,
            post_game,
        })
    }
}
