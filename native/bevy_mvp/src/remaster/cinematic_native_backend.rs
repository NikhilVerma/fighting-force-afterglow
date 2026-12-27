//!Concrete native graphics/audio owner for canonical cinematic_runtime.
//!No duplicate pools, source clock, manual audio flush, pump or fade callbacks.
use crate::{
    camera_heading::CameraPose,
    cinematic_assets::{Cinematic, NativeCinematicAssets},
    cinematic_environment::{
        self, EnvironmentFrame, PreparedCinematicEnvironment, TerrainVisibilityLease,
    },
    cinematic_frame_assembler::PreparedCinematicFrame,
    cinematic_pool_draws::{PoolDraw, PreparedPoolDraws, SourceSpriteDraw},
    cinematic_render_offsets::RenderOffsets,
    cinematic_runtime::NativeBackend,
    cinematic_scene_state::CinematicSceneState,
    cinematic_sprite_visual::{self, PreparedCinematicSprites, SpriteView},
    cinematic_view_isolation::{self, PreparedCinematicViewIsolation},
    cinematic_visual::{self, CinematicSourceModelDraw, PreparedCinematicModels},
    finale_flow::SceneOutcome,
    game::GamePhase,
    game_audio::{self, AudioPlaybackPolicy, GameAudio, PreparedAudioBank},
    source_camera_projection::SourcePerspectiveProjection,
};
use bevy::{camera::visibility::RenderLayers, diagnostic::FrameCount, prelude::*};
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository,
    pc_level_data,
    pc_screen_clip::{self, ClipViewport},
};
///Live projection identity only. Existing ending wire enums remain unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NativeSceneId {
    Ending(Cinematic),
    Campaign(crate::campaign_scene_assets::CampaignScene),
}
impl NativeSceneId {
    pub(crate) fn source_index(self) -> Result<i32, String> {
        match self {
            Self::Ending(kind) => Ok(kind.index()),
            Self::Campaign(crate::campaign_scene_assets::CampaignScene::Introduction) => {
                Ok(crate::intro_c1_descriptor::SOURCE_STAGE_INDEX)
            }
            Self::Campaign(crate::campaign_scene_assets::CampaignScene::Transition(kind)) => {
                let mut matches = crate::interstage_descriptors::INTERSTAGE
                    .iter()
                    .filter(|d| d.scene == kind);
                let descriptor = matches
                    .next()
                    .ok_or("campaign backend scene descriptor missing")?;
                if matches.next().is_some() {
                    return Err("campaign backend scene descriptor duplicated".into());
                }
                Ok(i32::from(descriptor.stage_index))
            }
        }
    }
    pub(crate) fn phase(self) -> GamePhase {
        match self {
            Self::Ending(_) => GamePhase::Cleared,
            Self::Campaign(_) => GamePhase::Cinematic,
        }
    }
}
fn native_phase(world: &World, kind: NativeSceneId) -> Result<(), String> {
    if world
        .get_resource::<State<GamePhase>>()
        .is_none_or(|s| *s.get() != kind.phase())
    {
        return Err("native scene does not own its canonical phase".into());
    }
    if !world.contains_resource::<FrameCount>() {
        return Err("native cinematic requires real engine FrameCount".into());
    }
    Ok(())
}
pub(crate) struct PreparedNativeBackend {
    kind: NativeSceneId,
    models: PreparedCinematicModels,
    environment: PreparedCinematicEnvironment,
    sprites: Option<PreparedCinematicSprites>,
    audio: PreparedAudioBank,
    initial: EnvironmentFrame,
    pose: CameraPose,
    projection: SourcePerspectiveProjection,
    layers: RenderLayers,
    screen_factors: [f64; 2],
    clip_scale: f32,
    target: bevy::camera::RenderTarget,
    viewport: Option<bevy::camera::Viewport>,
    order: isize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FinishRequest {
    pub kind: NativeSceneId,
    pub outcome: SceneOutcome,
    pub requested_frame: u32,
}
#[derive(Resource, Default)]
pub(crate) struct NativeViewState {
    pub camera: Option<Entity>,
    pub kind: Option<NativeSceneId>,
    pub finish: Option<FinishRequest>,
    models: bool,
    environment: bool,
    sprites: bool,
    isolation: bool,
    terrain_lease: Option<TerrainVisibilityLease>,
    screen_factors: [f64; 2],
    clip_scale: f32,
}
///Final read-only release admission for the SAME uninterrupted exclusive World.
///The campaign-only projection token may additionally cross its accepted ordinary
///stage publication: cinematic allocations and borrowed FollowCamera/HUD owners
///are retained; replaced old sky entities are skipped by full Entity generation.
///It carries no audio token and cannot restore a newspaper terrain borrow.
pub(crate) struct AdmittedNativeRelease {
    audio: Option<crate::game_audio::AdmittedAudioBank>,
    world: bevy::ecs::world::WorldId,
}
impl AdmittedNativeRelease {
    pub(crate) fn publish(self, world: &mut World, view: &mut NativeViewState) {
        debug_assert_eq!(self.world, world.id());
        crate::newspaper_presentation::publish_release(world);
        if let Some(lease) = view.terrain_lease.take() {
            lease.publish_restore(world);
        }
        cinematic_view_isolation::publish_release(world);
        view.isolation = false;
        cinematic_sprite_visual::publish_release(world);
        view.sprites = false;
        crate::cinematic_actor_visual::publish_release(world);
        cinematic_visual::publish_release(world);
        view.models = false;
        cinematic_environment::release(world);
        view.environment = false;
        if let Some(camera) = view.camera.take() {
            if let Ok(e) = world.get_entity_mut(camera) {
                e.despawn();
            }
        }
        if let Some(audio) = self.audio {
            audio.publish(world);
        }
        view.kind = None;
        view.finish = None;
    }
}
pub(crate) struct BevyBackend<'a> {
    pub world: &'a mut World,
    pub view: &'a mut NativeViewState,
    pub prepared: Option<PreparedNativeBackend>,
}
fn cleared(world: &World) -> Result<(), String> {
    if world
        .get_resource::<State<GamePhase>>()
        .is_none_or(|s| *s.get() != GamePhase::Cleared)
    {
        return Err("native cinematic requires canonical Cleared phase".into());
    }
    if !world.contains_resource::<FrameCount>() {
        return Err("native cinematic requires real engine FrameCount".into());
    }
    Ok(())
}
fn double(exe: &[u8], va: u32) -> Result<f64, String> {
    let a = pc_level_data::pe_offset(exe, va)?;
    let v = f64::from_le_bytes(
        exe.get(a..a + 8)
            .ok_or("short source viewport factor")?
            .try_into()
            .unwrap(),
    );
    if !v.is_finite() || v <= 0. {
        return Err("invalid source screen factor".into());
    }
    Ok(v)
}
fn sprite_view(frame: &EnvironmentFrame, factors: [f64; 2], clip_scale: f32) -> SpriteView {
    let [w, h] = frame.view.bounds;
    SpriteView {
        source_size: [w, h],
        screen_scale: [
            (f64::from(w) * factors[0]) as f32,
            (f64::from(h) * factors[1]) as f32,
        ],
        clip: ClipViewport {
            right: w - 1.,
            bottom: h - 1.,
            depth_scale: clip_scale,
        },
    }
}
impl PreparedNativeBackend {
    ///CPU plans only. Outgoing cameras/HUD/audio and canonical pools untouched.
    pub(crate) fn prepare(
        world: &World,
        repo: &AssetRepository,
        exe: &[u8],
        assets: &NativeCinematicAssets,
        initial: &PreparedCinematicFrame,
        private_layers: RenderLayers,
        audio_policy: AudioPlaybackPolicy,
    ) -> Result<Self, String> {
        cleared(world)?;
        Self::prepare_content(
            world,
            repo,
            exe,
            assets,
            initial,
            private_layers,
            audio_policy,
        )
    }
    ///Accepted restore preflight may run while current gameplay/title is live.
    ///Only the EXPLICIT target phase is accepted here; activation/publication
    ///still require actual canonicalCleared after the root commit boundary.
    pub(crate) fn prepare_for_restore(
        world: &World,
        repo: &AssetRepository,
        exe: &[u8],
        assets: &NativeCinematicAssets,
        initial: &PreparedCinematicFrame,
        private_layers: RenderLayers,
        audio_policy: AudioPlaybackPolicy,
        target_phase: GamePhase,
    ) -> Result<Self, String> {
        if target_phase != GamePhase::Cleared {
            return Err("saved cinematic target must be Cleared".into());
        }
        if !world.contains_resource::<FrameCount>() {
            return Err("native cinematic requires real engine FrameCount".into());
        }
        Self::prepare_content(
            world,
            repo,
            exe,
            assets,
            initial,
            private_layers,
            audio_policy,
        )
    }
    fn prepare_content(
        world: &World,
        repo: &AssetRepository,
        exe: &[u8],
        assets: &NativeCinematicAssets,
        initial: &PreparedCinematicFrame,
        private_layers: RenderLayers,
        audio_policy: AudioPlaybackPolicy,
    ) -> Result<Self, String> {
        Self::prepare_resources(
            world,
            repo,
            exe,
            NativeSceneId::Ending(assets.cinematic),
            crate::cinematic_render_resources::SceneRenderResources::from_ending(assets),
            if assets.cinematic == Cinematic::Island {
                Some("STAGEC9.WAD")
            } else {
                None
            },
            initial,
            private_layers,
            audio_policy,
        )
    }
    ///Explicit accepted-entry/restore target; fresh C1 is NOT a stage clear.
    ///Current phase may still be Title/Cleared while preparing. Activation must
    ///observe the actual Cinematic state after root's accepted phase commit.
    pub(crate) fn prepare_campaign_for_entry(
        world: &World,
        repo: &AssetRepository,
        exe: &[u8],
        assets: &crate::campaign_scene_assets::CampaignSceneResources,
        initial: &PreparedCinematicFrame,
        private_layers: RenderLayers,
        audio_policy: AudioPlaybackPolicy,
        target_phase: GamePhase,
    ) -> Result<Self, String> {
        if target_phase != GamePhase::Cinematic {
            return Err("campaign scene target phase must be Cinematic".into());
        }
        if !world.contains_resource::<FrameCount>() {
            return Err("native cinematic requires real engine FrameCount".into());
        }
        let kind = NativeSceneId::Campaign(assets.scene);
        if assets.source_stage_index != kind.source_index()? {
            return Err("campaign scene/resources identity mismatch".into());
        }
        if !assets.resources.group_bases.contains_key(&0) {
            return Err("campaign scene lacks actual source FXSPRITE group0".into());
        }
        let archive = match assets.scene {
            crate::campaign_scene_assets::CampaignScene::Introduction => {
                crate::intro_c1_descriptor::STAGE_ARCHIVE
            }
            crate::campaign_scene_assets::CampaignScene::Transition(scene) => {
                crate::interstage_descriptors::INTERSTAGE
                    .iter()
                    .find(|d| d.scene == scene)
                    .ok_or("campaign sprite archive descriptor missing")?
                    .stage_archive
            }
        };
        Self::prepare_resources(
            world,
            repo,
            exe,
            kind,
            crate::cinematic_render_resources::SceneRenderResources::from_campaign(assets),
            Some(archive),
            initial,
            private_layers,
            audio_policy,
        )
    }
    fn prepare_resources(
        world: &World,
        repo: &AssetRepository,
        exe: &[u8],
        kind: NativeSceneId,
        resources: crate::cinematic_render_resources::SceneRenderResources<'_>,
        sprite_archive: Option<&str>,
        initial: &PreparedCinematicFrame,
        private_layers: RenderLayers,
        audio_policy: AudioPlaybackPolicy,
    ) -> Result<Self, String> {
        if i32::from(resources.validate_identity()?) != kind.source_index()? {
            return Err("native scene borrowed resources have wrong identity".into());
        }
        game_audio::preflight_native_audio(world, audio_policy)?;
        if !initial.environment.shade_start.is_finite()
            || initial.render_policy.hardware_fog
                != initial.environment.hardware_fog_color.is_some()
        {
            return Err("invalid initial cinematic render/shading policy".into());
        }
        let e = initial.environment.pose;
        let p = initial.pose;
        if e.offset != p.offset || e.yaw != p.yaw || e.pitch != p.pitch {
            return Err("initial scene/environment camera snapshots disagree".into());
        }
        if private_layers.iter().next().is_none()
            || private_layers.intersects(&RenderLayers::default())
        {
            return Err("cinematic needs nondefault caller-owned private layers".into());
        }
        if sprite_archive.is_some()&&!world.contains_resource::<crate::impact_visual::encoded_billboards::EncodedBillboardSupport>(){return Err("scene sprites require installed encoded compositor".into())}
        if !cinematic_view_isolation::active(world)
            && world.iter_entities().any(|e| {
                (e.contains::<Mesh3d>() || e.contains::<Mesh2d>())
                    && e.get::<RenderLayers>()
                        .cloned()
                        .unwrap_or_default()
                        .intersects(&private_layers)
            })
        {
            return Err("private cinematic namespace has foreign geometry".into());
        }
        let follow = world
            .iter_entities()
            .filter(|e| e.contains::<crate::presentation::FollowCamera>())
            .map(|e| e.id())
            .collect::<Vec<_>>();
        let [follow] = follow.as_slice() else {
            return Err("native cinematic needs one actual gameplay output camera".into());
        };
        let output = world
            .get::<Camera>(*follow)
            .ok_or("gameplay output camera marker missing Camera")?;
        let target = world
            .get::<bevy::camera::RenderTarget>(*follow)
            .cloned()
            .unwrap_or_default();
        let viewport = output.viewport.clone();
        let order = output.order;
        let models = PreparedCinematicModels::prepare_resources(resources)?;
        let environment = PreparedCinematicEnvironment::prepare_resources(world, resources, exe)?;
        let sprites = sprite_archive
            .map(|archive| PreparedCinematicSprites::prepare(repo, archive))
            .transpose()?;
        let incoming = GameAudio::from_scene_index(
            repo,
            exe,
            kind.source_index()?,
            audio_policy.enabled,
            audio_policy.silent_probe,
        )?;
        let audio = PreparedAudioBank::prepare(world, incoming, audio_policy)?;
        let projection = SourcePerspectiveProjection::from_view(initial.environment.view)?;
        let screen_factors = [double(exe, 0x45e8b8)?, double(exe, 0x45e8c0)?];
        let clip_scale = pc_screen_clip::source_clip_depth_scale(exe)?;
        Ok(Self {
            kind,
            models,
            environment,
            sprites,
            audio,
            initial: initial.environment,
            pose: initial.pose,
            projection,
            layers: private_layers,
            screen_factors,
            clip_scale,
            target,
            viewport,
            order,
        })
    }
}
impl NativeViewState {
    pub(crate) fn sky_camera(&self, world: &World) -> Result<Entity, String> {
        if !self.environment {
            return Err("cinematic environment not installed".into());
        }
        cinematic_environment::background_camera(world)
    }
    ///447A10 terrain must be covered BEFORE NEWSPAPR. Its main-camera meshes
    ///would otherwise draw after the separate black backdrop camera.
    pub(crate) fn enter_newspaper(&mut self, world: &mut World) -> Result<(), String> {
        if self.kind != Some(NativeSceneId::Ending(Cinematic::Prison))
            || self.terrain_lease.is_some()
        {
            return Err("newspaper terrain lease requires active Prison view once".into());
        }
        self.terrain_lease = Some(cinematic_environment::hide_terrain(world)?);
        Ok(())
    }
    pub(crate) fn leave_newspaper(&mut self, world: &mut World) -> Result<(), String> {
        if let Some(lease) = self.terrain_lease.as_ref() {
            lease.validate_restore(world)?;
        }
        //Actual newspaper owns a separate black camera and borrows model
        //camera fields; release it only after terrain restoration preflight.
        crate::newspaper_presentation::release(world)?;
        if let Some(lease) = self.terrain_lease.take() {
            lease.restore(world)?;
        }
        Ok(())
    }
    ///Normal completion only: retain the final published scene for a later
    ///engine presentation frame. Call explicitly; request_finish never tears down.
    pub(crate) fn release_after_presentation(
        &mut self,
        world: &mut World,
    ) -> Result<SceneOutcome, String> {
        let finish = self.finish.ok_or("cinematic finish not requested")?;
        let now = world
            .get_resource::<FrameCount>()
            .ok_or("engine FrameCount absent")?
            .0;
        let elapsed = now.wrapping_sub(finish.requested_frame);
        if elapsed == 0 || elapsed >= 0x80000000 {
            return Err(
                "cinematic final frame has not reached a later presentation boundary".into(),
            );
        }
        self.release_for_transition(world)?;
        Ok(finish.outcome)
    }
    ///Explicit accepted menu/restore/abort boundary. Root owns canonical state
    ///rollback; this releases only graphics/display/audio projections.
    pub(crate) fn admit_release(&self, world: &World) -> Result<AdmittedNativeRelease, String> {
        self.admit_release_mode(world, true)
    }
    ///Checkpoint composition: incoming admitted audio owns the ONE complete
    ///bank handoff. This token releases graphics/borrowed fields only.
    pub(crate) fn admit_projection_release(
        &self,
        world: &World,
    ) -> Result<AdmittedNativeRelease, String> {
        self.admit_release_mode(world, false)
    }
    ///Ordinary stage entry replaces only ordinary projections. Retain this
    ///generation until its matching Published receipt; no audio handoff is held.
    pub(crate) fn admit_campaign_handoff(&self, world: &World) -> Result<AdmittedNativeRelease, String> {
        if !matches!(self.kind, Some(NativeSceneId::Campaign(_))) || self.terrain_lease.is_some() {
            return Err("campaign handoff requires a campaign view without newspaper terrain".into());
        }
        self.admit_projection_release(world)
    }
    fn admit_release_mode(
        &self,
        world: &World,
        replace_audio: bool,
    ) -> Result<AdmittedNativeRelease, String> {
        if self.models != cinematic_visual::installed(world)
            || self.environment != cinematic_environment::installed(world)
            || self.sprites != cinematic_sprite_visual::installed(world)
            || self.isolation != cinematic_view_isolation::active(world)
        {
            return Err("cinematic view flags differ from actual projection owners".into());
        }
        if self
            .camera
            .is_some_and(|e| world.get::<Camera>(e).is_none())
        {
            return Err("cinematic owned camera missing before release".into());
        }
        if let Some(lease) = &self.terrain_lease {
            lease.validate_restore(world)?;
        }
        crate::newspaper_presentation::validate_release(world)?;
        cinematic_view_isolation::validate_release(world)?;
        cinematic_sprite_visual::validate_release(world)?;
        crate::cinematic_actor_visual::validate_release(world)?;
        cinematic_visual::validate_release(world)?;
        cinematic_environment::validate_release(world)?;
        let active = self.camera.is_some()
            || self.models
            || self.environment
            || self.sprites
            || self.isolation;
        let audio = if active && replace_audio {
            let policy = world
                .get_resource::<GameAudio>()
                .ok_or("active cinematic audio bank owner missing")?
                .playback_policy();
            Some(
                PreparedAudioBank::prepare(world, GameAudio::empty(policy.enabled), policy)?
                    .admit(world)?,
            )
        } else {
            None
        };
        Ok(AdmittedNativeRelease {
            audio,
            world: world.id(),
        })
    }
    pub(crate) fn release_for_transition(&mut self, world: &mut World) -> Result<(), String> {
        self.admit_release(world)?.publish(world, self);
        Ok(())
    }
    ///Entry failure occurred before incoming audio commit. Existing gameplay
    ///audio is deliberately retained; canonical pools are root's rollback job.
    fn rollback_graphics(&mut self, world: &mut World) -> Result<(), String> {
        if self.isolation {
            cinematic_view_isolation::release(world)?;
            self.isolation = false;
        }
        if self.sprites {
            cinematic_sprite_visual::release(world)?;
            self.sprites = false;
        }
        if self.models {
            crate::cinematic_actor_visual::validate_release(world)?;
            crate::cinematic_actor_visual::publish_release(world);
            cinematic_visual::release(world)?;
            self.models = false;
        }
        if self.environment {
            cinematic_environment::release(world);
            self.environment = false;
        }
        if let Some(camera) = self.camera.take() {
            if let Ok(e) = world.get_entity_mut(camera) {
                e.despawn();
            }
        }
        self.kind = None;
        self.finish = None;
        Ok(())
    }
}
impl BevyBackend<'_> {
    pub(crate) fn preflight_campaign(
        &mut self,
        assets: &crate::campaign_scene_assets::CampaignSceneResources,
        offsets: &RenderOffsets,
    ) -> Result<(), String> {
        let kind = NativeSceneId::Campaign(assets.scene);
        if assets.source_stage_index != kind.source_index()? {
            return Err("campaign scene/resources identity mismatch".into());
        }
        self.preflight_native_scene(kind, &assets.resources.models, offsets)
    }
    pub(crate) fn preflight_native_scene(
        &mut self,
        kind: NativeSceneId,
        models: &fighting_force_pc_core::pc_stage_scene_resources::SceneModelCatalog,
        offsets: &RenderOffsets,
    ) -> Result<(), String> {
        native_phase(self.world, kind)?;
        if self.view.terrain_lease.is_some() {
            return Err("leave newspaper terrain lease before scene timeline".into());
        }
        if let Some(prepared) = &self.prepared {
            if prepared.kind != kind {
                return Err("prepared graphics belong to another cinematic".into());
            }
        } else if self.view.kind != Some(kind) || !self.view.isolation {
            return Err("backend has neither prepared nor matching live view".into());
        }
        if self.view.camera.is_none()
            && (cinematic_visual::installed(self.world)
                || cinematic_environment::installed(self.world)
                || cinematic_sprite_visual::installed(self.world)
                || cinematic_view_isolation::active(self.world))
        {
            return Err(
                "orphan or previous cinematic projections must be released before canonical reset"
                    .into(),
            );
        }
        for (id, _) in models.iter() {
            offsets.get(id)?;
        }
        Ok(())
    }
    pub(crate) fn activate_native_scene(&mut self, kind: NativeSceneId) -> Result<(), String> {
        self.activate_native_scene_with_actors(kind, None)
    }
    pub(crate) fn activate_native_scene_with_actors(
        &mut self,
        kind: NativeSceneId,
        actors: Option<crate::cinematic_actor_visual::PreparedCinematicActors>,
    ) -> Result<(), String> {
        native_phase(self.world, kind)?;
        if let Some(plan) = &actors {
            plan.preflight_install(self.world)?;
        }

        if self.view.kind == Some(kind) && self.view.isolation && self.prepared.is_none() {
            if self.view.terrain_lease.is_some() {
                return Err("Prison clocks cannot start during newspaper".into());
            }
            return Ok(());
        }
        if self.view.camera.is_some()
            || cinematic_visual::installed(self.world)
            || cinematic_environment::installed(self.world)
            || cinematic_sprite_visual::installed(self.world)
            || cinematic_view_isolation::active(self.world)
        {
            return Err("release previous cinematic projection owners before activation".into());
        }
        let plan = self
            .prepared
            .take()
            .ok_or("prepared native graphics missing")?;
        if plan.kind != kind {
            return Err("activation kind differs from prepared graphics".into());
        }
        let camera = self
            .world
            .spawn((
                Camera3d::default(),
                Camera {
                    is_active: false,
                    viewport: plan.viewport.clone(),
                    order: plan.order,
                    ..default()
                },
                plan.target.clone(),
                Projection::custom(plan.projection),
                crate::presentation::source_camera_pose(plan.pose),
                plan.layers.clone(),
                Msaa::Off,
                bevy::core_pipeline::tonemapping::Tonemapping::None,
                bevy::core_pipeline::tonemapping::DebandDither::Disabled,
            ))
            .id();
        self.view.camera = Some(camera);
        let result: Result<(), String> = (|| {
            let isolation =
                PreparedCinematicViewIsolation::prepare(self.world, camera, plan.layers)?;
            plan.models.install(self.world)?;
            self.view.models = true;
            plan.environment.apply(self.world, camera, plan.initial)?;
            self.view.environment = true;
            if let Some(sprites) = plan.sprites {
                sprites.apply(
                    self.world,
                    camera,
                    &[],
                    &sprite_view(&plan.initial, plan.screen_factors, plan.clip_scale),
                )?;
                self.view.sprites = true;
            }
            if let Some(actors) = actors {
                actors.install(self.world)?;
            }
            isolation.apply(self.world)?;
            self.view.isolation = true;
            //Final fallible bank step; its availability preflight runs before
            //any audio mutation. No fallible operation follows successful apply.
            plan.audio.apply(self.world)?;
            self.view.kind = Some(plan.kind);
            self.view.screen_factors = plan.screen_factors;
            self.view.clip_scale = plan.clip_scale;
            Ok(())
        })();
        if let Err(error) = result {
            if let Err(cleanup) = self.view.rollback_graphics(self.world) {
                return Err(format!(
                    "native activation failed:{error}; graphics rollback failed:{cleanup}; root must retain/recover ownership"
                ));
            }
            return Err(format!(
                "native activation rolled back:{error}; root must restore canonical transition snapshot"
            ));
        }
        Ok(())
    }
    pub(crate) fn actors_disabled_for_scene(&self) -> bool {
        self.view.isolation
            && self
                .view
                .camera
                .is_some_and(|e| self.world.get::<Camera>(e).is_some_and(|c| c.is_active))
            && cinematic_view_isolation::active(self.world)
            && self
                .world
                .get_resource::<State<GamePhase>>()
                .is_some_and(|p| self.view.kind.is_some_and(|kind| *p.get() == kind.phase()))
            && self
                .world
                .iter_entities()
                .filter(|e| {
                    e.contains::<crate::presentation::FollowCamera>()
                        || e.contains::<crate::sky_visual::ScreenSpaceSkyCamera>()
                })
                .all(|e| e.get::<Camera>().is_some_and(|c| !c.is_active))
    }
    pub(crate) fn publish_native_frame(
        &mut self,
        frame: &PreparedCinematicFrame,
        pools: &PreparedPoolDraws,
    ) -> Result<(), String> {
        self.publish_native_frame_with_models(frame, pools, &[])
    }
    pub(crate) fn publish_native_frame_with_models(
        &mut self,
        frame: &PreparedCinematicFrame,
        pools: &PreparedPoolDraws,
        extra: &[&crate::cinematic_frame_composition::ResolvedModel],
    ) -> Result<(), String> {
        native_phase(
            self.world,
            self.view.kind.ok_or("native scene identity absent")?,
        )?;
        if self.view.terrain_lease.is_some() {
            return Err(
                "ordinary scene publication is forbidden during newspaper terrain lease".into(),
            );
        }
        let camera = self.view.camera.ok_or("native cinematic camera absent")?;
        if !self.view.isolation
            || !cinematic_visual::installed(self.world)
            || !cinematic_environment::installed(self.world)
        {
            return Err("native cinematic graphics ownership lost".into());
        }
        let projection = SourcePerspectiveProjection::from_view(frame.environment.view)?;
        let fog = frame.environment.hardware_fog_color;
        if frame.render_policy.hardware_fog != fog.is_some() {
            return Err("source fog policy/color mismatch".into());
        }
        let mesh_rows = frame
            .models
            .draws
            .iter()
            .chain(pools.draws.iter().filter_map(|d| {
                if let PoolDraw::Mesh { draw, .. } = d {
                    Some(draw)
                } else {
                    None
                }
            }))
            .chain(extra.iter().copied())
            .collect::<Vec<_>>();
        for m in &mesh_rows {
            cinematic_visual::preflight_source_model(
                self.world,
                camera,
                m.model,
                m.vertex_colors.len(),
            )?;
            if m.vertex_specular.len() != m.vertex_colors.len() {
                return Err("source specular stream length mismatch".into());
            }
        }
        let mut sprite_rows = pools
            .draws
            .iter()
            .enumerate()
            .filter_map(|(i, d)| {
                if let PoolDraw::Sprite(s) = d {
                    Some((i, s))
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        if !sprite_rows.is_empty() && !self.view.sprites {
            return Err("sprite callback supplied without prepared source sprite owner".into());
        }
        //Sprite-only projection of424AA0's hardware alpha list: descendingZ,
        //newer first on ties. NOT the mixed mesh/sprite source raster queue;
        //post-mesh compositor limitation remains explicit in its Publication.
        for (_, sprite) in &sprite_rows {
            if !crate::cinematic_callback_closure::sprite_supported(sprite.model)? {
                return Err("unsupported source sprite queue family in cinematic backend".into());
            }
        }
        sprite_rows.sort_by(|(ia, a), (ib, b)| b.point.depth.cmp(&a.point.depth).then(ib.cmp(ia)));
        let sprites = sprite_rows
            .into_iter()
            .map(|(_, s)| SourceSpriteDraw {
                slot: s.slot,
                model: s.model,
                point: s.point,
                style: s.style,
            })
            .collect::<Vec<_>>();
        if self.view.sprites {
            cinematic_sprite_visual::preflight_hardware_alpha_queue(
                self.world,
                &sprites,
                &sprite_view(
                    &frame.environment,
                    self.view.screen_factors,
                    self.view.clip_scale,
                ),
            )?;
        }
        let draws = mesh_rows
            .iter()
            .map(|m| CinematicSourceModelDraw {
                model: m.model,
                world_matrix: m.world_matrix,
                vertex_colors: &m.vertex_colors,
                source_depth_bias: m.source_depth_bias,
            })
            .collect::<Vec<_>>();
        let spec = mesh_rows
            .iter()
            .map(|m| Some(m.vertex_specular.as_slice()))
            .collect::<Vec<_>>();
        //Each shared publisher preflights its own complete input. A later owner
        //failure can leave a partial frame; report it, never acknowledge it.
        cinematic_environment::publish(self.world, frame.environment)?;
        self.world
            .entity_mut(camera)
            .insert(Projection::custom(projection));
        cinematic_visual::publish_source_fog(self.world, camera, frame.pose, &draws, &spec, fog)?;
        if self.view.sprites {
            cinematic_sprite_visual::publish(
                self.world,
                &sprites,
                &sprite_view(
                    &frame.environment,
                    self.view.screen_factors,
                    self.view.clip_scale,
                ),
            )?;
        }
        Ok(())
    }
    pub(crate) fn request_native_finish(
        &mut self,
        kind: NativeSceneId,
        outcome: SceneOutcome,
    ) -> Result<(), String> {
        if self.view.kind != Some(kind) || !self.view.isolation {
            return Err("finish requested for unowned cinematic".into());
        }
        if let Some(old) = self.view.finish {
            if old.kind == kind && old.outcome == outcome {
                return Ok(());
            }
            return Err("conflicting cinematic finish request".into());
        }
        let frame = self
            .world
            .get_resource::<FrameCount>()
            .ok_or("engine FrameCount absent")?
            .0;
        self.view.finish = Some(FinishRequest {
            kind,
            outcome,
            requested_frame: frame,
        });
        Ok(())
    }
}

impl NativeBackend for BevyBackend<'_> {
    fn preflight_scene(
        &mut self,
        assets: &NativeCinematicAssets,
        state: &CinematicSceneState,
        offsets: &RenderOffsets,
    ) -> Result<(), String> {
        if assets.cinematic != state.kind {
            return Err("backend scene/assets disagree".into());
        }
        self.preflight_native_scene(
            NativeSceneId::Ending(assets.cinematic),
            &assets.models,
            offsets,
        )
    }
    fn activate_scene(&mut self, assets: &NativeCinematicAssets) -> Result<(), String> {
        self.activate_native_scene(NativeSceneId::Ending(assets.cinematic))
    }
    fn actors_disabled(&self) -> bool {
        self.actors_disabled_for_scene()
    }
    fn publish_frame(
        &mut self,
        frame: &PreparedCinematicFrame,
        pools: &PreparedPoolDraws,
    ) -> Result<(), String> {
        self.publish_native_frame(frame, pools)
    }
    fn request_finish(&mut self, kind: Cinematic, outcome: SceneOutcome) -> Result<(), String> {
        self.request_native_finish(NativeSceneId::Ending(kind), outcome)
    }
}



#[path = "cinematic_transfer_assets.rs"]
pub(crate) mod transfer_assets;
#[path = "cinematic_transfer_bundle.rs"]
mod transfer_bundle;
#[path = "cinematic_transfer_entities.rs"]
mod transfer_entities;
pub(crate) use transfer_bundle::{AdmittedNativeProjection, CachedNativeProjection};


