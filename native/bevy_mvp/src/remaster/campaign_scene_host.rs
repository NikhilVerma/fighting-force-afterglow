//!Campaign in-engine scenes: one shared session, canonical pools and staged entry.
//!Ending FinaleFlow/v3 snapshots remain in their existing host.
use crate::{
    campaign_bevy_backend::CampaignBevyBackend,
    campaign_scene_assets::{CampaignScene, CampaignSceneResources, ScenePlayerKinds},
    campaign_scene_runtime::{CampaignSession, RenderContext},
    campaign_scene_state::{CampaignSceneState, PreparedCampaignSceneState},
    campaign_state::CampaignState,
    cinematic_actor_visual::PreparedCinematicActors,
    cinematic_frame_assembler::{self, ViewSettings},
    cinematic_frame_composition::ResolvedFrame,
    cinematic_island_world::CinematicShake,
    cinematic_native_backend::{
        AdmittedNativeRelease, BevyBackend, NativeViewState, PreparedNativeBackend,
    },
    cinematic_render_offsets::RenderOffsets,
    cinematic_runtime::CapturedInput,
    enemy_combat::CombatDirector,
    game::{GamePhase, world_effects::WorldEffects, world_items::WorldItems},
    game_audio::SoundCueQueue,
    interstage_timeline::InterstageScene,
    intro_c1_actor_assets::IntroActorAssets,
    intro_c1_actors::IntroActorSeed,
    stage_catalog::StageId,
    stage_entry::{LoadedStageEntry, StageEntry, StageEntryLifecycle, StageEntrySource},
};
use bevy::{
    diagnostic::FrameCount,
    ecs::message::MessageCursor,
    prelude::*,
    state::state::{StateTransition, StateTransitionSystems},
};
use fighting_force_pc_core::{
    pc_actor_animation::ActorAnimationState, pc_asset_repository::AssetRepository,
    pc_player_character::PcPlayerCharacter,
};
use std::sync::Arc;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Purpose {
    NewCampaign,
    CampaignClear { source_index: usize },
}
struct PreparedActivation {
    state: PreparedCampaignSceneState,
    graphics: PreparedNativeBackend,
    actors: Option<PreparedCinematicActors>,
    offsets: RenderOffsets,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HostPhase {
    Prepared,
    Playing,
    AwaitStagePublished,
}
#[derive(Resource)]
pub(crate) struct CampaignSceneHost {
    pub(crate) purpose: Purpose,
    pub(crate) target: StageId,
    pub(crate) carry: CampaignState,
    pub(crate) previous: LoadedStageEntry,
    pub(crate) phase: HostPhase,
    pub(crate) assets: CampaignSceneResources,
    pub(crate) actor_assets: Option<IntroActorAssets>,
    pub(crate) session: Option<CampaignSession>,
    pub(crate) view: NativeViewState,
    prepared: Option<PreparedActivation>,
    pub(crate) settings: ViewSettings,
    pub(crate) context: RenderContext,
    pub(crate) exe: Arc<[u8]>,
    pub(crate) repository: AssetRepository,
    pub(crate) receipts: crate::content_receipts::ContentReceipts,
    pub(crate) last_held: u32,
    pub(crate) wait_for_release: bool,
    pub(crate) error: Option<String>,
    publication: Option<MessageCursor<StageEntryLifecycle>>,
    // Projection-only lease admitted before target acceptance; the exact native
    // generation remains owned until destination publication or cancellation.
    handoff_release: Option<AdmittedNativeRelease>,
}
///Root installs only after complete campaign-scene wire/restore support passes.
#[derive(Resource)]
pub(crate) struct CampaignSceneRestoreSupported;
pub(crate) struct CampaignSceneHostPlugin;
impl Plugin for CampaignSceneHostPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<checkpoint::CampaignCheckpointFinalizerInstalled>().add_systems(
            StateTransition,
            activate.after(StateTransitionSystems::EnterSchedules),
        )
        .add_systems(FixedUpdate, advance)
        .add_systems(Update, handoff)
        .add_systems(StateTransition,checkpoint::finish_restore.in_set(crate::post_game_host::CheckpointFinalizeSet::CampaignProjection));
    }
}
pub(crate) fn active(world: &World) -> bool {
    world.contains_resource::<CampaignSceneHost>()
}
///Use this (not active) to suppress ordinary render binding: the accepted
///destination must publish while the flow awaits its Published receipt.
pub(crate) fn owns_projection(world: &World) -> bool {
    world
        .get_resource::<CampaignSceneHost>()
        .is_some_and(|host| {
            if host.phase != HostPhase::AwaitStagePublished {
                return true;
            }
            //Keep old ordinary projection writes suspended while the final scene view is held.
            //Once the new baseline/phase is committed, permit its actual RenderCommit
            //to install the incoming generation before the Published acknowledgment.
            world
                .get_resource::<State<GamePhase>>()
                .is_none_or(|s| *s.get() != GamePhase::Playing)
                || world
                    .get_resource::<LoadedStageEntry>()
                    .is_none_or(|loaded| {
                        loaded.stage() != &host.target
                            || loaded.recipe() != StageEntry::Recorded { state: host.carry }
                    })
        })
}
fn event(world: &mut World, kind: &str, detail: &str) {
    let tick = world
        .get_resource::<crate::stage_flow::StageRun>()
        .map_or(0, |r| r.ticks);
    if let Some(mut t) = world.get_resource_mut::<crate::telemetry::Telemetry>() {
        t.record_event(tick, kind, detail);
    }
}
///Source441C60 table; indices are catalog indices, not stage labels.
pub(crate) fn scene_after_clear(from: usize, to: usize) -> Result<Option<CampaignScene>, String> {
    let expected = match from {
        5 => Some((6, InterstageScene::CityChase)),
        21 => Some((18, InterstageScene::NavalEscape)),
        20 => Some((17, InterstageScene::WingDeparture)),
        18 => Some((22, InterstageScene::IslandArrival)),
        17 => Some((22, InterstageScene::WingCrash)),
        24 => return Err("final clear belongs to FinaleFlow".into()),
        _ => None,
    };
    match expected {
        Some((target, scene)) if target == to => Ok(Some(CampaignScene::Transition(scene))),
        Some(_) => Err("campaign cinematic successor differs from source441C60".into()),
        None => Ok(None),
    }
}
pub(crate) fn request_new_campaign(
    world: &mut World,
    player: PcPlayerCharacter,
) -> Result<(), String> {
    if !world.contains_resource::<CampaignSceneRestoreSupported>() {
        return Err(
            "campaign scene checkpoint support is not enabled; current attempt retained".into(),
        );
    }
    let target = StageId::parse("11")?;
    let preview = crate::stage_entry::prepare_target_entry(
        world,
        target.clone(),
        StageEntry::Fresh { player },
    )?;
    let StageEntry::Recorded { state } =
        preview.recipe_with_source_rng(world.resource::<CombatDirector>().rng_state())?
    else {
        unreachable!("persisted entry context is Recorded")
    };
    request(
        world,
        Purpose::NewCampaign,
        CampaignScene::Introduction,
        target,
        state,
    )
}
pub(crate) fn request_after_clear(
    world: &mut World,
    scene: CampaignScene,
    target: StageId,
    carry: CampaignState,
) -> Result<(), String> {
    if *world.resource::<State<GamePhase>>().get() != GamePhase::Cleared {
        return Err("campaign interlude requires accepted clear phase".into());
    }
    let source = world
        .resource::<LoadedStageEntry>()
        .stage()
        .campaign_index()
        .ok_or("campaign source identity absent")?;
    let to = target
        .campaign_index()
        .ok_or("campaign destination identity absent")?;
    if scene_after_clear(source, to)? != Some(scene) {
        return Err("campaign interlude request differs from source boundary".into());
    }
    request(
        world,
        Purpose::CampaignClear {
            source_index: source,
        },
        scene,
        target,
        carry,
    )
}
fn initial_frame(
    assets: &CampaignSceneResources,
    settings: &ViewSettings,
) -> Result<cinematic_frame_assembler::PreparedCinematicFrame, String> {
    let name = match assets.scene {
        CampaignScene::Introduction => crate::intro_c1_descriptor::CAMERA_TRACK,
        CampaignScene::Transition(kind) => {
            crate::interstage_descriptors::INTERSTAGE
                .iter()
                .find(|d| d.scene == kind)
                .ok_or("scene camera descriptor absent")?
                .tracks[0]
        }
    };
    let camera = assets
        .resources
        .tracks
        .get(name)
        .ok_or("scene camera track absent")?
        .camera(0, assets.camera_limit)?;
    let (policy, projection) =
        cinematic_frame_assembler::prepare_projection(assets.source_stage_index, 100, settings)?;
    cinematic_frame_assembler::preload_view(camera, policy, projection.viewport)
}
/// 441C60 → 441720 → 4292B0 reads both retained +34 words, including
/// a retired partner. In particular Wing Departure loads the corresponding
/// character texture groups beside its stage and shared prop sheets.
fn scene_players(carry: CampaignState) -> Result<ScenePlayerKinds, String> {
    let entry = StageEntry::Recorded { state: carry };
    let kinds = match entry.pair()? {
        Some((pair, _)) => pair.map(|character| character.index() as i16),
        None => [entry.player()?.index() as i16, -1],
    };
    ScenePlayerKinds::new(kinds)
}
fn request(
    world: &mut World,
    purpose: Purpose,
    scene: CampaignScene,
    target: StageId,
    carry: CampaignState,
) -> Result<(), String> {
    if !world.contains_resource::<CampaignSceneRestoreSupported>() {
        return Err(
            "campaign scene checkpoint support is not enabled; current attempt retained".into(),
        );
    }
    let previous = world.resource::<LoadedStageEntry>().clone();
    let players = scene_players(carry)?;
    let receipts = crate::content_receipts::ContentReceipts::default();
    let source = world.resource::<StageEntrySource>();
    let repository = source.repository().with_read_observer(receipts.observer());
    let exe: Arc<[u8]> = Arc::from(
        world
            .resource::<crate::character_visual::CharacterAssets>()
            .executable(),
    );
    let assets = CampaignSceneResources::load(&repository, &exe, scene, players)?;
    let intro_kinds: Vec<u8> = players.slots().into_iter().filter_map(|k| u8::try_from(k).ok()).collect();
    let actor_assets = if scene == CampaignScene::Introduction {
        Some(IntroActorAssets::prepare(&repository, &exe, &intro_kinds)?)
    } else {
        None
    };
    //Modern NewGame explicitly starts a fresh actor baseline. It does not claim
    //to preserve the original front-end's animated cursor/root/color history.
    let intro = actor_assets.as_ref().map(|banks| {
        (
            intro_kinds.into_iter().map(|kind| IntroActorSeed {
                kind,
                y: 0,
                heading: 0,
                root_word: 0,
                color: [0; 3],
                animation: ActorAnimationState {
                    slot: 0x45,
                    next_frame: -1,
                    roots: [0; 3],
                    events: 0,
                    field_20: 0,
                    field_52: 0,
                    field_54: 0,
                },
            }).collect(),
            banks,
        )
    });
    let run = world.resource::<crate::stage_flow::StageRun>();
    let shake = CinematicShake {
        horizontal: 0,
        secondary: run.prop_shake,
    }; //441C60 clearsC6D2AC before441720.
    let heading = world
        .resource::<crate::camera_heading::CameraHeading>()
        .pose()
        .yaw;
    let prepared = CampaignSceneState::prepare(
        &exe,
        &assets,
        world.resource::<CombatDirector>().rng_state(),
        heading,
        crate::game::scene_clock::current(world)?,
        shake,
        intro,
    )?;
    let settings = crate::finale_host::settings(world)?;
    let offsets = world
        .resource::<RenderOffsets>()
        .prepare_catalog(&assets.resources.models)?;
    let frame = initial_frame(&assets, &settings)?;
    let graphics = PreparedNativeBackend::prepare_campaign_for_entry(
        world,
        &repository,
        &exe,
        &assets,
        &frame,
        bevy::camera::visibility::RenderLayers::layer(63),
        world
            .resource::<crate::game_audio::GameAudio>()
            .playback_policy(),
        GamePhase::Cinematic,
    )?;
    let actor_graphics = actor_assets
        .as_ref()
        .map(|a| PreparedCinematicActors::prepare(&assets, a))
        .transpose()?;
    if let Some(plan) = &actor_graphics {
        plan.preflight_install(world)?;
    }
    let player0_xz = if let Some(actors) = prepared.state.intro_actors.as_ref() {
        let actor = actors
            .players
            .first()
            .ok_or("intro canonical selected player absent")?;
        [actor.position[0], actor.position[2]]
    } else {
        let actor = world
            .iter_entities()
            .find(|e| e.contains::<crate::game::Player>()
                && e.get::<crate::game::ActorSlot>() == Some(&crate::game::ActorSlot(0)))
            .and_then(|e| e.get::<crate::game::Body>())
            .ok_or("interlude canonical player body absent")?;
        [actor.source_position.x, actor.source_position.z]
    };
    let held = crate::finale_host::held(world);
    //Read-only admission is complete before accepting/cancelling older intent.
    let old_campaign = admit_cancel(world)?;
    let old_finale = crate::finale_host::admit_cancel_accepted_transition(world)?;
    old_finale.publish(world);
    old_campaign.publish(world);
    crate::stage_entry::cancel_pending_entry(world);
    world.insert_resource(CampaignSceneHost {
        purpose,
        target,
        carry,
        previous,
        phase: HostPhase::Prepared,
        assets,
        actor_assets,
        session: None,
        view: NativeViewState::default(),
        prepared: Some(PreparedActivation {
            state: prepared,
            graphics,
            actors: actor_graphics,
            offsets,
        }),
        settings,
        context: RenderContext {
            stage_progress: 2,
            matrix_mode: 0,
            player0_xz,
        },
        exe,
        repository,
        receipts,
        last_held: held,
        wait_for_release: held != 0,
        error: None,
        publication: None,
        handoff_release: None,
    });
    world
        .resource_mut::<NextState<GamePhase>>()
        .set(GamePhase::Cinematic);
    event(
        world,
        "campaign_scene_accepted",
        &format!("purpose={purpose:?} scene={scene:?}"),
    );
    let track = world.resource::<CampaignSceneHost>().assets.music;
    event(
        world,
        "campaign_scene_cd_music_unavailable",
        &format!("source442BB0 track={track}; SAMPS11 effects bank prepared, no CD transport"),
    );
    Ok(())
}
fn fail(world: &mut World, host: &mut CampaignSceneHost, error: String) {
    event(world, "campaign_scene_error", &error);
    error!("campaign scene stopped: {error}");
    host.error = Some(error);
}
fn activate(world: &mut World) {
    if world
        .get_resource::<State<GamePhase>>()
        .is_none_or(|p| *p.get() != GamePhase::Cinematic)
    {
        return;
    }
    let Some(mut host) = world.remove_resource::<CampaignSceneHost>() else {
        return;
    };
    if host.phase == HostPhase::Prepared && host.error.is_none() {
        let result = (|| {
            let pending = host
                .prepared
                .take()
                .ok_or("campaign activation plan absent")?;
            let old_items = world.resource::<WorldItems>().clone();
            let old_effects = world.resource::<WorldEffects>().clone();
            let old_sounds = world.resource::<SoundCueQueue>().clone();
            let old_combat = world.resource::<CombatDirector>().save_state();
            let old_offsets = world.resource::<RenderOffsets>().clone();
            world
                .resource_mut::<CombatDirector>()
                .commit_map_rng(pending.state.post_load_rng);
            world.insert_resource(pending.offsets);
            let result = crate::finale_host::with_pools(world, |world, pools| {
                let offsets = world.resource::<RenderOffsets>().clone();
                let mut backend = CampaignBevyBackend {
                    base: BevyBackend {
                        world,
                        view: &mut host.view,
                        prepared: Some(pending.graphics),
                    },
                    prepared_actors: pending.actors,
                };
                CampaignSession::begin(
                    &host.exe,
                    &host.assets,
                    host.actor_assets.as_ref(),
                    pending.state,
                    pools,
                    &offsets,
                    &host.settings,
                    host.context,
                    &mut backend,
                )
            });
            match result {
                Ok(session) => {
                    host.session = Some(session);
                    host.phase = HostPhase::Playing;
                    world
                        .resource_mut::<CombatDirector>()
                        .reset_source_controller_clock();
                    Ok(())
                }
                Err(error) => {
                    world.insert_resource(old_items);
                    world.insert_resource(old_effects);
                    world.insert_resource(old_sounds);
                    world
                        .resource_mut::<CombatDirector>()
                        .load_state(old_combat);
                    world.insert_resource(old_offsets);
                    Err(error)
                }
            }
        })();
        if let Err(error) = result {
            fail(world, &mut host, error);
        }
    }
    world.insert_resource(host);
}
fn paused(world: &World) -> bool {
    world
        .get_resource::<crate::modern_menu::MenuState>()
        .is_some_and(|m| m.capture)
}
fn advance(world: &mut World) {
    if !active(world)
        || paused(world)
        || world
            .get_resource::<State<GamePhase>>()
            .is_none_or(|p| *p.get() != GamePhase::Cinematic)
    {
        return;
    }
    let mut host = world.remove_resource::<CampaignSceneHost>().unwrap();
    if host.phase == HostPhase::Playing && host.error.is_none() && host.view.finish.is_none() {
        let held = crate::finale_host::held(world);
        if host.wait_for_release && held == 0 {
            host.wait_for_release = false;
        }
        let skip = !host.wait_for_release && held != 0;
        if held != host.last_held {
            let tick = host.session.as_ref().map_or(0, |s| s.playback.next_tick());
            event(
                world,
                "campaign_scene_input",
                &format!(
                    "source_tick={tick} held={held:#x} wait_for_release={} skip={skip}",
                    host.wait_for_release
                ),
            );
        }
        host.last_held = held;
        let result = crate::finale_host::with_pools(world, |world, pools| {
            let offsets = world.resource::<RenderOffsets>().clone();
            let mut backend = CampaignBevyBackend {
                base: BevyBackend {
                    world,
                    view: &mut host.view,
                    prepared: None,
                },
                prepared_actors: None,
            };
            host.session
                .as_mut()
                .ok_or("campaign session absent")?
                .advance(
                    &host.exe,
                    &host.assets,
                    host.actor_assets.as_ref(),
                    pools,
                    &offsets,
                    &host.settings,
                    host.context,
                    CapturedInput {
                        skip_requested: skip,
                    },
                    &mut backend,
                )
                .map(|_| ())
        });
        if let Err(error) = result {
            fail(world, &mut host, error);
        }
    }
    //One logical tick per FixedUpdate; FrameCount is only a presentation receipt.
    world.insert_resource(host);
}
fn handoff(world: &mut World) {
    if paused(world) {
        return;
    }
    let Some(mut host) = world.remove_resource::<CampaignSceneHost>() else {
        return;
    };
    if host.error.is_none() {
        let result = (|| {
            if host.phase == HostPhase::AwaitStagePublished {
                let mut published = false;
                let mut cancelled = false;
                if let Some(cursor) = &mut host.publication {
                    for event in cursor.read(world.resource::<Messages<StageEntryLifecycle>>()) {
                        match event {
                            StageEntryLifecycle::Published { target, recipe }
                                if target == &host.target
                                    && *recipe == StageEntry::Recorded { state: host.carry } =>
                            {
                                published = true
                            }
                            StageEntryLifecycle::Cancelled { target, recipe }
                                if target == &host.target
                                    && *recipe == StageEntry::Recorded { state: host.carry } =>
                            {
                                cancelled = true
                            }
                            _ => {}
                        }
                    }
                }
                if cancelled {
                    if let Some(release) = host.handoff_release.take() {
                        release.publish(world, &mut host.view);
                    }
                    return Ok(true);
                }
                if published {
                    // Incoming audio already belongs to the accepted target. Never
                    // publish an empty cinematic bank at this boundary.
                    host.handoff_release.take().expect("accepted campaign handoff release")
                        .publish(world, &mut host.view);
                    event(world, "campaign_scene_stage_entered", host.target.as_str());
                    return Ok(true);
                }
                return Ok(false);
            }
            if host.phase != HostPhase::Playing {
                return Ok(false);
            }
            let Some(finish) = host.view.finish else {
                return Ok(false);
            };
            let elapsed = world
                .resource::<FrameCount>()
                .0
                .wrapping_sub(finish.requested_frame);
            if elapsed == 0 || elapsed >= 0x80000000 {
                return Ok(false);
            }
            //Do not recapture cinematic avatars as fighters: only proven shared outputs.
            host.carry.source_rng = Some(world.resource::<CombatDirector>().rng_state());
            if let (Some(carry), Some(session)) = (&mut host.carry.subway, &host.session) {
                carry.countdown = session.scene.event_cooldown;
            }
            let prepared = crate::stage_entry::prepare_target_entry(
                world,
                host.target.clone(),
                StageEntry::Recorded { state: host.carry },
            )?;
            let release = host.view.admit_campaign_handoff(world)?;
            //Host is borrowed out; accepted stage replacement cannot cancel itself.
            //If acceptance rejects, old scene view is still intact. Release is infallible.
            match host.purpose {
                Purpose::NewCampaign => {
                    crate::stage_entry::accept_prepared_target(world, prepared)?
                }
                Purpose::CampaignClear { .. } => {
                    crate::campaign_transition::accept_prepared_stage(world, prepared)?
                }
            }
            // Keep the final cinematic frame through the next StateTransition.
            // Releasing now would expose the OLD camera/world for one extraction.
            host.handoff_release = Some(release);
            host.publication = Some(
                world
                    .resource::<Messages<StageEntryLifecycle>>()
                    .get_cursor_current(),
            );
            host.phase = HostPhase::AwaitStagePublished;
            Ok(false)
        })();
        match result {
            Ok(true) => return,
            Ok(false) => {}
            Err(error) => fail(world, &mut host, error),
        }
    }
    world.insert_resource(host);
}
pub(crate) struct AdmittedCampaignCancellation {
    release: Option<AdmittedNativeRelease>,
    world: bevy::ecs::world::WorldId,
}
pub(crate) fn admit_cancel(world: &World) -> Result<AdmittedCampaignCancellation, String> {
    let release = world
        .get_resource::<CampaignSceneHost>()
        .filter(|h| h.view.camera.is_some() && h.phase != HostPhase::AwaitStagePublished)
        .map(|h| h.view.admit_release(world))
        .transpose()?;
    Ok(AdmittedCampaignCancellation {
        release,
        world: world.id(),
    })
}
impl AdmittedCampaignCancellation {
    pub(crate) fn publish(self, world: &mut World) {
        debug_assert_eq!(self.world, world.id());
        if let Some(mut host) = world.remove_resource::<CampaignSceneHost>() {
            if let Some(release) = self.release.or_else(|| host.handoff_release.take()) {
                release.publish(world, &mut host.view)
            }
            event(world, "campaign_scene_cancel", "accepted replacement");
        }
    }
}
pub(crate) fn cancel_accepted_transition(world: &mut World) -> Result<(), String> {
    admit_cancel(world)?.publish(world);
    Ok(())
}
pub(crate) fn diagnostic_state(world: &World) -> serde_json::Value {
    world.get_resource::<CampaignSceneHost>().map_or(serde_json::Value::Null,|h|serde_json::json!({
  "purpose":format!("{:?}",h.purpose),"scene":format!("{:?}",h.assets.scene),"phase":format!("{:?}",h.phase),
  "target":h.target.as_str(),"source_tick":h.session.as_ref().map(|s|s.playback.next_tick()),
  "last_held":h.last_held,"wait_for_release":h.wait_for_release,"finish_pending":h.view.finish.is_some(),"error":h.error
 }))
}


///Incoming checkpoint's ONE audio bank owns retirement; this retires projections only.
pub(crate) fn admit_cancel_projections_for_checkpoint(world:&World)->Result<AdmittedCampaignCancellation,String>{
 let release=world.get_resource::<CampaignSceneHost>().filter(|h|h.view.camera.is_some()).map(|h|h.view.admit_projection_release(world)).transpose()?;
 Ok(AdmittedCampaignCancellation{release,world:world.id()})
}
#[path="campaign_scene_host_checkpoint.rs"]mod checkpoint;

pub(crate) use checkpoint::{Snapshot,PreparedRestore,AdmittedRestore,CampaignCheckpointFinalizerInstalled,capture_checkpoint,prepare_restore,checkpoint_capture_ready};




