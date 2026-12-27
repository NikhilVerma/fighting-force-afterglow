//! Campaign success441C60 ->441720(6/7) ->44D820 over real Bevy owners.
//! One semantic scene clock; ordinary engine render/audio schedules do delivery.

use crate::{
    cinematic_assets::{Cinematic, NativeCinematicAssets},
    cinematic_frame_assembler::{self, CanonicalScene, ViewSettings},
    cinematic_frame_composition::ProjectionPolicy,
    cinematic_island_world::CinematicShake,
    cinematic_native_backend::{BevyBackend, NativeViewState, PreparedNativeBackend},
    cinematic_render_offsets::RenderOffsets,
    cinematic_runtime::{CanonicalPools, CapturedInput, CinematicSession, NativeBackend},
    cinematic_scene_state::{CinematicSceneState, PreparedSceneState},
    cinematic_viewport::{OutputSize, ProjectionConstants},
    enemy_combat::CombatDirector,
    finale_flow::{FinaleFlow, FinaleRequest, NewspaperOutcome, SceneOutcome},
    game::{GamePhase, world_effects::WorldEffects, world_items::WorldItems},
    game_audio::{GameAudio, SoundCueQueue},
    newspaper::{self, Newspaper, NewspaperFrame, NewspaperServices},
    newspaper_presentation::{self, PreparedNewspaperPresentation},
};
use bevy::{camera::visibility::RenderLayers, diagnostic::FrameCount, prelude::*};
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository, pc_model_vertices_mode1::ModelColorMode,
};
use std::sync::Arc;

///Admission marker: native pending tokens have an installed finalizer.
#[derive(Resource)]
pub(crate) struct FinaleCheckpointFinalizerInstalled;
pub(crate) struct FinaleHostPlugin;
impl Plugin for FinaleHostPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(FinaleCheckpointFinalizerInstalled);
        app.add_systems(bevy::state::state::StateTransition,checkpoint::finish_restore.in_set(crate::post_game_host::CheckpointFinalizeSet::FinaleProjection));
        app.add_systems(FixedUpdate, advance_scene)
            .add_systems(Update, advance_handoff);
    }
}
struct Scene {
    assets: NativeCinematicAssets,
    session: CinematicSession,
    view: NativeViewState,
    advanced_frame: Option<u32>,
}
struct Paper {
    assets: NativeCinematicAssets,
    scene: Option<PreparedSceneState>,
    view: NativeViewState,
    progress: Newspaper,
    prepared: Option<PreparedNewspaperPresentation>,
    policy: ProjectionPolicy,
    fog_rgb: Option<u32>,
    finished_frame: Option<u32>,
    advanced_frame: Option<u32>,
}
enum Service {
    Scene(Scene),
    Paper(Paper),
    Scores { started: bool },
    Recovery(NativeViewState),
}
#[derive(Resource)]
pub(crate) struct FinaleHost {
    flow: FinaleFlow,
    service: Option<Service>,
    exe: Arc<[u8]>,
    repo: AssetRepository,
    receipts: crate::content_receipts::ContentReceipts,
    settings: ViewSettings,
    heading: i16,
    last_held: u32,
    error: Option<String>,
}
pub(crate) fn active(world: &World) -> bool {
    world.contains_resource::<FinaleHost>()
}
fn event(world: &mut World, kind: &str, detail: &str) {
    let tick = world
        .get_resource::<crate::stage_flow::StageRun>()
        .map_or(0, |r| r.ticks);
    if let Some(mut t) = world.get_resource_mut::<crate::telemetry::Telemetry>() {
        t.record_event(tick, kind, detail);
    }
}
pub(crate) fn with_pools<T>(
    world: &mut World,
    f: impl FnOnce(&mut World, CanonicalPools<'_>) -> Result<T, String>,
) -> Result<T, String> {
    //resource_scope returns every canonical owner even on Err. No replacement
    //pool is installed and no isolated cinematic RNG or audio queue is created.
    world.resource_scope(|world, mut items: Mut<WorldItems>| {
        world.resource_scope(|world, mut effects: Mut<WorldEffects>| {
            world.resource_scope(|world, mut combat: Mut<CombatDirector>| {
                world.resource_scope(|world, mut sounds: Mut<SoundCueQueue>| {
                    f(
                        world,
                        CanonicalPools {
                            items: &mut items,
                            effects: &mut effects,
                            combat: &mut combat,
                            sounds: &mut sounds,
                        },
                    )
                })
            })
        })
    })
}
pub(crate) fn held(world: &mut World) -> u32 {
    let mut result = 0;
    if let Some(keys) = world.get_resource::<ButtonInput<KeyCode>>() {
        //422F70 polls raw held keys. Diagnostic shortcuts remain available
        //during a scene, including pressing Ctrl one tick before Ctrl+B.
        let control = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
        if keys.get_pressed().any(|key| match key {
            KeyCode::F5 | KeyCode::F8 | KeyCode::F9 | KeyCode::ControlLeft | KeyCode::ControlRight => false,
            KeyCode::KeyB if control => false,
            _ => true,
        }) {
            result |= 1;
        }

        if keys.pressed(KeyCode::Enter) || keys.pressed(KeyCode::Space) {
            result |= 0x20;
        }
        if keys.pressed(KeyCode::Escape) {
            result |= 0x1000;
        }
    }
    let mut q = world.query::<&Gamepad>();
    for pad in q.iter(world) {
        if pad.get_pressed().next().is_some() {
            result |= 1;
        }

        if pad.pressed(GamepadButton::South) || pad.pressed(GamepadButton::Start) {
            result |= 0x20;
        }
        if pad.pressed(GamepadButton::East) {
            result |= 0x1000;
        }
    }
    result
}
/// Cinematics borrow the gameplay camera's target and viewport. An image
/// target has physical pixels even when Bevy has no primary window.
fn output_size(world: &mut World) -> Result<OutputSize, String> {
    use bevy::{
        camera::RenderTarget,
        window::{PrimaryWindow, WindowRef},
    };
    let mut primary = world.query_filtered::<&Window, With<PrimaryWindow>>();
    let mut cameras =
        world.query_filtered::<(&Camera, &RenderTarget), With<crate::presentation::FollowCamera>>();
    let (camera, target) = cameras
        .single(world)
        .map_err(|e| format!("cinematic needs one gameplay output: {e}"))?;
    let extent = match target {
        RenderTarget::Image(image) => world
            .get_resource::<Assets<Image>>()
            .and_then(|assets| assets.get(&image.handle))
            .ok_or("cinematic output image is missing")?
            .size(),
        RenderTarget::Window(reference) => {
            let window = match reference {
                WindowRef::Primary => primary.single(world).ok(),
                WindowRef::Entity(id) => world.get::<Window>(*id),
            }
            .ok_or("cinematic output window is missing")?;
            UVec2::new(window.physical_width(), window.physical_height())
        }
        _ => return Err("unsupported cinematic render target".into()),
    };
    let size = if let Some(viewport) = &camera.viewport {
        if !viewport.physical_position.cmple(extent).all()
            || !viewport
                .physical_size
                .cmple(extent - viewport.physical_position)
                .all()
        {
            return Err("cinematic viewport exceeds its target".into());
        }
        viewport.physical_size
    } else {
        extent
    };
    if size.min_element() == 0 {
        return Err("empty cinematic output".into());
    }
    Ok(OutputSize {
        width: i32::try_from(size.x).map_err(|_| "output width overflow")?,
        height: i32::try_from(size.y).map_err(|_| "output height overflow")?,
    })
}

pub(crate) fn settings(world: &mut World) -> Result<ViewSettings, String> {
    Ok(ViewSettings {
        output: output_size(world)?,
        constants: ProjectionConstants::SUPPLIED_PC,
        center_shift: 0.,
        //Native baseline deliberately selects the hardware fog branch. Its
        //shader is installed and checked; this is not a fabricated Windows cap.
        fog: crate::cinematic_render_policy::Inputs {
            enabled: true,
            capability: true,
        },
        prior_shade: crate::cinematic_render_policy::Shade {
            start: 0.,
            shift: 0,
        },
    })
}
fn initial(
    exe: &[u8],
    assets: &NativeCinematicAssets,
    state: &CinematicSceneState,
    settings: &ViewSettings,
) -> Result<cinematic_frame_assembler::PreparedCinematicFrame, String> {
    let rows = state.model_snapshot();
    let scene = match assets.cinematic {
        Cinematic::Island => CanonicalScene::Island(&rows),
        Cinematic::Prison => CanonicalScene::Prison(state.original_prison()?),
    };
    cinematic_frame_assembler::prepare(exe, assets, 0, 1, scene, 100, settings)
}
fn prepare(
    host: &FinaleHost,
    world: &World,
    kind: Cinematic,
    cooldown: i32,
    shake: CinematicShake,
) -> Result<
    (
        NativeCinematicAssets,
        PreparedSceneState,
        RenderOffsets,
        PreparedNativeBackend,
    ),
    String,
> {
    let assets = NativeCinematicAssets::load(&host.repo, &host.exe, kind)?;
    let state = CinematicSceneState::prepare(
        &host.exe,
        &assets,
        world.resource::<CombatDirector>().rng_state(),
        host.heading,
        cooldown,
        shake,
    )?;
    let offsets = world
        .get_resource::<RenderOffsets>()
        .ok_or("retained MOD offset table missing")?
        .prepare_catalog(&assets.models)?;
    let frame = initial(&host.exe, &assets, &state.state, &host.settings)?;
    let policy = world.resource::<GameAudio>().playback_policy();
    let graphics = PreparedNativeBackend::prepare(
        world,
        &host.repo,
        &host.exe,
        &assets,
        &frame,
        RenderLayers::layer(63),
        policy,
    )?;
    Ok((assets, state, offsets, graphics))
}
///Called only by a final numbered-stage clear, never by missing next-stage data.
pub(crate) fn request(world: &mut World) -> Result<(), String> {
    if active(world) {
        return Ok(());
    }
    if world
        .resource::<crate::stage_entry::LoadedStageEntry>()
        .stage()
        .campaign_index()
        != Some(24)
    {
        return Err("ending request is not final campaign stage".into());
    }
    if *world.resource::<State<GamePhase>>().get() != GamePhase::Cleared {
        return Err("ending requires accepted clear".into());
    }
    if !matches!(
        world.resource::<crate::stage_flow::StageRun>().progress,
        crate::stage_flow::StageProgress::ClearRequested { .. }
    ) {
        return Err("ending requires the source stage win request".into());
    }
    let mut flow = FinaleFlow::default();
    flow.begin()?;
    let receipts=crate::content_receipts::ContentReceipts::default();
    let repository=world.resource::<crate::stage_entry::StageEntrySource>().repository().with_read_observer(receipts.observer());
    let mut host = FinaleHost {
        flow,
        service: None,
        exe: Arc::from(
            world
                .resource::<crate::character_visual::CharacterAssets>()
                .executable(),
        ),
        repo:repository,
        receipts,
        settings: settings(world)?,
        heading: world
            .resource::<crate::camera_heading::CameraHeading>()
            .pose()
            .yaw,
        last_held: held(world),
        error: None,
    };
    let run = world.resource::<crate::stage_flow::StageRun>();
    //pc_breakable_prop::PropWorld documents the two distinct source globals.
    let shake = CinematicShake {
        horizontal: run.prop_effect_frames,
        secondary: run.prop_shake,
    };
    let (assets, prepared, offsets, graphics) = prepare(
        &host,
        world,
        Cinematic::Island,
        crate::game::scene_clock::current(world)?,
        shake,
    )?;
    let mut view = NativeViewState::default();
    let session = match begin(
        world,
        &host,
        &assets,
        prepared,
        &offsets,
        &mut view,
        Some(graphics),
        false,
    ) {
        Ok(session) => session,
        Err(error) => {
            host.service = Some(Service::Recovery(view));
            fail(world, &mut host, error.clone());
            world.insert_resource(host);
            return Err(error);
        }
    };
    world.insert_resource(offsets);
    host.service = Some(Service::Scene(Scene {
        assets,
        session,
        view,
        advanced_frame: None,
    }));
    let first_input = held(world);
    if let Some(Service::Scene(scene)) = host.service.as_mut() {
        if let Err(error) = advance_movie(world, &host.exe, &host.settings, scene, first_input) {
            fail(world, &mut host, error.clone());
            world.insert_resource(host);
            return Err(error);
        }
    }
    if let Some(mut menu) = world.get_resource_mut::<crate::modern_menu::MenuState>() {
        menu.capture = false;
    }
    world.insert_resource(host);
    event(
        world,
        "finale_begin",
        "441C60 ->441720(6); native C9 owners active",
    );
    Ok(())
}
fn begin(
    world: &mut World,
    host: &FinaleHost,
    assets: &NativeCinematicAssets,
    prepared: PreparedSceneState,
    offsets: &RenderOffsets,
    view: &mut NativeViewState,
    graphics: Option<PreparedNativeBackend>,
    initialized: bool,
) -> Result<CinematicSession, String> {
    //Clone only the rollback state at this content transaction, not a second
    //live simulation. Failed preparation keeps current canonical owners intact.
    let old_items = world.resource::<WorldItems>().clone();
    let old_effects = world.resource::<WorldEffects>().clone();
    let old_sounds = world.resource::<SoundCueQueue>().clone();
    let old_combat = world.resource::<CombatDirector>().save_state();
    world
        .resource_mut::<CombatDirector>()
        .commit_map_rng(prepared.post_load_rng);
    let result = with_pools(world, |world, pools| {
        let mut backend = BevyBackend {
            world,
            view,
            prepared: graphics,
        };
        if initialized {
            CinematicSession::begin_initialized(
                &host.exe,
                assets,
                prepared,
                pools,
                offsets,
                &host.settings,
                &mut backend,
            )
        } else {
            CinematicSession::begin(
                &host.exe,
                assets,
                prepared,
                pools,
                offsets,
                &host.settings,
                &mut backend,
            )
        }
    });
    match result {
        Ok(session) => {
            world
                .resource_mut::<CombatDirector>()
                .reset_source_controller_clock();
            Ok(session)
        }
        Err(e) => {
            world.insert_resource(old_items);
            world.insert_resource(old_effects);
            world.insert_resource(old_sounds);
            world
                .resource_mut::<CombatDirector>()
                .load_state(old_combat);
            Err(e)
        }
    }
}
fn paused(world: &World) -> bool {
    world
        .get_resource::<Time<Virtual>>()
        .is_some_and(Time::is_paused)
}
fn fail(world: &mut World, host: &mut FinaleHost, error: String) {
    event(world, "finale_error", &error);
    error!("native ending stopped: {error}");
    host.error = Some(error);
}
fn advance_scene(world: &mut World) {
    if !active(world) || paused(world) {
        return;
    }
    let mut host = world.remove_resource::<FinaleHost>().unwrap();
    if host.error.is_none() {
        let input = held(world);
        let edge = input & !host.last_held;
        host.last_held = input;
        if edge != 0 {
            event(
                world,
                "finale_input",
                &format!("held={input:#x} pressed={edge:#x}"),
            );
        }
        let result = (|| {
            match host.service.as_mut() {
                Some(Service::Scene(scene)) if scene.view.finish.is_none() => {
                    advance_movie(world, &host.exe, &host.settings, scene, input)?;
                }
                Some(Service::Paper(paper)) if paper.finished_frame.is_none() => {
                    advance_paper(world, &host.exe, paper, input)?;
                }
                _ => {}
            }
            Ok::<_, String>(())
        })();
        if let Err(e) = result {
            fail(world, &mut host, e);
        }
    }
    world.insert_resource(host);
}
fn advance_movie(
    world: &mut World,
    exe: &[u8],
    settings: &ViewSettings,
    scene: &mut Scene,
    input: u32,
) -> Result<(), String> {
    let frame = world.resource::<FrameCount>().0;
    if scene.view.finish.is_some() || scene.advanced_frame == Some(frame) {
        return Ok(());
    }
    let offsets = world.resource::<RenderOffsets>().clone();
    with_pools(world, |world, pools| {
        let mut backend = BevyBackend {
            world,
            view: &mut scene.view,
            prepared: None,
        };
        scene.session.advance(
            exe,
            &scene.assets,
            pools,
            &offsets,
            settings,
            CapturedInput {
                skip_requested: input != 0,
            },
            &mut backend,
        )
    })?;
    scene.advanced_frame = Some(frame);
    Ok(())
}
fn advance_paper(
    world: &mut World,
    exe: &[u8],
    paper: &mut Paper,
    input: u32,
) -> Result<(), String> {
    let frame = world.resource::<FrameCount>().0;
    if paper.advanced_frame == Some(frame) {
        return Ok(());
    }
    let mut services = PaperServices {
        world,
        view: &mut paper.view,
        prepared: &mut paper.prepared,
        policy: &paper.policy,
        fog_rgb: paper.fog_rgb,
        input,
    };
    let step = paper.progress.advance(exe, &mut services)?;
    if matches!(
        step,
        newspaper::Step::Presented { .. } | newspaper::Step::Finished(_)
    ) {
        paper.advanced_frame = Some(frame);
    }

    if matches!(step, newspaper::Step::Finished(_)) {
        paper.finished_frame = Some(services.world.resource::<FrameCount>().0);
    }
    Ok(())
}
fn later(now: u32, before: u32) -> bool {
    let distance = now.wrapping_sub(before);
    distance != 0 && distance < 0x80000000
}
fn advance_handoff(world: &mut World) {
    if !active(world) || paused(world) {
        return;
    }
    let mut host = world.remove_resource::<FinaleHost>().unwrap();
    if host.error.is_none() {
        if let Err(e) = handoff(world, &mut host) {
            fail(world, &mut host, e);
        }
    }
    if host.flow.request().is_some() || host.error.is_some() {
        world.insert_resource(host);
    } else {
        //Transfer input ownership after this host stops suppressing menu keys.
        if let Some(mut menu)=world.get_resource_mut::<crate::modern_menu::MenuState>(){menu.return_home();}
        event(
            world,
            "finale_complete",
            "score host acknowledged menu entry",
        );
    }
}
fn handoff(world: &mut World, host: &mut FinaleHost) -> Result<(), String> {
    let now = world.resource::<FrameCount>().0;
    match host.service.as_mut() {
        Some(Service::Scene(scene))
            if scene
                .view
                .finish
                .is_some_and(|f| later(now, f.requested_frame)) =>
        {
            let cooldown = scene.session.scene.event_cooldown;
            let shake = scene.session.scene.shake;
            let kind = scene.assets.cinematic;
            let expected_outcome = scene
                .view
                .finish
                .ok_or("scene handoff lost finish receipt")?
                .outcome;
            //CPU incoming plans precede outgoing release. A missing/modded
            //C11 resource must retain C9's actual final view and currentFlow.
            let incoming = if kind == Cinematic::Island {
                let (assets, prepared, offsets, graphics) =
                    prepare(host, world, Cinematic::Prison, cooldown, shake)?;
                let paper = if expected_outcome == SceneOutcome::Skipped {
                    None
                } else {
                    let initial = initial(&host.exe, &assets, &prepared.state, &host.settings)?;
                    let paper = PreparedNewspaperPresentation::prepare(&assets)?;
                    Some((initial, paper))
                };
                Some((assets, prepared, offsets, graphics, paper))
            } else {
                None
            };
            if kind == Cinematic::Prison || expected_outcome == SceneOutcome::Skipped {
                crate::post_game_host::preflight_successful_score_entry(world)?;
            }
            //Validate semantic handoff on a copy, preserving liveFlow until
            //the display owner accepts its explicit later-frame release.
            let mut next_flow = host.flow;
            next_flow.scene_finished(expected_outcome)?;
            let Some(Service::Scene(scene)) = host.service.as_mut() else {
                unreachable!()
            };
            let outcome = scene.view.release_after_presentation(world)?;
            debug_assert_eq!(outcome, expected_outcome);
            host.flow = next_flow;
            if kind == Cinematic::Island {
                //441720 initializes C11 even when its prior-skip guard wins.
                let (assets, prepared, offsets, graphics, paper_plan) =
                    incoming.ok_or("Island handoff has no prepared incoming scene")?;
                world
                    .resource_mut::<CombatDirector>()
                    .commit_map_rng(prepared.post_load_rng);
                world
                    .resource_mut::<CombatDirector>()
                    .reset_source_controller_clock();
                world.resource_mut::<WorldEffects>().reset(&host.exe)?;
                world.resource_mut::<WorldItems>().reset(&[]);
                world.resource_mut::<SoundCueQueue>().clear_pending();
                world.insert_resource(offsets);
                if outcome == SceneOutcome::Skipped {
                    host.service = Some(Service::Scores { started: false });
                } else {
                    let (initial, prepared_paper) =
                        paper_plan.ok_or("newspaper plans missing after accepted handoff")?;
                    let mut view = NativeViewState::default();
                    let activation = BevyBackend {
                        world,
                        view: &mut view,
                        prepared: Some(graphics),
                    }
                    .activate_scene(&assets)
                    .and_then(|_| view.enter_newspaper(world));
                    if let Err(error) = activation {
                        host.service = Some(Service::Recovery(view));
                        return Err(error);
                    }
                    let policy = ProjectionPolicy {
                        viewport: initial.environment.view,
                        color_mode: ModelColorMode::StageZero,
                        hardware_fog: initial.render_policy.hardware_fog,
                        shade_start: initial.render_policy.shade.start,
                        shade_shift: initial.render_policy.shade.shift as u8,
                    };
                    host.service = Some(Service::Paper(Paper {
                        assets,
                        scene: Some(prepared),
                        view,
                        progress: Newspaper::begin(newspaper::MusicPolicy {
                            source_mode_high_byte: 0,
                            enabled: false,
                        }),
                        prepared: Some(prepared_paper),
                        policy,
                        fog_rgb: initial.environment.hardware_fog_color,
                        finished_frame: None,
                        advanced_frame: None,
                    }));
                    let input = held(world);
                    if let Some(Service::Paper(paper)) = host.service.as_mut() {
                        advance_paper(world, &host.exe, paper, input)?; //music selection, disabled CD path
                        advance_paper(world, &host.exe, paper, input)?; //first real paper presentation
                    }
                    //Supplied RIP has no CD tracks; do not fake track24 playback.
                    event(
                        world,
                        "finale_cd_music_unavailable",
                        "no supplied CD track24; optional CD path disabled",
                    );
                }
            } else {
                host.service = Some(Service::Scores { started: false });
            }
        }
        Some(Service::Paper(paper)) if paper.finished_frame.is_some_and(|f| later(now, f)) => {
            let Some(Service::Paper(mut paper)) = host.service.take() else {
                unreachable!()
            };
            let result = (|| {
                let outcome = paper
                    .progress
                    .outcome()
                    .ok_or("newspaper final receipt without semantic outcome")?;
                if outcome == NewspaperOutcome::Cancel {
                    crate::post_game_host::preflight_successful_score_entry(world)?;
                }
                //View owner validates terrain first, then releases the paper's
                //black/camera lease and restores terrain in the right order.
                paper.view.leave_newspaper(world)?;
                if outcome == NewspaperOutcome::Cancel {
                    paper.view.release_for_transition(world)?;
                    host.flow.newspaper_finished(outcome)?;
                    Ok(None)
                } else {
                    let offsets = world.resource::<RenderOffsets>().clone();
                    let state = paper
                        .scene
                        .take()
                        .ok_or("newspaper lost initialized Prison scene")?;
                    let session = begin(
                        world,
                        host,
                        &paper.assets,
                        state,
                        &offsets,
                        &mut paper.view,
                        None,
                        true,
                    )?;
                    host.flow.newspaper_finished(outcome)?;
                    Ok(Some(session))
                }
            })();
            match result {
                Ok(Some(session)) => {
                    host.service = Some(Service::Scene(Scene {
                        assets: paper.assets,
                        session,
                        view: paper.view,
                        advanced_frame: None,
                    }));
                    let input = held(world);
                    if let Some(Service::Scene(scene)) = host.service.as_mut() {
                        advance_movie(world, &host.exe, &host.settings, scene, input)?;
                    }
                }
                Ok(None) => host.service = Some(Service::Scores { started: false }),
                Err(error) => {
                    host.service = Some(Service::Paper(paper));
                    return Err(error);
                }
            }
        }
        Some(Service::Scores { started }) => {
            if !*started {
                crate::post_game_host::begin_successful_score_entry(world)?;
                *started = true;
            }
            let mut receipts =
                world.resource_mut::<crate::post_game_host::SuccessfulScoreLifecycle>();
            if host.flow.request() == Some(FinaleRequest::SubmitScores)
                && receipts.take_scores_presented().is_some()
            {
                host.flow.scores_finished()?;
            }
            if host.flow.request() == Some(FinaleRequest::ReturnToMenu)
                && receipts.take_menu_entered().is_some()
            {
                host.flow.menu_entered()?;
            }
        }
        _ => {}
    }
    //No intervening gameplay render between released ending views and the
    //existing score owner's first opaque frame.
    if let Some(Service::Scores { started }) = host.service.as_mut() {
        if !*started {
            crate::post_game_host::begin_successful_score_entry(world)?;
            *started = true;
        }
    }
    Ok(())
}
///Only called AFTER replacement content has passed preflight, before mutable
///game owners or borrowed display entities are replaced by entry/restore.
pub(crate) struct AdmittedFinaleCancellation {
    release:Option<crate::cinematic_native_backend::AdmittedNativeRelease>,
    world:bevy::ecs::world::WorldId,
}
///Final admission is read-only, including pending restore ownership.
pub(crate) fn admit_cancel_accepted_transition(world:&World)->Result<AdmittedFinaleCancellation,String>{admit_cancel_mode(world,true)}
///Use ONLY when the same checkpoint transaction also owns an admitted incoming
///audio handoff. Never retire/rebind audio twice inside that transaction.
pub(crate) fn admit_cancel_projections_for_checkpoint(world:&World)->Result<AdmittedFinaleCancellation,String>{admit_cancel_mode(world,false)}
fn admit_cancel_mode(world:&World,replace_audio:bool)->Result<AdmittedFinaleCancellation,String>{
    let release=match world.get_resource::<FinaleHost>().and_then(|h|h.service.as_ref()) {
        Some(Service::Scene(s))=>Some(if replace_audio{s.view.admit_release(world)?}else{s.view.admit_projection_release(world)?}),
        Some(Service::Paper(p))=>Some(if replace_audio{p.view.admit_release(world)?}else{p.view.admit_projection_release(world)?}),
        Some(Service::Recovery(view))=>Some(if replace_audio{view.admit_release(world)?}else{view.admit_projection_release(world)?}),
        _=>None,
    };
    Ok(AdmittedFinaleCancellation{release,world:world.id()})
}
impl AdmittedFinaleCancellation {
    ///Publish immediately after admission under the same exclusive commit.
    pub(crate) fn publish(self,world:&mut World){
        debug_assert_eq!(self.world,world.id());
        checkpoint::cancel_pending_restore(world);
        if let Some(mut host)=world.remove_resource::<FinaleHost>() {
            if let Some(release)=self.release {match host.service.as_mut(){
                Some(Service::Scene(s))=>release.publish(world,&mut s.view),
                Some(Service::Paper(p))=>release.publish(world,&mut p.view),
                Some(Service::Recovery(view))=>release.publish(world,view),
                _=>unreachable!("admitted finale service changed inside exclusive commit"),
            }}
            event(world,"finale_cancel","accepted replacement preflight succeeded");
        }
    }
}
pub(crate) fn cancel_accepted_transition(world:&mut World)->Result<(),String>{
    admit_cancel_accepted_transition(world)?.publish(world);Ok(())
}
struct PaperServices<'a> {
    world: &'a mut World,
    view: &'a mut NativeViewState,
    prepared: &'a mut Option<PreparedNewspaperPresentation>,
    policy: &'a ProjectionPolicy,
    fog_rgb: Option<u32>,
    input: u32,
}
impl NewspaperServices for PaperServices<'_> {
    fn select_music(&mut self, track: u8, looping: bool) -> Result<(), String> {
        if track != 24 || looping {
            return Err("invalid source newspaper music intent".into());
        }
        Ok(())
    }
    fn try_start_music(&mut self, _: u8) -> Result<Option<newspaper::TrackPlayback>, String> {
        Err("optional CD transport unavailable".into())
    }
    fn retry_wait_elapsed(&mut self, _: u32) -> Result<bool, String> {
        Err("disabled CD path cannot wait".into())
    }
    fn present(&mut self, frame: &NewspaperFrame) -> Result<(), String> {
        if let Some(plan) = self.prepared.take() {
            let camera = self.view.camera.ok_or("newspaper model camera absent")?;
            let sky = self.view.sky_camera(self.world)?;
            plan.apply(self.world, camera, sky, frame, self.policy, self.fog_rgb)?;
        } else {
            newspaper_presentation::publish(self.world, frame, self.policy, self.fog_rgb)?;
        }
        Ok(())
    }
    fn controller_assignments(&mut self) -> Result<(Vec<u32>, bool), String> {
        Ok((vec![0], false))
    }
    fn poll_controller(&mut self, route: newspaper::ControllerRoute) -> Result<u32, String> {
        if route != (newspaper::ControllerRoute::Keyboard { player: 0 }) {
            return Err("unexpected native solo newspaper route".into());
        }
        Ok(self.input)
    }
}

///Diagnostic context only; not a serializer or a restorable checkpoint.
pub(crate) fn diagnostic_state(world: &World) -> serde_json::Value {
    let Some(host) = world.get_resource::<FinaleHost>() else {
        return serde_json::json!({"active":false});
    };
    let service = match host.service.as_ref() {
        Some(Service::Scene(scene)) => {
            serde_json::json!({"service":"scene","kind":format!("{:?}",scene.assets.cinematic),"source_clock":scene.session.playback.next_tick(),"clock_status":format!("{:?}",scene.session.playback.status()),"published_timeline_tick":scene.session.last_published.as_ref().map(|p|p.timeline_tick),"published_draw_frame":scene.session.last_published.as_ref().map(|p|p.draw_frame),"finish_pending":scene.view.finish.map(|f|serde_json::json!({"kind":format!("{:?}",f.kind),"outcome":format!("{:?}",f.outcome),"requested_engine_frame":f.requested_frame}))})
        }
        Some(Service::Paper(paper)) => {
            serde_json::json!({"service":"newspaper","kind":"Prison","next_ordinal":paper.progress.next_frame(&host.exe).ok().map(|f|f.ordinal),"outcome":paper.progress.outcome().map(|o|format!("{o:?}")),"finish_pending":paper.finished_frame.is_some(),"finished_engine_frame":paper.finished_frame,"prepared_presentation":paper.prepared.is_some()})
        }
        Some(Service::Scores { started }) => {
            serde_json::json!({"service":"scores","started":started})
        }
        Some(Service::Recovery(view)) => {
            serde_json::json!({"service":"recovery","kind":view.kind.map(|k|format!("{k:?}")),"finish_pending":view.finish.is_some()})
        }
        None => serde_json::json!({"service":"transition"}),
    };
    serde_json::json!({"active":true,"flow_request":host.flow.request().map(|r|format!("{r:?}")),"skipped":host.flow.skipped(),"last_held":host.last_held,"error":host.error,"presentation":service})
}

#[path="finale_host_checkpoint.rs"]mod checkpoint;
pub(crate) use checkpoint::{Snapshot,PreparedRestore,capture_checkpoint,prepare_restore,queue_restore,checkpointable,checkpoint_capture_ready};

pub(crate) use checkpoint::AdmittedFinaleRestore;
