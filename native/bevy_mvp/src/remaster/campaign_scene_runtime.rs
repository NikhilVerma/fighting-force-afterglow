//! Authored campaign scene session over the shared clock and canonical services.
use crate::{
    campaign_scene_assets::{CampaignScene, CampaignSceneResources},
    campaign_scene_state::{CampaignSceneState, PreparedCampaignSceneState},
    cinematic_actor_composition::{self, ResolvedIntroActors},
    cinematic_frame_assembler::{self, PreparedCinematicFrame, ViewSettings},
    cinematic_playback_order::{CampaignPlayback, PlaybackServices, PlaybackStatus},
    cinematic_pool_draws::{self, PreparedPoolDraws},
    cinematic_pools::{self, DrawCapabilities, PoolSnapshot},
    cinematic_render_offsets::RenderOffsets,
    cinematic_render_resources::SceneRenderResources,
    cinematic_runtime::{CanonicalPools, CapturedInput},
    cinematic_track::CameraSample,
    finale_flow::SceneOutcome,
    intro_c1_actor_assets::IntroActorAssets,
};
use fighting_force_pc_core::{
    pc_scene_matrix::SceneMatrix, pc_scene_static_initializer::SourceSceneObject,
};
#[derive(Clone, Copy)]
pub(crate) struct RenderContext {
    pub stage_progress: i32,
    pub matrix_mode: i32,
    pub player0_xz: [i32; 2],
}
pub(crate) trait CampaignBackend {
    fn preflight_scene(
        &mut self,
        assets: &CampaignSceneResources,
        state: &CampaignSceneState,
        offsets: &RenderOffsets,
    ) -> Result<(), String>;
    fn activate_scene(&mut self, assets: &CampaignSceneResources) -> Result<(), String>;
    fn publish_frame(
        &mut self,
        frame: &PreparedCinematicFrame,
        pools: &PreparedPoolDraws,
        actors: &ResolvedIntroActors,
    ) -> Result<(), String>;
    fn request_finish(&mut self, scene: CampaignScene, outcome: SceneOutcome)
    -> Result<(), String>;
}
#[derive(Clone)]
pub(crate) struct CampaignPublishedSnapshot {
    pub timeline_tick: usize,
    pub draw_frame: usize,
    pub camera: CameraSample,
    pub scene: CampaignSceneState,
    pub pools: PoolSnapshot,
    pub draw_rows: Vec<SourceSceneObject>,
    pub context: RenderContext,
}
#[derive(Clone)]
pub(crate) struct CampaignSession {
    pub scene: CampaignSceneState,
    pub playback: CampaignPlayback,
    pub last_published: Option<CampaignPublishedSnapshot>,
}
struct Frame {
    tick: usize,
    camera: CameraSample,
}
struct Services<'a, B> {
    exe: &'a [u8],
    assets: &'a CampaignSceneResources,
    actors: Option<&'a IntroActorAssets>,
    state: &'a mut CampaignSceneState,
    pools: CanonicalPools<'a>,
    offsets: &'a RenderOffsets,
    settings: &'a ViewSettings,
    context: RenderContext,
    backend: &'a mut B,
    input: CapturedInput,
    frame: Option<Frame>,
    last_published: &'a mut Option<CampaignPublishedSnapshot>,
    reset_pools: bool,
}
fn camera(assets: &CampaignSceneResources, tick: usize) -> Result<CameraSample, String> {
    let name = match assets.scene {
        CampaignScene::Introduction => crate::intro_c1_descriptor::CAMERA_TRACK,
        CampaignScene::Transition(kind) => {
            crate::interstage_descriptors::INTERSTAGE
                .iter()
                .find(|d| d.scene == kind)
                .ok_or("campaign descriptor absent")?
                .tracks[0]
        }
    };
    assets
        .resources
        .tracks
        .get(name)
        .ok_or("authored campaign camera absent")?
        .camera(tick, assets.camera_limit)
}
impl CampaignSession {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn begin(
        exe: &[u8],
        assets: &CampaignSceneResources,
        actors: Option<&IntroActorAssets>,
        mut prepared: PreparedCampaignSceneState,
        pools: CanonicalPools<'_>,
        offsets: &RenderOffsets,
        settings: &ViewSettings,
        context: RenderContext,
        backend: &mut impl CampaignBackend,
    ) -> Result<Self, String> {
        if prepared.post_load_rng != pools.combat.rng_state() {
            return Err("campaign post-map RNG has not been committed to shared owner".into());
        }
        let mut last_published = None;
        let mut services = Services {
            exe,
            assets,
            actors,
            state: &mut prepared.state,
            pools,
            offsets,
            settings,
            context,
            backend,
            input: CapturedInput {
                skip_requested: false,
            },
            frame: None,
            last_published: &mut last_published,
            reset_pools: true,
        };
        let playback = CampaignPlayback::begin(assets.scene, &mut services)?;
        Ok(Self {
            scene: prepared.state,
            playback,
            last_published,
        })
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn advance(
        &mut self,
        exe: &[u8],
        assets: &CampaignSceneResources,
        actors: Option<&IntroActorAssets>,
        pools: CanonicalPools<'_>,
        offsets: &RenderOffsets,
        settings: &ViewSettings,
        context: RenderContext,
        input: CapturedInput,
        backend: &mut impl CampaignBackend,
    ) -> Result<PlaybackStatus, String> {
        let mut services = Services {
            exe,
            assets,
            actors,
            state: &mut self.scene,
            pools,
            offsets,
            settings,
            context,
            backend,
            input,
            frame: None,
            last_published: &mut self.last_published,
            reset_pools: false,
        };
        self.playback.advance(&mut services)
    }
    ///Rebuild only the retained successful publication; no clock/RNG/audio updates.
    pub(crate) fn republish(
        &self,
        exe: &[u8],
        assets: &CampaignSceneResources,
        actors: Option<&IntroActorAssets>,
        offsets: &RenderOffsets,
        settings: &ViewSettings,
        backend: &mut impl CampaignBackend,
    ) -> Result<(), String> {
        let saved = self
            .last_published
            .as_ref()
            .ok_or("campaign scene has no successful publication")?;
        let (frame, pools, actors) =
            prepare_publication(exe, assets, actors, saved, offsets, settings)?;
        backend.publish_frame(&frame, &pools, &actors)
    }
}
impl<B: CampaignBackend> PlaybackServices<CampaignScene> for Services<'_, B> {
    fn prepare(&mut self, scene: CampaignScene) -> Result<(), String> {
        if scene != self.assets.scene || scene != self.state.scene {
            return Err("campaign scene resource/state mismatch".into());
        }
        if (scene == CampaignScene::Introduction) != self.actors.is_some() {
            return Err("campaign scene selected actor assets mismatch".into());
        }
        self.state.validate(self.assets)?;
        let (effects, items) = cinematic_pool_draws::implemented_capabilities()?;
        cinematic_pools::preflight(&DrawCapabilities {
            effects: &effects,
            items: &items,
        })?;
        self.backend
            .preflight_scene(self.assets, self.state, self.offsets)?;
        if self.reset_pools {
            self.pools.effects.reset(self.exe)?;
            self.pools.items.reset(&[]);
            self.pools.sounds.clear_pending();
        }
        self.backend.activate_scene(self.assets)
    }
    fn sample_camera(&mut self, scene: CampaignScene, tick: usize) -> Result<(), String> {
        if scene != self.state.scene || scene != self.assets.scene {
            return Err("campaign sample identity mismatch".into());
        }
        self.frame = Some(Frame {
            tick,
            camera: camera(self.assets, tick)?,
        });
        Ok(())
    }
    fn timeline(&mut self, _: CampaignScene, tick: usize) -> Result<(), String> {
        let frame = self
            .frame
            .as_mut()
            .ok_or("campaign timeline lacks sampled frame")?;
        if frame.tick != tick {
            return Err("campaign camera/timeline drift".into());
        }
        frame.camera = self.state.advance_timeline(
            self.exe,
            self.assets,
            tick,
            self.pools.items,
            self.pools.effects,
            self.pools.combat,
            self.pools.sounds,
        )?;
        Ok(())
    }
    fn advance_world(&mut self, draw_frame: usize) -> Result<(), String> {
        let frame = self
            .frame
            .as_ref()
            .ok_or("campaign world lacks source frame")?;
        if frame.tick.checked_add(1) != Some(draw_frame) {
            return Err("campaign clock increment boundary mismatch".into());
        }
        self.state.advance_world(self.pools.sounds)?;
        if let Some(assets) = self.actors {
            self.state.advance_intro_actors(
                assets,
                self.exe,
                i32::try_from(draw_frame).map_err(|_| "campaign draw frame overflow")?,
                frame.camera,
            )?;
        }
        Ok(())
    }
    fn publish_scene(&mut self, draw_frame: usize) -> Result<(), String> {
        let frame = self
            .frame
            .as_ref()
            .ok_or("campaign publication lacks source frame")?;
        let mut context = self.context;
        if let Some(actors) = self.state.intro_actors.as_ref() {
            let player = actors
                .players
                .first()
                .ok_or("campaign intro lacks selected player")?;
            context.player0_xz = [player.position[0], player.position[2]];
        }
        let draw_rows = crate::campaign_scene_draw_copy::prepare_draw_copy(
            self.exe,
            SceneRenderResources::from_campaign(self.assets),
            &self.state.rows,
            self.state.count,
            i32::try_from(draw_frame).map_err(|_| "campaign draw frame overflow")?,
            frame.camera,
            context.matrix_mode,
            context.player0_xz,
            || Ok(self.pools.combat.shared_random_word()),
        )?;
        let (effects, items) = cinematic_pool_draws::implemented_capabilities()?;
        let pools = cinematic_pools::snapshot(
            self.pools.effects,
            self.pools.items,
            &DrawCapabilities {
                effects: &effects,
                items: &items,
            },
        )?;
        let saved = CampaignPublishedSnapshot {
            timeline_tick: frame.tick,
            draw_frame,
            camera: frame.camera,
            scene: self.state.clone(),
            pools,
            draw_rows,
            context,
        };
        let (frame, pools, actors) = prepare_publication(
            self.exe,
            self.assets,
            self.actors,
            &saved,
            self.offsets,
            self.settings,
        )?;
        self.backend.publish_frame(&frame, &pools, &actors)?;
        *self.last_published = Some(saved);
        Ok(())
    }
    fn advance_effects(&mut self) -> Result<(), String> {
        self.pools.effects.advance(self.pools.combat)
    }
    fn advance_items(&mut self) -> Result<(), String> {
        cinematic_pools::advance_items_only(
            self.exe,
            self.pools.items,
            self.pools.combat,
            self.frame
                .as_ref()
                .ok_or("campaign item update lacks camera")?
                .camera
                .yaw,
        )
    }
    fn skip_requested(&mut self) -> Result<bool, String> {
        Ok(self.input.skip_requested)
    }
    fn finish(&mut self, scene: CampaignScene, outcome: SceneOutcome) -> Result<(), String> {
        self.backend.request_finish(scene, outcome)
    }
}
pub(crate) fn prepare_publication(
    exe: &[u8],
    assets: &CampaignSceneResources,
    actors: Option<&IntroActorAssets>,
    saved: &CampaignPublishedSnapshot,
    offsets: &RenderOffsets,
    settings: &ViewSettings,
) -> Result<
    (
        PreparedCinematicFrame,
        PreparedPoolDraws,
        ResolvedIntroActors,
    ),
    String,
> {
    if saved.scene.scene != assets.scene
        || saved.timeline_tick.checked_add(1) != Some(saved.draw_frame)
        || saved.timeline_tick >= assets.duration
    {
        return Err("campaign publication identity/clock mismatch".into());
    }
    let draw_frame = i32::try_from(saved.draw_frame).map_err(|_| "campaign draw frame overflow")?;
    let resources = SceneRenderResources::from_campaign(assets);
    crate::campaign_scene_draw_copy::validate_draw_copy(
        exe,
        resources,
        &saved.scene.rows,
        saved.scene.count,
        draw_frame,
        saved.camera,
        saved.context.matrix_mode,
        saved.context.player0_xz,
        &saved.draw_rows,
    )?;
    let settings = ViewSettings {
        output: settings.output,
        constants: settings.constants,
        center_shift: crate::cinematic_viewport::horizontal_shift(saved.scene.shake.horizontal)?,
        fog: settings.fog,
        prior_shade: settings.prior_shade,
    };
    let (policy, projection) =
        cinematic_frame_assembler::prepare_projection(assets.source_stage_index, 100, &settings)?;
    let models = crate::cinematic_frame_composition::resolve_campaign(
        exe,
        resources,
        saved.camera,
        &saved.draw_rows,
        draw_frame,
        saved.context.stage_progress,
        saved.context.matrix_mode,
        saved.context.player0_xz,
        100,
        &projection,
    )?;
    let mut parent = SceneMatrix::identity();
    parent.rotate_x(exe, i32::from(saved.camera.pitch))?;
    parent.rotate_y(exe, i32::from(saved.camera.yaw))?;
    let pools = cinematic_pool_draws::prepare_resources(
        exe,
        resources,
        saved.camera,
        &saved.pools,
        offsets,
        &projection,
        parent,
        models.light_after,
    )?;
    let actors = match (assets.scene, actors, saved.scene.intro_actors.as_ref()) {
        (CampaignScene::Introduction, Some(banks), Some(state)) => {
            let snapshots = state.render_current(banks, exe, draw_frame, saved.camera)?;
            cinematic_actor_composition::resolve(
                exe,
                resources,
                banks,
                &snapshots,
                &projection,
                pools.light_after,
            )?
        }
        (CampaignScene::Transition(_), None, None) => ResolvedIntroActors {
            players: Vec::new(),
            light_after: pools.light_after,
        },
        _ => return Err("campaign publication actor state/assets mismatch".into()),
    };
    let frame = cinematic_frame_assembler::complete_frame(
        saved.camera,
        draw_frame,
        models,
        policy,
        projection.viewport,
    )?;
    Ok((frame, pools, actors))
}


