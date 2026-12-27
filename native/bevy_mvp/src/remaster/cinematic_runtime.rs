//!Native scene runtime: one clock, canonical scene/pools/RNG and publication.
use crate::{
    cinematic_assets::{Cinematic, NativeCinematicAssets},
    cinematic_frame_assembler::{self, CanonicalScene, PreparedCinematicFrame, ViewSettings},
    cinematic_frame_composition::ProjectionPolicy,
    cinematic_playback_order::{CinematicPlayback, PlaybackServices, PlaybackStatus},
    cinematic_pool_draws::{self, PreparedPoolDraws},
    cinematic_pools::{self, DrawCapabilities},
    cinematic_render_offsets::RenderOffsets,
    cinematic_scene_state::{CinematicSceneState, PreparedSceneState},
    cinematic_track::CameraSample,
    cinematic_viewport,
    enemy_combat::CombatDirector,
    finale_flow::SceneOutcome,
    game::{world_effects::WorldEffects, world_items::WorldItems},
    game_audio::SoundCueQueue,
};
use fighting_force_pc_core::{
    pc_model_vertices_mode1::ModelColorMode, pc_scene_matrix::SceneMatrix,
};
#[derive(Clone, Copy)]
pub(crate) struct CapturedInput {
    pub skip_requested: bool,
}
///Actual native GPU/audio owners, implemented by root. Every operation is
///required; no Windows message pump, fake fade or default-success service.
pub(crate) trait NativeBackend {
    fn preflight_scene(
        &mut self,
        assets: &NativeCinematicAssets,
        state: &CinematicSceneState,
        offsets: &RenderOffsets,
    ) -> Result<(), String>;
    fn activate_scene(&mut self, assets: &NativeCinematicAssets) -> Result<(), String>;
    fn actors_disabled(&self) -> bool;
    fn publish_frame(
        &mut self,
        frame: &PreparedCinematicFrame,
        pools: &PreparedPoolDraws,
    ) -> Result<(), String>;
    ///Record completion after publication; do not tear down views this tick.
    ///Host acknowledges it only after a later engine presentation FrameCount.
    fn request_finish(&mut self, kind: Cinematic, outcome: SceneOutcome) -> Result<(), String>;
}
///Only semantic state and one source clock. Actual assets/pools/graphics stay
///with their existing owners; borrowed services live for one invocation only.
#[derive(Clone)]
pub(crate) struct CinematicSession {
    pub scene: CinematicSceneState,
    pub playback: CinematicPlayback,
    pub last_published: Option<PublishedSnapshot>,
}
///Presentation state at the pre-pool-update boundary, not a second clock.
#[derive(Clone)]
pub(crate) struct PublishedSnapshot {
    pub timeline_tick: usize,
    pub draw_frame: usize,
    pub scene: CinematicSceneState,
    pub pools: cinematic_pools::PoolSnapshot,
}
pub(crate) struct CanonicalPools<'a> {
    pub items: &'a mut WorldItems,
    pub effects: &'a mut WorldEffects,
    pub combat: &'a mut CombatDirector,
    pub sounds: &'a mut SoundCueQueue,
}
struct SourceFrame {
    tick: usize,
    camera: CameraSample,
}
struct Services<'a, B> {
    exe: &'a [u8],
    assets: &'a NativeCinematicAssets,
    state: &'a mut CinematicSceneState,
    pools: CanonicalPools<'a>,
    offsets: &'a RenderOffsets,
    settings: &'a ViewSettings,
    backend: &'a mut B,
    input: CapturedInput,
    reset_pools: bool,
    frame: Option<SourceFrame>,
    last_published: &'a mut Option<PublishedSnapshot>,
}
impl CinematicSession {
    pub(crate) fn begin(
        exe: &[u8],
        assets: &NativeCinematicAssets,
        mut prepared: PreparedSceneState,
        pools: CanonicalPools<'_>,
        offsets: &RenderOffsets,
        settings: &ViewSettings,
        backend: &mut impl NativeBackend,
    ) -> Result<Self, String> {
        Self::begin_with_reset(exe, assets, prepared, pools, offsets, settings, backend, true)
    }
    ///441720 resets the canonical pools BEFORE44CC20. Starting the Prison
    ///clock after that newspaper must not perform a second source reset.
    pub(crate) fn begin_initialized(
        exe: &[u8], assets: &NativeCinematicAssets, prepared: PreparedSceneState,
        pools: CanonicalPools<'_>, offsets: &RenderOffsets, settings: &ViewSettings,
        backend: &mut impl NativeBackend,
    ) -> Result<Self, String> {
        Self::begin_with_reset(exe, assets, prepared, pools, offsets, settings, backend, false)
    }
    fn begin_with_reset(
        exe: &[u8], assets: &NativeCinematicAssets, mut prepared: PreparedSceneState,
        pools: CanonicalPools<'_>, offsets: &RenderOffsets, settings: &ViewSettings,
        backend: &mut impl NativeBackend, reset_pools: bool,
    ) -> Result<Self, String> {
        if prepared.post_load_rng != pools.combat.rng_state() {
            return Err("prepared cinematic post-map RNG was not committed to shared owner".into());
        }
        let kind = assets.cinematic;
        let mut last_published = None;
        let mut services = Services {
            exe,
            assets,
            state: &mut prepared.state,
            pools,
            offsets,
            settings,
            backend,
            input: CapturedInput {
                skip_requested: false,
            },
            reset_pools,
            frame: None,
            last_published: &mut last_published,
        };
        let playback = CinematicPlayback::begin(kind, &mut services)?;
        Ok(Self {
            scene: prepared.state,
            playback,
            last_published,
        })
    }
    pub(crate) fn advance(
        &mut self,
        exe: &[u8],
        assets: &NativeCinematicAssets,
        pools: CanonicalPools<'_>,
        offsets: &RenderOffsets,
        settings: &ViewSettings,
        input: CapturedInput,
        backend: &mut impl NativeBackend,
    ) -> Result<PlaybackStatus, String> {
        let mut services = Services {
            exe,
            assets,
            state: &mut self.scene,
            pools,
            offsets,
            settings,
            backend,
            input,
            reset_pools: false,
            frame: None,
            last_published: &mut self.last_published,
        };
        self.playback.advance(&mut services)
    }
    ///No mutable canonical owners, clock/age/RNG/audio or input operations.
    ///Backend views must already be recreated by the accepted restore transaction.
    pub(crate) fn republish(
        &self,
        exe: &[u8],
        assets: &NativeCinematicAssets,
        offsets: &RenderOffsets,
        settings: &ViewSettings,
        backend: &mut impl NativeBackend,
    ) -> Result<(), String> {
        let saved = self
            .last_published
            .as_ref()
            .ok_or("cinematic has no successful publication to restore")?;
        let (frame, pools) = prepare_publication(
            exe,
            assets,
            &saved.scene,
            saved.timeline_tick,
            saved.draw_frame,
            &saved.pools,
            offsets,
            settings,
        )?;
        backend.publish_frame(&frame, &pools)
    }
}
impl<B: NativeBackend> PlaybackServices for Services<'_, B> {
    fn prepare(&mut self, kind: Cinematic) -> Result<(), String> {
        if kind != self.assets.cinematic || kind != self.state.kind {
            return Err("cinematic session preparation mismatch".into());
        }
        let (effects, items) = cinematic_pool_draws::implemented_capabilities()?;
        cinematic_pools::preflight(&DrawCapabilities {
            effects: &effects,
            items: &items,
        })?;
        self.backend
            .preflight_scene(self.assets, self.state, self.offsets)?;
        //Source432680 clears canonical pools; do not create replacements.
        if self.reset_pools {
            self.pools.effects.reset(self.exe)?;
            self.pools.items.reset(&[]);
            self.pools.sounds.clear_pending();
        }
        self.backend.activate_scene(self.assets)?;
        if !self.backend.actors_disabled() {
            return Err("cinematic commit did not disable source actor models".into());
        }
        Ok(())
    }
    fn sample_camera(&mut self, kind: Cinematic, tick: usize) -> Result<(), String> {
        if kind != self.state.kind || kind != self.assets.cinematic {
            return Err("cinematic sample owner mismatch".into());
        }
        let camera = match kind {
            Cinematic::Island => self
                .assets
                .tracks
                .get("C9_01.CCT")
                .ok_or("C9 camera missing")?
                .camera(tick, 600)?,
            Cinematic::Prison => {
                crate::prison_timeline::frame(self.assets, tick, self.state.original_prison()?)?
                    .camera
            }
        };
        self.frame = Some(SourceFrame { tick, camera });
        Ok(())
    }
    fn timeline(&mut self, _: Cinematic, tick: usize) -> Result<(), String> {
        let frame = self.frame.as_mut().ok_or("timeline has no source sample")?;
        if frame.tick != tick {
            return Err("cinematic timeline/sample drift".into());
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
        if self
            .frame
            .as_ref()
            .is_none_or(|f| f.tick.checked_add(1) != Some(draw_frame))
        {
            return Err("cinematic increment boundary mismatch".into());
        }
        //GameAudioPlugin owns canonical queue delivery in PostUpdate.
        self.state.advance_world(self.backend.actors_disabled())
    }
    fn publish_scene(&mut self, draw_frame: usize) -> Result<(), String> {
        let sample = self
            .frame
            .as_ref()
            .ok_or("cinematic render sample missing")?;
        let (effects, items) = cinematic_pool_draws::implemented_capabilities()?;
        let snapshot = cinematic_pools::snapshot(
            self.pools.effects,
            self.pools.items,
            &DrawCapabilities {
                effects: &effects,
                items: &items,
            },
        )?;
        let (frame, pools) = prepare_publication(
            self.exe,
            self.assets,
            self.state,
            sample.tick,
            draw_frame,
            &snapshot,
            self.offsets,
            self.settings,
        )?;
        if frame.pose.offset != sample.camera.position
            || frame.pose.yaw != sample.camera.yaw
            || frame.pose.pitch != sample.camera.pitch
        {
            return Err("cinematic model/environment camera differs from timeline".into());
        }
        self.backend.publish_frame(&frame, &pools)?;
        *self.last_published = Some(PublishedSnapshot {
            timeline_tick: sample.tick,
            draw_frame,
            scene: self.state.clone(),
            pools: snapshot,
        });
        Ok(())
    }
    fn advance_effects(&mut self) -> Result<(), String> {
        self.pools.effects.advance(self.pools.combat)
    }
    fn advance_items(&mut self) -> Result<(), String> {
        let camera = self
            .frame
            .as_ref()
            .ok_or("cinematic item camera missing")?
            .camera;
        cinematic_pools::advance_items_only(
            self.exe,
            self.pools.items,
            self.pools.combat,
            camera.yaw,
        )
    }
    fn skip_requested(&mut self) -> Result<bool, String> {
        Ok(self.input.skip_requested)
    }
    fn finish(&mut self, kind: Cinematic, outcome: SceneOutcome) -> Result<(), String> {
        self.backend.request_finish(kind, outcome)
    }
}

fn prepare_publication(
    exe: &[u8],
    assets: &NativeCinematicAssets,
    state: &CinematicSceneState,
    timeline_tick: usize,
    draw_frame: usize,
    snapshot: &cinematic_pools::PoolSnapshot,
    offsets: &RenderOffsets,
    settings: &ViewSettings,
) -> Result<(PreparedCinematicFrame, PreparedPoolDraws), String> {
    if state.kind != assets.cinematic {
        return Err("restored scene/assets mismatch".into());
    }
    let settings = ViewSettings {
        output: settings.output,
        constants: settings.constants,
        center_shift: cinematic_viewport::horizontal_shift(state.shake.horizontal)?,
        fog: settings.fog,
        prior_shade: settings.prior_shade,
    };
    let objects = state.model_snapshot();
    let source = match state.kind {
        Cinematic::Island => CanonicalScene::Island(&objects),
        Cinematic::Prison => CanonicalScene::Prison(state.original_prison()?),
    };
    //4256E0 initializes frame sharedlight100 before sky/models/pools.
    let frame = cinematic_frame_assembler::prepare(
        exe,
        assets,
        timeline_tick,
        i32::try_from(draw_frame).map_err(|_| "cinematic draw frame overflow")?,
        source,
        100,
        &settings,
    )?;
    let camera = CameraSample {
        position: frame.pose.offset,
        yaw: frame.pose.yaw,
        pitch: frame.pose.pitch,
    };
    let projection = ProjectionPolicy {
        viewport: frame.environment.view,
        color_mode: ModelColorMode::StageZero,
        hardware_fog: frame.render_policy.hardware_fog,
        shade_start: frame.render_policy.shade.start,
        shade_shift: frame.render_policy.shade.shift as u8,
    };
    //439990 calls402330/4018E0: camera rotations only. Each model/effect
    //push/pop restores this parent;449870 tests it BEFORE item translation.
    let mut parent = SceneMatrix::identity();
    parent
        .rotate_x(exe, i32::from(camera.pitch))
        .map_err(str::to_owned)?;
    parent
        .rotate_y(exe, i32::from(camera.yaw))
        .map_err(str::to_owned)?;
    let pools = cinematic_pool_draws::prepare(
        exe,
        assets,
        camera,
        snapshot,
        offsets,
        &projection,
        parent,
        frame.models.light_after,
    )?;
    Ok((frame, pools))
}



impl CinematicSession{
 pub(crate) fn prepared_saved_publication(&self,exe:&[u8],assets:&NativeCinematicAssets,offsets:&RenderOffsets,settings:&ViewSettings)->Result<(PreparedCinematicFrame,PreparedPoolDraws),String>{let saved=self.last_published.as_ref().ok_or("saved cinematic has no successful publication")?;prepare_publication(exe,assets,&saved.scene,saved.timeline_tick,saved.draw_frame,&saved.pools,offsets,settings)}
}
