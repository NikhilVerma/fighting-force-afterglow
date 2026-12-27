//!Child of finale_host: semantic accepted restore, no input/timeline replay.
use super::*;
use crate::{
    cinematic_session_snapshot::SessionSnapshot,
    content_receipts::{ContentReceipts, SavedSource},
    enemy_combat::CombatSaveState,
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectionCoefficients {near:f32,depth_scale:f32,reciprocal_scale:f32,width_factor:f64,height_factor:f64,focal_scale:f32}
impl ProjectionCoefficients {
    fn of(constants:&ProjectionConstants)->Self {
        let ProjectionConstants{near,depth_scale,reciprocal_scale,width_factor,height_factor,focal_scale}=constants;
        Self{near:*near,depth_scale:*depth_scale,reciprocal_scale:*reciprocal_scale,width_factor:*width_factor,height_factor:*height_factor,focal_scale:*focal_scale}
    }
    fn source(&self)->ProjectionConstants{ProjectionConstants{near:self.near,depth_scale:self.depth_scale,reciprocal_scale:self.reciprocal_scale,width_factor:self.width_factor,height_factor:self.height_factor,focal_scale:self.focal_scale}}
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct View {
    size: [i32; 2],
    constants:ProjectionCoefficients,
    center_shift:f32,
    fog: bool,
    capability: bool,
    shade: f32,
    shift: u32,
}
impl View {
    fn of(s: &ViewSettings) -> Result<Self, String> {
        let ViewSettings{output,constants,center_shift,fog,prior_shade}=s;
        let OutputSize{width,height}=output;
        let crate::cinematic_render_policy::Inputs{enabled:_,capability:_}=fog;
        let crate::cinematic_render_policy::Shade{start:_,shift:_}=prior_shade;
        if !prior_shade.start.is_finite() {
            return Err("invalid saved finale shade".into());
        }
        let saved=Self {
            size: [*width,*height],constants:ProjectionCoefficients::of(constants),center_shift:*center_shift,
            fog:fog.enabled,capability:fog.capability,shade:prior_shade.start,shift:prior_shade.shift,
        };
        saved.source()?;Ok(saved)
    }
    fn source(&self) -> Result<ViewSettings, String> {
        let s = ViewSettings {
            output: OutputSize {
                width: self.size[0],
                height: self.size[1],
            },
            constants: self.constants.source(),
            center_shift: self.center_shift,
            fog: crate::cinematic_render_policy::Inputs {
                enabled: self.fog,
                capability: self.capability,
            },
            prior_shade: crate::cinematic_render_policy::Shade {
                start: self.shade,
                shift: self.shift,
            },
        };
        crate::cinematic_viewport::view(
            s.output,
            s.constants,
            fighting_force_pc_core::pc_scene_matrix::SceneMatrix::identity().0,
            65535.,
            100,
            self.center_shift,
        )?;
        if !self.shade.is_finite() {
            return Err("invalid saved finale shade".into());
        }
        Ok(s)
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "service", rename_all = "snake_case", deny_unknown_fields)]
enum SavedService {
    Scene {
        session: SessionSnapshot,
    },
    Paper {
        scene: SessionSnapshot,
        progress: newspaper::Snapshot,
        post_load_rng:u32,
    },
    Scores {
        started: bool,
        completion_ready: bool,
    },
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Snapshot {
    version: u32,
    flow: crate::finale_flow::FlowSnapshot,
    service: SavedService,
    view: View,
    heading: i16,
    last_held: u32,
    exe_digest: [u8; 32],
    offsets_digest: [u8; 32],
    sources: Vec<SavedSource>,
}
fn offset_digest(offsets: &RenderOffsets) -> [u8; 32] {
    let mut hash = blake3::Hasher::new();
    for value in offsets.snapshot() {
        hash.update(&value.to_le_bytes());
    }
    *hash.finalize().as_bytes()
}
pub(crate) fn checkpointable(world: &World) -> bool {
    world.get_resource::<FinaleHost>().is_some_and(|h| {
        h.error.is_none()
            && matches!(
                h.service.as_ref(),
                Some(Service::Scene(_) | Service::Paper(_) | Service::Scores { .. })
            )
    })
}
pub(crate) fn capture_checkpoint(world: &World) -> Result<Option<Snapshot>, String> {
    let Some(host) = world.get_resource::<FinaleHost>() else {
        return Ok(None);
    };
    let FinaleHost{flow,service,exe,repo:source_configuration,receipts,settings,heading,last_held,error}=host;
    //The runtime source configuration is deliberately not a saved path. Actual
    //consumed immutable bytes are represented by receipts plus executable digest.
    let _source_configuration=source_configuration;
    if error.is_some() {
        return Err("failed/partial finale cannot become a restorable checkpoint".into());
    }
    let items = world.resource::<WorldItems>();
    let effects = world.resource::<WorldEffects>();
    let combat = world.resource::<CombatDirector>();
    let service = match service.as_ref() {
        Some(Service::Scene(scene)) => {
            let Scene{assets,session,view:projection_lease,advanced_frame:engine_frame_lease}=scene;
            //Engine frame values reanchor on restore; source outcome/clock do not.
            let _engine_frame_lease=engine_frame_lease;
            let outcome=match session.playback.status(){crate::cinematic_playback_order::PlaybackStatus::Running=>None,crate::cinematic_playback_order::PlaybackStatus::Finished(outcome)=>Some(outcome),crate::cinematic_playback_order::PlaybackStatus::Failed=>return Err("failed scene clock cannot be saved".into())};
            if assets.cinematic!=session.scene.kind||projection_lease.kind!=Some(crate::cinematic_native_backend::NativeSceneId::Ending(assets.cinematic))||projection_lease.finish.map(|f|(f.kind,f.outcome))!=outcome.map(|outcome|(crate::cinematic_native_backend::NativeSceneId::Ending(assets.cinematic),outcome)){return Err("scene projection finish/source clock ownership differs".into());}
            if session.last_published.is_none() {
                return Err("first ending frame has not been published yet".into());
            }
            SavedService::Scene {
                session: SessionSnapshot::capture(session, items, effects, combat)?,
            }
        }
        Some(Service::Paper(paper)) => {
            let Paper{assets,scene,view:projection_lease,progress,prepared:pending_presentation,policy,fog_rgb,finished_frame:finish_lease,advanced_frame:engine_frame_lease}=paper;
            let _engine_frame_lease=engine_frame_lease;
            let scene=scene.as_ref().ok_or("newspaper handoff has no prepared prison state")?;
            let PreparedSceneState{state,post_load_rng}=scene;
            if assets.cinematic!=Cinematic::Prison||state.kind!=Cinematic::Prison||projection_lease.kind!=Some(crate::cinematic_native_backend::NativeSceneId::Ending(Cinematic::Prison))||projection_lease.finish.is_some(){return Err("newspaper has mismatched prepared scene/view ownership".into());}
            if finish_lease.is_some()!=progress.outcome().is_some(){return Err("newspaper completion lease disagrees with semantic progress".into());}
            if pending_presentation.is_some()!=progress.last_presented_frame(exe)?.is_none(){return Err("newspaper pending presentation disagrees with actual published ordinal".into());}
            //The initial projection is a source cache, not a second semantic
            //camera. Reject an inconsistent cache rather than silently replacing it.
            let expected=initial(exe,assets,state,settings)?;
            let expected_policy=ProjectionPolicy{viewport:expected.environment.view,color_mode:ModelColorMode::StageZero,hardware_fog:expected.render_policy.hardware_fog,shade_start:expected.render_policy.shade.start,shade_shift:expected.render_policy.shade.shift as u8};
            if paper_policy_digest(policy)!=paper_policy_digest(&expected_policy)||*fog_rgb!=expected.environment.hardware_fog_color{return Err("newspaper cached projection differs from its source recipe".into());}
            let semantic = CinematicSession {
                scene: state.clone(),
                playback: crate::cinematic_playback_order::CinematicPlayback::restore_semantic(
                    Cinematic::Prison,
                    0,
                    crate::cinematic_playback_order::PlaybackStatus::Running,
                )?,
                last_published: None,
            };
            SavedService::Paper {
                scene: SessionSnapshot::capture(&semantic, items, effects, combat)?,
                progress: progress.semantic_snapshot()?,
                post_load_rng:*post_load_rng,
            }
        }
        Some(Service::Scores { started }) => {
            let completion_ready = flow.request() == Some(FinaleRequest::ReturnToMenu)
                || world
                    .get_resource::<crate::post_game_host::SuccessfulScoreLifecycle>()
                    .is_some_and(|l| l.has_scores_presented());
            if *started
                && !completion_ready
                && !world
                    .get_resource::<crate::post_game_host::PostGameScreen>()
                    .is_some_and(|screen| screen.showing)
            {
                return Err(
                    "score checkpoint lacks active session or actual completion receipt".into(),
                );
            }
            SavedService::Scores {
                started: *started,
                completion_ready,
            }
        }
        _ => return Err("transitional/recovery finale has no valid semantic checkpoint".into()),
    };
    let snapshot = Snapshot {
        version: 3,
        flow: flow.semantic_snapshot()?,
        service,
        view: View::of(settings)?,
        heading: *heading,
        last_held: *last_held,
        exe_digest: *blake3::hash(exe).as_bytes(),
        offsets_digest: offset_digest(
            world
                .get_resource::<RenderOffsets>()
                .ok_or("saved finale render table absent")?,
        ),
        sources: receipts.saved_sources()?,
    };
    snapshot.validate()?;
    Ok(Some(snapshot))
}
impl Snapshot {
    fn validate(&self) -> Result<(), String> {
        if self.version != 3 {
            return Err("unsupported finale checkpoint version".into());
        }
        let flow = FinaleFlow::restore_semantic(&self.flow)?;
        match (&self.service, flow.request()) {
            (SavedService::Scene { session }, Some(FinaleRequest::IslandDestruction))
                if session.kind() == Cinematic::Island => {}
            (SavedService::Scene { session }, Some(FinaleRequest::PrisonEpilogue))
                if session.kind() == Cinematic::Prison => {}
            (SavedService::Paper { scene, progress,post_load_rng:_ }, Some(FinaleRequest::NewspaperIntro))
                if scene.kind() == Cinematic::Prison =>
            {
                Newspaper::restore_semantic(progress)?;
            }
            (SavedService::Scores { .. }, Some(FinaleRequest::SubmitScores)) => {}
            (
                SavedService::Scores {
                    started: true,
                    completion_ready: true,
                },
                Some(FinaleRequest::ReturnToMenu),
            ) => {}
            _ => return Err("finale flow/service checkpoint mismatch".into()),
        }
        if matches!(
            self.service,
            SavedService::Scores {
                started: false,
                completion_ready: true
            }
        ) {
            return Err("score completion cannot precede entry".into());
        }
        self.view.source()?;
        if self.sources.is_empty() {
            return Err("ending checkpoint lacks consumed asset receipts".into());
        }
        Ok(())
    }
}
enum Ready {
    Scene {
        assets: NativeCinematicAssets,
        session: CinematicSession,
        graphics: PreparedNativeBackend,
    },
    Paper {
        assets: NativeCinematicAssets,
        scene: PreparedSceneState,
        progress: Newspaper,
        graphics: PreparedNativeBackend,
        paper: PreparedNewspaperPresentation,
        policy: ProjectionPolicy,
        fog: Option<u32>,
    },
    Scores {
        started: bool,
        completion_ready: bool,
        audio: crate::game_audio::PreparedAudioBank,
    },
}
pub(crate) struct PreparedRestore {
    host: FinaleHost,
    ready: Ready,
    offsets: RenderOffsets,
}
///All source/CPU/GPU plans validated against SAVED canonical owners before
///outgoing view cleanup. Current live phase need not already be Cleared.
pub(crate) fn prepare_restore(
    world: &World,
    saved: &Snapshot,
    items: &WorldItems,
    effects: &WorldEffects,
    combat: CombatSaveState,
    offsets: &RenderOffsets,
) -> Result<PreparedRestore, String> {
    saved.validate()?;
    if offset_digest(offsets) != saved.offsets_digest {
        return Err("saved finale render offset table differs".into());
    }
    let exe: Arc<[u8]> = Arc::from(
        world
            .resource::<crate::character_visual::CharacterAssets>()
            .executable(),
    );
    if *blake3::hash(&exe).as_bytes() != saved.exe_digest {
        return Err("saved finale executable changed".into());
    }
    let receipts = ContentReceipts::default();
    let repo = world
        .resource::<crate::stage_entry::StageEntrySource>()
        .repository()
        .with_read_observer(receipts.observer());
    crate::content_receipts::verify_saved_sources(&repo, &saved.sources)?;
    let settings = saved.view.source()?;
    let policy = world.resource::<GameAudio>().playback_policy();
    let frame_for = |assets: &NativeCinematicAssets, state: &CinematicSceneState| {
        initial(&exe, assets, state, &settings)
    };
    let ready = match &saved.service {
        SavedService::Scene { session } => {
            let assets = NativeCinematicAssets::load(&repo, &exe, session.kind())?;
            let session = session.restore_with_rng(items, effects, combat.rng_state())?;
            let (frame, _) =
                session.prepared_saved_publication(&exe, &assets, offsets, &settings)?;
            let graphics = PreparedNativeBackend::prepare_for_restore(
                world,
                &repo,
                &exe,
                &assets,
                &frame,
                RenderLayers::layer(63),
                policy,
                GamePhase::Cleared,
            )?;
            Ready::Scene {
                assets,
                session,
                graphics,
            }
        }
        SavedService::Paper { scene, progress,post_load_rng } => {
            let assets = NativeCinematicAssets::load(&repo, &exe, Cinematic::Prison)?;
            let session = scene.restore_with_rng(items, effects, combat.rng_state())?;
            if session.playback.next_tick() != 0 || session.last_published.is_some() {
                return Err("newspaper prepared Prison scene already advanced".into());
            }
            let frame = frame_for(&assets, &session.scene)?;
            let graphics = PreparedNativeBackend::prepare_for_restore(
                world,
                &repo,
                &exe,
                &assets,
                &frame,
                RenderLayers::layer(63),
                policy,
                GamePhase::Cleared,
            )?;
            let paper = PreparedNewspaperPresentation::prepare(&assets)?;
            let projection = ProjectionPolicy {
                viewport: frame.environment.view,
                color_mode: ModelColorMode::StageZero,
                hardware_fog: frame.render_policy.hardware_fog,
                shade_start: frame.render_policy.shade.start,
                shade_shift: frame.render_policy.shade.shift as u8,
            };
            Ready::Paper {
                assets,
                scene: PreparedSceneState {
                    state: session.scene,
                    post_load_rng: *post_load_rng,
                },
                progress: Newspaper::restore_semantic(progress)?,
                graphics,
                paper,
                policy: projection,
                fog: frame.environment.hardware_fog_color,
            }
        }
        SavedService::Scores {
            started,
            completion_ready,
        } => {
            let incoming = GameAudio::from_cinematic(
                &repo,
                &exe,
                Cinematic::Prison,
                policy.enabled,
                policy.silent_probe,
            )?;
            Ready::Scores {
                started: *started,
                completion_ready: *completion_ready,
                audio: crate::game_audio::PreparedAudioBank::prepare(world, incoming, policy)?,
            }
        }
    };
    let host = FinaleHost {
        flow: FinaleFlow::restore_semantic(&saved.flow)?,
        service: None,
        exe,
        repo,
        receipts,
        settings,
        heading: saved.heading,
        last_held: saved.last_held,
        error: None,
    };
    Ok(PreparedRestore {
        host,
        ready,
        offsets: offsets.clone(),
    })
}
///Bounded admitted incoming path for Scores. Scene/Paper still need their
///own native projection publication tokens; they are explicitly rejected here.
pub(crate) struct AdmittedScoresRestore {
    host:FinaleHost,
    offsets:RenderOffsets,
    cancellation:super::AdmittedFinaleCancellation,
    audio:crate::game_audio::AdmittedAudioBank,
    saved_audio:Option<crate::game_audio::AudioSaveState>,
    phase:crate::post_game_host::PreparedCheckpointPhase,
    return_to_menu:bool,
    world:bevy::ecs::world::WorldId,
}
#[derive(Resource)]
struct PendingAdmittedScoresRestore {host:FinaleHost,return_to_menu:bool}
impl PreparedRestore {
    ///All fallible input/flow/source work is completed before outgoing teardown.
    ///Caller must publish under the same exclusive checkpoint commit and must
    ///NOT also publish another outgoing/incoming audio or cancellation token.
    pub(crate) fn admit_scores_checkpoint(
        self,world:&World,captured:GamePhase,
        terminal:Option<crate::post_game_host::PostGameSession>,
        saved_audio:Option<crate::game_audio::AudioSaveState>,
    )->Result<AdmittedScoresRestore,String>{
        let Self{mut host,ready,offsets}=self;
        let Ready::Scores{started,completion_ready,audio}=ready else{return Err("Scene/Paper finale restore requires its admitted native projection transaction".into())};
        if started&&!completion_ready&&terminal.is_none(){return Err("active restored finale scores lack their saved terminal session".into());}
        //This transition is source semantics, but it must be evaluated on the
        //owned prepared flow now, never after canonical mutation reports success.
        if completion_ready&&host.flow.request()==Some(FinaleRequest::SubmitScores){host.flow.scores_finished()?;}
        let return_to_menu=host.flow.request()==Some(FinaleRequest::ReturnToMenu);
        let phase=crate::post_game_host::prepare_checkpoint_phase(world,captured,GamePhase::Cleared,terminal)?;
        let cancellation=super::admit_cancel_projections_for_checkpoint(world)?;
        let audio=audio.admit(world)?;
        host.service=Some(Service::Scores{started});
        Ok(AdmittedScoresRestore{host,offsets,cancellation,audio,saved_audio,phase,return_to_menu,world:world.id()})
    }
}
impl AdmittedScoresRestore {
    ///Only owned cached tokens are published. Saved logical audio is attached
    ///once; no sources, score submission/ranking, frame drawing or RNG runs.
    pub(crate) fn publish(self,world:&mut World){
        debug_assert_eq!(self.world,world.id());
        self.cancellation.publish(world); //Projection-only: leaves audio intact.
        self.audio.publish(world);         //The ONE full audio retirement/rebind.
        if let Some(saved)=self.saved_audio{world.resource_mut::<GameAudio>().restore_state(&saved);}
        world.insert_resource(self.offsets);
        self.phase.publish(world);
        world.insert_resource(PendingAdmittedScoresRestore{host:self.host,return_to_menu:self.return_to_menu});
    }
}
fn finish_admitted_scores(pending:PendingAdmittedScoresRestore,world:&mut World){
    if pending.return_to_menu {
        world.init_resource::<crate::post_game_host::SuccessfulScoreLifecycle>();
        world.resource_mut::<crate::post_game_host::SuccessfulScoreLifecycle>().restore_menu_intent();
        if let Some(mut menu)=world.get_resource_mut::<crate::modern_menu::MenuState>(){menu.return_home();}
        world.resource_mut::<NextState<GamePhase>>().set(GamePhase::Title);
    }
    if let Some(mut menu)=world.get_resource_mut::<crate::modern_menu::MenuState>(){menu.capture=false;}
    world.insert_resource(pending.host);
    if let Some(mut save)=world.get_resource_mut::<crate::game::save_state::QuickSave>(){save.status="ENDING RESTORED".into();}
    event(world,"finale_checkpoint_restore","admitted scores restore; original flow retained; no resubmission");
}
enum AdmittedNativeService {
    Scene{assets:NativeCinematicAssets,session:CinematicSession},
    Paper{assets:NativeCinematicAssets,scene:PreparedSceneState,progress:Newspaper,prepared:Option<PreparedNewspaperPresentation>,policy:ProjectionPolicy,fog:Option<u32>},
}
pub(crate) struct AdmittedScenePaperRestore {
    host:FinaleHost,service:AdmittedNativeService,offsets:RenderOffsets,
    cancellation:super::AdmittedFinaleCancellation,
    projection:crate::cinematic_native_backend::AdmittedNativeProjection,
    audio:crate::game_audio::AdmittedAudioBank,
    saved_audio:Option<crate::game_audio::AudioSaveState>,
    phase:crate::post_game_host::PreparedCheckpointPhase,
    world:bevy::ecs::world::WorldId,
}
#[derive(Resource)]
struct PendingAdmittedNativeRestore{host:FinaleHost,service:AdmittedNativeService,view:NativeViewState}
fn native_scratch(live:&World,offsets:&RenderOffsets)->Result<(World,std::collections::HashMap<Entity,Entity>),String>{
    let mut scratch=World::new();
    scratch.init_resource::<Assets<Mesh>>();scratch.init_resource::<Assets<Image>>();scratch.init_resource::<Assets<crate::cinematic_projection::CinematicMaterial>>();scratch.init_resource::<Assets<ColorMaterial>>();
    scratch.insert_resource(State::new(GamePhase::Cleared));
    scratch.insert_resource(FrameCount(live.get_resource::<FrameCount>().ok_or("native restore frame owner absent")?.0));
    scratch.insert_resource(offsets.clone());
    crate::game_audio::install_checkpoint_scratch_audio(live,&mut scratch)?;
    if live.contains_resource::<crate::impact_visual::encoded_billboards::EncodedBillboardSupport>(){scratch.init_resource::<crate::impact_visual::encoded_billboards::EncodedBillboardSupport>();}
    let borrowed=crate::cinematic_view_isolation::mirror_after_release(live,&mut scratch)?;
    Ok((scratch,borrowed))
}
impl PreparedRestore {
    ///Runs existing native activation and exact saved-frame publication only in
    ///a disposable CPU World. All source, matrix/fog/model/sprite/newspaper and
    ///owner errors are therefore resolved BEFORE live canonical teardown.
    pub(crate) fn admit_scene_paper_checkpoint(self,world:&World,captured:GamePhase,terminal:Option<crate::post_game_host::PostGameSession>,saved_audio:Option<crate::game_audio::AudioSaveState>)->Result<AdmittedScenePaperRestore,String>{
        let Self{host,ready,offsets}=self;
        let (mut scratch,borrowed)=native_scratch(world,&offsets)?;
        let mut view=NativeViewState::default();
        let service=match ready {
            Ready::Scene{assets,session,graphics}=>{
                {let mut backend=BevyBackend{world:&mut scratch,view:&mut view,prepared:Some(graphics)};
                    backend.preflight_scene(&assets,&session.scene,&offsets)?;backend.activate_scene(&assets)?;
                    session.republish(&host.exe,&assets,&offsets,&host.settings,&mut backend)?;
                    if let crate::cinematic_playback_order::PlaybackStatus::Finished(outcome)=session.playback.status(){backend.request_finish(assets.cinematic,outcome)?;}
                }
                AdmittedNativeService::Scene{assets,session}
            }
            Ready::Paper{assets,scene,progress,graphics,paper,policy,fog}=>{
                {let mut backend=BevyBackend{world:&mut scratch,view:&mut view,prepared:Some(graphics)};backend.preflight_scene(&assets,&scene.state,&offsets)?;backend.activate_scene(&assets)?;}
                view.enter_newspaper(&mut scratch)?;
                let mut prepared=Some(paper);
                if let Some(frame)=progress.last_presented_frame(&host.exe)?{
                    let camera=view.camera.ok_or("prepared newspaper camera absent")?;let sky=view.sky_camera(&scratch)?;
                    prepared.take().unwrap().apply(&mut scratch,camera,sky,&frame,&policy,fog)?;
                }
                AdmittedNativeService::Paper{assets,scene,progress,prepared,policy,fog}
            }
            Ready::Scores{..}=>return Err("Scores checkpoint requires its admitted score/terminal transaction".into()),
        };
        //Scratch has no audio update schedule. Recover decoded CPU content only;
        //scratch handles never enter the live audio bank or render assets.
        let incoming=crate::game_audio::take_checkpoint_scratch_audio(&mut scratch)?;
        let projection=crate::cinematic_native_backend::CachedNativeProjection::take(&mut scratch,view,borrowed,world)?;
        let phase=crate::post_game_host::prepare_checkpoint_phase(world,captured,GamePhase::Cleared,terminal)?;
        let cancellation=super::admit_cancel_projections_for_checkpoint(world)?;
        let projection=projection.admit(world)?;
        let policy=world.resource::<GameAudio>().playback_policy();
        let audio=crate::game_audio::PreparedAudioBank::prepare(world,incoming,policy)?.admit(world)?;
        Ok(AdmittedScenePaperRestore{host,service,offsets,cancellation,projection,audio,saved_audio,phase,world:world.id()})
    }
}
impl AdmittedScenePaperRestore {
    ///One composed exclusive commit, with ONE audio handoff. Every operation
    ///uses cached owned data; no source IO, scene advance or input validation.
    pub(crate) fn publish(self,world:&mut World){
        debug_assert_eq!(self.world,world.id());
        self.cancellation.publish(world);
        self.audio.publish(world);
        if let Some(saved)=self.saved_audio{world.resource_mut::<GameAudio>().restore_state(&saved);}
        let view=self.projection.publish(world);
        world.insert_resource(self.offsets);
        self.phase.publish(world);
        world.insert_resource(PendingAdmittedNativeRestore{host:self.host,service:self.service,view});
    }
}
fn finish_admitted_native(mut pending:PendingAdmittedNativeRestore,world:&mut World){
    let now=world.resource::<FrameCount>().0;
    if let Some(finish)=&mut pending.view.finish{finish.requested_frame=now;}
    pending.host.service=Some(match pending.service{
        AdmittedNativeService::Scene{assets,session}=>Service::Scene(Scene{assets,session,view:pending.view,advanced_frame:Some(now)}),
        AdmittedNativeService::Paper{assets,scene,progress,prepared,policy,fog}=>{
            let finished_frame=progress.outcome().map(|_|now);
            Service::Paper(Paper{assets,scene:Some(scene),view:pending.view,progress,prepared,policy,fog_rgb:fog,finished_frame,advanced_frame:Some(now)})
        }
    });
    if let Some(mut menu)=world.get_resource_mut::<crate::modern_menu::MenuState>(){menu.capture=false;}
    world.insert_resource(pending.host);
    if let Some(mut save)=world.get_resource_mut::<crate::game::save_state::QuickSave>(){save.status="ENDING RESTORED".into();}
    event(world,"finale_checkpoint_restore","admitted native saved frame; source clocks/RNG unchanged");
}
#[derive(Resource)]
struct PendingFinaleRestore {
    prepared: PreparedRestore,
    audio: Option<crate::game_audio::AudioSaveState>,
}
pub(crate) fn checkpoint_capture_ready(world: &World) -> Result<(), String> {
    if world.contains_resource::<PendingFinaleRestore>() || world.contains_resource::<PendingAdmittedScoresRestore>() || world.contains_resource::<PendingAdmittedNativeRestore>() {
        return Err("ending checkpoint restore is still being published; retry after the transition".into());
    }
    Ok(())
}
///Called after baseline restoration/saved table commit, before new native
///publication. Actual activation waits until ordinary phase finalizer finished.
pub(crate) fn queue_restore(
    world: &mut World,
    prepared: PreparedRestore,
    audio: Option<crate::game_audio::AudioSaveState>,
) {
    world.insert_resource(PendingFinaleRestore { prepared, audio });
}
pub(crate) fn cancel_pending_restore(world: &mut World) {
    world.remove_resource::<PendingFinaleRestore>();
    world.remove_resource::<PendingAdmittedScoresRestore>();
    world.remove_resource::<PendingAdmittedNativeRestore>();
}
pub(crate) fn finish_restore(world: &mut World) {
    if world
        .get_resource::<State<GamePhase>>()
        .is_none_or(|p| *p.get() != GamePhase::Cleared)
    {
        return;
    }
    if let Some(pending)=world.remove_resource::<PendingAdmittedNativeRestore>(){finish_admitted_native(pending,world);return;}
    if let Some(pending)=world.remove_resource::<PendingAdmittedScoresRestore>(){finish_admitted_scores(pending,world);return;}
    let Some(pending) = world.remove_resource::<PendingFinaleRestore>() else {
        return;
    };
    let PreparedRestore {
        mut host,
        ready,
        offsets,
    } = pending.prepared;
    world.insert_resource(offsets.clone());
    let now = world.resource::<FrameCount>().0;
    let result = (|| -> Result<Service, String> {
        match ready {
            Ready::Scene {
                assets,
                session,
                graphics,
            } => {
                let mut view = NativeViewState::default();
                let result = (|| {
                    let mut backend = BevyBackend {
                        world,
                        view: &mut view,
                        prepared: Some(graphics),
                    };
                    backend.preflight_scene(&assets, &session.scene, &offsets)?;
                    backend.activate_scene(&assets)?;
                    session.republish(
                        &host.exe,
                        &assets,
                        &offsets,
                        &host.settings,
                        &mut backend,
                    )?;
                    if let crate::cinematic_playback_order::PlaybackStatus::Finished(outcome) =
                        session.playback.status()
                    {
                        backend.request_finish(assets.cinematic, outcome)?;
                    }
                    Ok::<_, String>(())
                })();
                if let Err(e) = result {
                    host.service = Some(Service::Recovery(view));
                    return Err(e);
                }
                Ok(Service::Scene(Scene {
                    assets,
                    session,
                    view,
                    advanced_frame: Some(now),
                }))
            }
            Ready::Paper {
                assets,
                scene,
                progress,
                graphics,
                paper,
                policy,
                fog,
            } => {
                let mut view = NativeViewState::default();
                let result =
                    (|| -> Result<(Option<PreparedNewspaperPresentation>, Option<u32>), String> {
                        {
                            let mut backend = BevyBackend {
                                world,
                                view: &mut view,
                                prepared: Some(graphics),
                            };
                            backend.preflight_scene(&assets, &scene.state, &offsets)?;
                            backend.activate_scene(&assets)?;
                        }
                        view.enter_newspaper(world)?;
                        let mut prepared = Some(paper);
                        if let Some(frame) = progress.last_presented_frame(&host.exe)? {
                            let camera = view.camera.ok_or("restored newspaper camera absent")?;
                            let sky = view.sky_camera(world)?;
                            prepared
                                .take()
                                .unwrap()
                                .apply(world, camera, sky, &frame, &policy, fog)?;
                        }
                        let finished_frame = progress.outcome().map(|_| now);
                        Ok((prepared, finished_frame))
                    })();
                let (prepared, finished_frame) = match result {
                    Ok(v) => v,
                    Err(e) => {
                        //Keep the view lease intact. Its accepted teardown
                        //validates terrain before releasing paper/black cameras.
                        host.service = Some(Service::Recovery(view));
                        return Err(e);
                    }
                };
                Ok(Service::Paper(Paper {
                    assets,
                    scene: Some(scene),
                    view,
                    progress,
                    prepared,
                    policy,
                    fog_rgb: fog,
                    finished_frame,
                    advanced_frame: Some(now),
                }))
            }
            Ready::Scores {
                started,
                completion_ready,
                audio,
            } => {
                audio.apply(world)?;
                //Apply an actual previously delivered completion receipt once;
                //never restart score entry/ranking to reconstruct this state.
                if completion_ready && host.flow.request() == Some(FinaleRequest::SubmitScores) {
                    host.flow.scores_finished()?;
                }
                if host.flow.request() == Some(FinaleRequest::ReturnToMenu) {
                    world.init_resource::<crate::post_game_host::SuccessfulScoreLifecycle>();
                    world
                        .resource_mut::<crate::post_game_host::SuccessfulScoreLifecycle>()
                        .restore_menu_intent();
                    if let Some(mut menu) =
                        world.get_resource_mut::<crate::modern_menu::MenuState>()
                    {
                        menu.return_home();
                    }
                    world
                        .resource_mut::<NextState<GamePhase>>()
                        .set(GamePhase::Title);
                }
                Ok(Service::Scores { started })
            }
        }
    })();
    let restored = match result {
        Ok(service) => {
            host.service = Some(service);
            true
        }
        Err(e) => {
            if let Some(mut save) = world.get_resource_mut::<crate::game::save_state::QuickSave>() {
                save.status = format!("ENDING LOAD FAILED: {e}");
            }
            fail(world, &mut host, e);
            false
        }
    };
    //Backend bank replacement must not discard saved mixer/pending voice state.
    if restored {if let Some(audio)=pending.audio{if let Some(mut bank)=world.get_resource_mut::<GameAudio>(){bank.restore_state(&audio);}}}
    if let Some(mut menu) = world.get_resource_mut::<crate::modern_menu::MenuState>() {
        menu.capture = false;
    }
    world.insert_resource(host);
    if restored {
        if let Some(mut save) = world.get_resource_mut::<crate::game::save_state::QuickSave>() {
            save.status = "ENDING RESTORED".into();
        }
        event(
            world,
            "finale_checkpoint_restore",
            "semantic restore; non-advancing publication; new engine-frame lease",
        );
    } else {
        event(
            world,
            "finale_checkpoint_restore_failed",
            "prepared content could not activate; stopped for recovery",
        );
    }
}

fn paper_policy_digest(policy:&ProjectionPolicy)->[u8;32]{
    let ProjectionPolicy{viewport,color_mode,hardware_fog,shade_start,shade_shift}=policy;
    let fighting_force_pc_core::pc_model_vertices::ModelVertexView{matrix,scale,center,bounds,near,far,depth_scale,reciprocal_scale,light}=viewport;
    let mut hash=blake3::Hasher::new();
    for value in matrix.iter().flatten().chain(scale).chain(center).chain(bounds).chain([near,far,depth_scale,reciprocal_scale]){hash.update(&value.to_bits().to_le_bytes());}
    hash.update(&light.to_le_bytes());hash.update(&shade_start.to_bits().to_le_bytes());hash.update(&[*shade_shift,u8::from(*hardware_fog),match color_mode{ModelColorMode::StageZero=>0,ModelColorMode::DepthShaded=>1}]);
    *hash.finalize().as_bytes()
}



///All saved finale service variants now select a concrete admitted owner path.
pub(crate) enum AdmittedFinaleRestore {
    Scores(AdmittedScoresRestore),
    Native(AdmittedScenePaperRestore),
}
impl PreparedRestore {
    pub(crate) fn admit_checkpoint(self,world:&World,captured:GamePhase,terminal:Option<crate::post_game_host::PostGameSession>,saved_audio:Option<crate::game_audio::AudioSaveState>)->Result<AdmittedFinaleRestore,String>{
        if matches!(&self.ready,Ready::Scores{..}) {
            self.admit_scores_checkpoint(world,captured,terminal,saved_audio).map(AdmittedFinaleRestore::Scores)
        } else {
            self.admit_scene_paper_checkpoint(world,captured,terminal,saved_audio).map(AdmittedFinaleRestore::Native)
        }
    }
}
impl AdmittedFinaleRestore {
    pub(crate) fn publish(self,world:&mut World){match self{Self::Scores(token)=>token.publish(world),Self::Native(token)=>token.publish(world)}}
}
