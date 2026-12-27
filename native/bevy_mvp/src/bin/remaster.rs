//! Native Rust/Bevy host for the original Fighting Force PC assets.
//! With no arguments, discover adjacent assets and wait at the main menu.
//! Developer use: remaster /path/to/Fighting_Force [--mod /path/to/mod] [--play]
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

#[path="../remaster/session_log.rs"]
mod session_log;
#[path="../remaster/recording.rs"]
mod recording;
#[path = "../remaster/screen_player.rs"]
mod screen_player;
#[path="../remaster/game_installation.rs"]
mod game_installation;
#[path="../remaster/player_content.rs"]
mod player_content;
#[path="../remaster/player_motion.rs"]
mod player_motion;
#[path="../remaster/player_configuration.rs"]
mod player_configuration;
#[path="../remaster/player_contact_grace.rs"]
mod player_contact_grace;
#[path = "../remaster/camera_heading.rs"]
mod camera_heading;
#[path = "../remaster/thrown_tire_fixture.rs"]
mod thrown_tire_fixture;
#[path = "../remaster/campaign_route.rs"]
mod campaign_route;
#[path = "../remaster/script_gate_runtime.rs"]
mod script_gate_runtime;
#[path = "../remaster/car_breakout.rs"]
mod car_breakout;
#[path = "../remaster/bike_motion.rs"]
mod bike_motion;
#[path = "../remaster/character_pose.rs"]
mod character_pose;
#[path = "../remaster/character_visual.rs"]
mod character_visual;
#[path = "../remaster/dedicated_actor_motion.rs"]
mod dedicated_actor_motion;
#[path = "../remaster/source_action_playback.rs"]
mod source_action_playback;
#[path = "../remaster/vulkan_close_attack.rs"]
mod vulkan_close_attack;
#[path = "../remaster/vulkan_planning.rs"]
mod vulkan_planning;
#[path = "../remaster/vulkan_contact.rs"]
mod vulkan_contact;
#[path = "../remaster/vulkan_charge.rs"]
mod vulkan_charge;
#[path = "../remaster/vulkan_defense.rs"]
mod vulkan_defense;
#[path = "../remaster/vulkan_runtime.rs"]
mod vulkan_runtime;
#[path = "../remaster/vulkan_audio.rs"]
mod vulkan_audio;
#[path = "../remaster/content.rs"]
mod content;
#[path = "../remaster/damage.rs"]
mod damage;
#[path = "../remaster/dev_input.rs"]
mod dev_input;
#[path = "../remaster/enemy_claims.rs"]
mod enemy_claims;
#[path = "../remaster/enemy_combat.rs"]
mod enemy_combat;
#[path = "../remaster/enemy_held_combat.rs"]
mod enemy_held_combat;
#[path = "../remaster/enemy_defense.rs"]
mod enemy_defense;
#[path = "../remaster/enemy_life.rs"]
mod enemy_life;
#[path = "../remaster/enemy_navigation.rs"]
mod enemy_navigation;
#[path = "../remaster/enemy_reaction.rs"]
mod enemy_reaction;
#[path = "../remaster/enemy_steering.rs"]
mod enemy_steering;
#[path = "../remaster/fighter_separation.rs"]
mod fighter_separation;
#[path = "../remaster/game.rs"]
mod game;
#[path = "../user_storage.rs"]
mod user_storage;
#[path = "../high_score_store.rs"]
mod high_score_store;
#[path = "../score_present.rs"]
mod score_present;
#[path = "../remaster/post_game_flow.rs"]
mod post_game_flow;
#[path = "../remaster/post_game_host.rs"]
mod post_game_host;
#[path = "../remaster/post_game_visual.rs"]
mod post_game_visual;
#[path = "../remaster/game_audio.rs"]
mod game_audio;
#[path = "../remaster/hit_reaction.rs"]
mod hit_reaction;
#[path = "../remaster/impact_effects.rs"]
mod impact_effects;
#[path = "../remaster/impact_visual.rs"]
mod impact_visual;
#[path = "../remaster/actor_contact_history.rs"]
mod actor_contact_history;
#[path = "../remaster/actor_swing_marker.rs"]
mod actor_swing_marker;



#[path = "../remaster/retained_skeleton_cache.rs"]
mod retained_skeleton_cache;
#[path = "../remaster/actor_elevation.rs"]
mod actor_elevation;
#[path = "../remaster/reaction_progress.rs"]
mod reaction_progress;

#[path = "../remaster/cryo_chamber_host.rs"]
mod cryo_chamber_host;
#[path = "../remaster/cinematic_track.rs"]
mod cinematic_track;
#[path="../remaster/cinematic_resource_loader.rs"]
mod cinematic_resource_loader;
#[path = "../remaster/campaign_scene_host.rs"]
mod campaign_scene_host;
#[path = "../remaster/cinematic_callback_closure.rs"]
mod cinematic_callback_closure;
#[path = "../remaster/cinematic_row_snapshot.rs"]
mod cinematic_row_snapshot;
#[path = "../remaster/campaign_scene_asset_digest.rs"]
mod campaign_scene_asset_digest;
#[path = "../remaster/campaign_scene_snapshot.rs"]
mod campaign_scene_snapshot;
#[path = "../remaster/campaign_session_snapshot.rs"]
mod campaign_session_snapshot;
#[path = "../remaster/campaign_bevy_backend.rs"]
mod campaign_bevy_backend;
#[path = "../remaster/cinematic_actor_visual.rs"]
mod cinematic_actor_visual;
#[path = "../remaster/campaign_scene_runtime.rs"]
mod campaign_scene_runtime;
#[path = "../remaster/campaign_scene_draw_bindings.rs"]
mod campaign_scene_draw_bindings;
#[path = "../remaster/campaign_scene_draw_copy.rs"]
mod campaign_scene_draw_copy;
#[path = "../remaster/cinematic_actor_composition.rs"]
mod cinematic_actor_composition;

#[path = "../remaster/campaign_scene_state.rs"]
mod campaign_scene_state;
#[path = "../remaster/cinematic_render_resources.rs"]
mod cinematic_render_resources;
#[path = "../remaster/intro_c1_descriptor.rs"]
mod intro_c1_descriptor;
#[path = "../remaster/cinematic_scene_world.rs"]
mod cinematic_scene_world;
#[path = "../remaster/intro_c1_actor_assets.rs"]
mod intro_c1_actor_assets;
#[path = "../remaster/intro_c1_actors.rs"]
mod intro_c1_actors;
#[path = "../remaster/interstage_descriptors.rs"]
mod interstage_descriptors;
#[path = "../remaster/interstage_timeline.rs"]
mod interstage_timeline;
#[path = "../remaster/campaign_scene_assets.rs"]
mod campaign_scene_assets;
#[path = "../remaster/cinematic_assets.rs"]
mod cinematic_assets;
#[path="../remaster/cinematic_visual.rs"]
mod cinematic_visual;
#[path="../remaster/cinematic_frame_composition.rs"]
mod cinematic_frame_composition;
#[path = "../remaster/cinematic_environment.rs"]
mod cinematic_environment;
#[path = "../remaster/cinematic_projection.rs"]
mod cinematic_projection;
#[path = "../remaster/cinematic_render_policy.rs"]
mod cinematic_render_policy;
#[path = "../remaster/cinematic_viewport.rs"]
mod cinematic_viewport;
#[path = "../remaster/cinematic_frame_assembler.rs"]
mod cinematic_frame_assembler;
#[path = "../remaster/cinematic_island_world.rs"]
mod cinematic_island_world;
#[path = "../remaster/cinematic_scene_state.rs"]
mod cinematic_scene_state;
#[path = "../remaster/cinematic_pools.rs"]
mod cinematic_pools;
#[path = "../remaster/cinematic_render_offsets.rs"]
mod cinematic_render_offsets;
#[path = "../remaster/cinematic_effect_mesh.rs"]
mod cinematic_effect_mesh;
#[path = "../remaster/cinematic_pool_draws.rs"]
mod cinematic_pool_draws;
#[path = "../remaster/cinematic_sprite_visual.rs"]
mod cinematic_sprite_visual;
#[path = "../remaster/cinematic_runtime.rs"]
mod cinematic_runtime;
#[path = "../remaster/cinematic_session_snapshot.rs"]
mod cinematic_session_snapshot;
#[path = "../remaster/cinematic_native_backend.rs"]
mod cinematic_native_backend;
#[path = "../remaster/finale_host.rs"]
mod finale_host;
#[path = "../remaster/cinematic_view_isolation.rs"]
mod cinematic_view_isolation;
#[path = "../remaster/source_camera_projection.rs"]
mod source_camera_projection;
#[path = "../remaster/newspaper_presentation.rs"]
mod newspaper_presentation;
#[path = "../remaster/newspaper.rs"]
mod newspaper;
#[path="../remaster/cinematic_playback_order.rs"]
mod cinematic_playback_order;
#[path = "../remaster/prison_timeline.rs"]
mod prison_timeline;
#[path = "../remaster/island_timeline.rs"]
mod island_timeline;
#[path = "../remaster/island_pool_effects.rs"]
mod island_pool_effects;
#[path = "../remaster/finale_flow.rs"]
mod finale_flow;
#[path = "../remaster/stage72_motion.rs"]
mod stage72_motion;
#[path = "../remaster/stage66_crossing.rs"]
mod stage66_crossing;
#[path = "../remaster/jet_ground_movement.rs"]
mod jet_ground_movement;
#[path = "../remaster/jet_ribbon_visual.rs"]
mod jet_ribbon_visual;
#[path = "../remaster/effect_visual.rs"]
mod effect_visual;
#[path = "../remaster/casing_visual.rs"]
mod casing_visual;
#[path = "../remaster/line_effect_visual.rs"]
mod line_effect_visual;
#[path = "../remaster/jeep_impact.rs"]
mod jeep_impact;
#[path = "../remaster/motion_math.rs"]
mod motion_math;
#[path = "../remaster/modern_controls.rs"]
mod modern_controls;
#[path = "../remaster/modern_texture_atlas.rs"]
mod modern_texture_atlas;
#[path = "../remaster/object_contact.rs"]
mod object_contact;
#[path = "../remaster/player_heading.rs"]
mod player_heading;
#[path = "../remaster/player_jump.rs"]
mod player_jump;
#[path = "../remaster/player_life.rs"]
mod player_life;
#[path = "../remaster/player_proximity.rs"]
mod player_proximity;
#[path = "../remaster/presentation.rs"]
mod presentation;
#[path = "../remaster/terrain_binding.rs"]
mod terrain_binding;
#[path = "../remaster/remaster_rendering.rs"]
mod remaster_rendering;
#[path = "../remaster/afterglow.rs"]
mod afterglow;
#[path = "../remaster/restir_lighting.rs"]
mod restir_lighting;
#[path = "../remaster/sky_visual.rs"]
mod sky_visual;
#[path = "../remaster/source_hud.rs"]
mod source_hud;
#[path = "../remaster/stage_flow.rs"]
mod stage_flow;
#[path = "../remaster/stage_encounter_content.rs"]
mod stage_encounter_content;
#[path = "../remaster/stage_scene_visual.rs"]
mod stage_scene_visual;
#[path = "../remaster/stage12_blueprint.rs"]
mod stage12_blueprint;
#[path = "../remaster/stage13_hall.rs"]
mod stage13_hall;
#[path = "../remaster/stage13_drop.rs"]
mod stage13_drop;
#[path = "../remaster/stage13_blueprint.rs"]
mod stage13_blueprint;
#[path = "../remaster/stage14_blueprint.rs"]
mod stage14_blueprint;
#[path = "../remaster/stage15_blueprint.rs"]
mod stage15_blueprint;
#[path = "../remaster/stage21_blueprint.rs"]
mod stage21_blueprint;
#[path = "../remaster/stage22_blueprint.rs"]
mod stage22_blueprint;
#[path = "../remaster/scripted_stage_blueprint.rs"]
mod scripted_stage_blueprint;
#[path = "../remaster/stage21_object_host.rs"]
mod stage21_object_host;
#[path = "../remaster/stage41_host.rs"]
mod stage41_host;
#[path = "../remaster/vehicle_actor_contact.rs"]
mod vehicle_actor_contact;
#[path = "../remaster/stage_visual.rs"]
mod stage_visual;
#[path = "../remaster/stage_render_binding.rs"]
mod stage_render_binding;
#[path = "../remaster/frame_metrics.rs"]
mod frame_metrics;
#[path = "../remaster/telemetry.rs"]
mod telemetry;
#[path = "../remaster/traffic_motion.rs"]
mod traffic_motion;
#[path = "../remaster/scripted_object_runtime.rs"]
mod scripted_object_runtime;
#[path = "../remaster/vehicle_motion.rs"]
mod vehicle_motion;
#[path = "../remaster/world_collision.rs"]
mod world_collision;
#[path = "../stage_catalog.rs"]
mod stage_catalog;
#[path = "../stage_scene_mesh.rs"]
mod stage_scene_mesh;
#[path = "../stage_script.rs"]
mod stage_script;

#[path = "../remaster/user_settings.rs"]
mod user_settings;
#[path = "../remaster/level_entries.rs"]
mod level_entries;
#[path = "../remaster/modern_menu.rs"]
mod modern_menu;
#[path = "../remaster/local_coop.rs"]
mod local_coop;
#[path = "../remaster/player_aim.rs"]
mod player_aim;
#[path = "../remaster/action_trails.rs"]
mod action_trails;
#[path = "../remaster/score_popup.rs"]
mod score_popup;
#[path = "../remaster/player_contacts.rs"]
mod player_contacts;
#[path = "../remaster/backfist.rs"]
mod backfist;
#[path = "../remaster/player_special.rs"]
mod player_special;
#[path = "../remaster/enemy_pickup.rs"]
mod enemy_pickup;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use fighting_force_pc_core::pc_asset_repository::AssetRepository;
use std::{
    env,
    path::PathBuf,
    process::Command,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

/// A completed stage returns to the campaign runner. Each stage gets a fresh
/// Bevy world so its source terrain, scene, materials, and collision all load
/// together through the same path used for a direct start.
#[derive(Resource, Clone)]
struct CampaignHandoff(Arc<Mutex<Option<Result<Option<(stage_catalog::StageId, CampaignState)>, String>>>>);

#[path = "../remaster/content_receipts.rs"]
mod content_receipts;
#[path="../remaster/stage_entry.rs"]
mod stage_entry;

#[path = "../remaster/campaign_state.rs"]
mod campaign_state;
#[path="../remaster/campaign_transition.rs"]
mod campaign_transition;
#[path = "../remaster/entry_weapon_reward.rs"]
mod entry_weapon_reward;
use campaign_state::CampaignState;

fn request_campaign_handoff(world: &mut World) {
    if world.get_resource::<post_game_host::PendingCheckpointRestore>().is_some_and(|c|c.targets(game::GamePhase::Cleared)) { return; }
    if world.contains_resource::<CaptureRequest>() { return; }
    if world.contains_resource::<stage_entry::StageEntrySource>() && world.contains_resource::<stage_entry::LoadedStageEntry>() {
        campaign_transition::request(world);
    } else if !world.contains_resource::<stage_entry::StageEntrySource>() && !world.contains_resource::<stage_entry::LoadedStageEntry>() {
        //Legacy research fixtures without either prepared content owner retain their boundary.
        use bevy::ecs::system::RunSystemOnce;
        if let Err(error)=world.run_system_once(legacy_request_campaign_handoff) { error!("legacy campaign handoff: {error}"); }
    } else {
        error!("campaign transition has an incomplete prepared-content owner pair; retaining Cleared");
        modern_menu::campaign_feedback(world,"Could not enter the next level: content source is incomplete".into(),None);
    }
}
fn legacy_request_campaign_handoff(
    stage: Res<content::StageBlueprint>,
    handoff: Res<CampaignHandoff>,
    characters: Res<character_visual::CharacterAssets>,
    rules: (Res<content::SelectedPlayer>, Res<damage::DamageRules>),
    capture: Option<Res<CaptureRequest>>,
    checkpoint:Option<Res<post_game_host::PendingCheckpointRestore>>,
    lives: Res<player_life::PlayerLives>,
    names: Res<game::ActorNameRegistry>,
    route: Res<campaign_route::CampaignRoute>,
    combat: Res<enemy_combat::CombatDirector>,
    subway: Option<Res<stage41_host::Stage41Host>>,
    carry: Option<Res<stage41_host::SubwayCarry>>,
    run: Res<stage_flow::StageRun>,
    sequence: Option<Res<scripted_object_runtime::SequenceObjects>>,
    player: Query<(&game::Fighter,&crate::player_contact_grace::PlayerContactGrace), With<game::Player>>,
    mut commands: Commands,
) {
    //A restored diagnostic clear is not a new campaign completion/process launch.
    if checkpoint.is_some_and(|checkpoint|checkpoint.targets(game::GamePhase::Cleared)){return;}
    // A bounded diagnostic must capture the cleared stage before the next
    // campaign stage replaces this process. capture_at_tick handles Cleared
    // on the following Update even when its requested tick was not reached.
    if capture.is_some() {
        info!("Stage {} cleared before capture; saving the final frame", stage.stage_id.as_str());
        return;
    }
    let (selected_player, damage) = rules;
    let next = stage.stage_id.next_campaign_stage_with_route(route.source_byte()).and_then(|next| {
        let Some(next) = next else { return Ok(None) };
        let (fighter,grace) = player.single().map_err(|error| format!("campaign player missing: {error}"))?;
        Ok(Some((next, CampaignState { cooperative:None,contact_grace:grace.remaining(),
        entry_weapon_reward: run.pending_entry_weapon_reward(),
            selected_player:selected_player.0.index() as u8,
            difficulty: damage.difficulty(),
            health: fighter.health,
            bonus_tokens: fighter.bonus_tokens,
            lives: lives.get(crate::game::PlayerSlot::FIRST).remaining,
            score: lives.get(crate::game::PlayerSlot::FIRST).score,
            next_life_score: lives.get(crate::game::PlayerSlot::FIRST).next_life_score,
            name_cursors: names.0.cursors(),
            route: route.source_byte(),
            source_rng: Some(combat.rng_state()),
            action_metadata: Some(characters.saved_action_metadata()),
            subway: Some(if let Some(host)=subway.as_ref() {
                host.carry(route.source_byte() as i8)
            } else {
                let mut saved=game::scene_clock::export_from_parts(
                    **carry.as_ref().ok_or("campaign retained globals missing")?,
                    sequence.is_some(), &run, None)?;
                saved.selected_side=route.source_byte() as i8;
                saved
            }),
        })))
    });
    match &next {
        Ok(Some((next_stage, state))) => info!(
            "PC 00441c60 campaign handoff: {} -> {} health={} lives={} score={}",
            stage.stage_id.as_str(), next_stage.as_str(), state.health, state.lives, state.score,
        ),
        Ok(None) => info!("PC 00441c60 campaign completed after {}", stage.stage_id.as_str()),
        Err(reason) => error!("campaign handoff stopped: {reason}"),
    }
    let failed = next.is_err();
    *handoff.0.lock().expect("campaign handoff lock") = Some(next);
    commands.queue(move |world:&mut World|{if failed{world.write_message(AppExit::error());}else{game::save_state::request_quit(world);}});
}

/// Developer state setup uses the same missile pool and callback as a shot.
#[derive(Resource)]
struct MissileFixture {
    spawn: fighting_force_pc_core::pc_missile_spawn::MissileSpawn,
    placed: bool,
}
fn inject_missile_fixture(
    fixture: Option<ResMut<MissileFixture>>,
    run: Res<game::StageRun>,
    mut items: ResMut<game::world_items::WorldItems>,
) {
    let Some(mut fixture) = fixture else { return; };
    if !run.started || fixture.placed { return; }
    let slot = items.spawn_missile(fixture.spawn);
    info!("developer missile fixture: slot={slot:?} source={:?}", fixture.spawn);
    fixture.placed = true;
}

#[derive(Resource)]
struct CaptureRequest {
    tick: u64,
    path: PathBuf,
    requested: bool,
    render_settle_frames: u8,
    target: Option<Handle<Image>>,
    include_ui: bool,
}

/// End the fixed-step batch at the requested tick, before catch-up can
/// advance the simulation past the state whose image we want to inspect.
fn pause_capture_at_tick(
    capture: Option<Res<CaptureRequest>>,
    run: Res<game::StageRun>,
    mut fixed: ResMut<Time<Fixed>>,
    mut time: ResMut<Time<Virtual>>,
) {
    let Some(capture) = capture else { return; };
    if capture.requested || run.ticks < capture.tick { return; }
    time.pause();
    let queued = fixed.overstep();
    fixed.discard_overstep(queued);
}

fn capture_at_tick(
    mut commands: Commands,
    capture: Option<ResMut<CaptureRequest>>,
    run: Res<game::StageRun>,
    phase: Res<State<game::GamePhase>>,
    mut time: ResMut<Time<Virtual>>,
) {
    let Some(mut capture) = capture else {
        return;
    };
    let finished = matches!(
        phase.get(),
        game::GamePhase::Lost | game::GamePhase::Cleared
    );
    if capture.requested || (run.ticks < capture.tick && !finished) {
        return;
    }
    // FixedPostUpdate has stopped simulation at the requested tick. Give
    // mesh/transform extraction two render frames before readback, without
    // advancing gameplay, so freshly changed assets reach the GPU as well.
    time.pause();
    if capture.render_settle_frames < 2 {
        capture.render_settle_frames += 1;
        return;
    }
    capture.requested = true;
    let path = capture.path.clone();
    let context_path = path.with_extension("context.json");
    // Fixed simulation is paused above. Persist its typed diagnostic state
    // at the same command flush that requests the render readback.
    commands.queue(move |world: &mut World| {
        let context = game::save_state::issue_context(world);
        let saved = serde_json::to_vec_pretty(&context)
            .map_err(|error| error.to_string())
            .and_then(|bytes| std::fs::write(&context_path, bytes).map_err(|error| error.to_string()));
        if let Err(error) = saved {
            error!("capture context {}: {error}", context_path.display());
        }
    });
    let screenshot = if capture.include_ui {
        Screenshot::primary_window()
    } else {
        capture.target.clone().map_or_else(Screenshot::primary_window, Screenshot::image)
    };
    commands.spawn(screenshot).observe(
        move |shot: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>,
              hud: Res<presentation::SourceHudImage>,
              ammo: Res<presentation::SourceAmmoImage>,
              game_over: Res<presentation::SourceGameOverImage>,
              lives: Res<player_life::PlayerLives>,
              images: Res<Assets<Image>>| {
            let saved = shot
                .image
                .clone()
                .try_into_dynamic()
                .map_err(|error| error.to_string())
                .and_then(|image| image.save(&path).map_err(|error| error.to_string()));
            let hud_path = path.with_file_name(format!(
                "{}.hud.png",
                path.file_stem().and_then(|stem| stem.to_str()).unwrap_or("capture"),
            ));
            let hud_saved = images.get(&hud.0)
                .ok_or_else(|| "PC HUD capture image is missing".to_owned())
                .and_then(|image| image.clone().try_into_dynamic().map_err(|error| error.to_string()))
                .and_then(|image| image.save(&hud_path).map_err(|error| error.to_string()));
            let ammo_path = path.with_file_name(format!(
                "{}.ammo.png",
                path.file_stem().and_then(|stem| stem.to_str()).unwrap_or("capture"),
            ));
            let ammo_saved = images.get(&ammo.0)
                .ok_or_else(|| "PC ammo capture image is missing".to_owned())
                .and_then(|image| image.clone().try_into_dynamic().map_err(|error| error.to_string()))
                .and_then(|image| image.save(&ammo_path).map_err(|error| error.to_string()));
            let game_over_saved = if lives.get(crate::game::PlayerSlot::FIRST).remaining == 0 && lives.get(crate::game::PlayerSlot::FIRST).is_dying() {
                let overlay_path = path.with_file_name(format!(
                    "{}.game-over.png",
                    path.file_stem().and_then(|stem| stem.to_str()).unwrap_or("capture"),
                ));
                Some((overlay_path.clone(), images.get(&game_over.image)
                    .ok_or_else(|| "PC GAME OVER capture image is missing".to_owned())
                    .and_then(|image| image.clone().try_into_dynamic().map_err(|error| error.to_string()))
                    .and_then(|image| image.save(&overlay_path).map_err(|error| error.to_string()))))
            } else { None };
            match saved {
                Ok(()) => {
                    println!("Bevy frame saved: {}", path.display());
                    match (hud_saved, ammo_saved, game_over_saved) {
                        (Ok(()), Ok(()), None | Some((_, Ok(())))) => {
                            println!("Bevy HUD saved: {}", hud_path.display());
                            println!("Bevy ammo saved: {}", ammo_path.display());
                            exit.write(AppExit::Success);
                        }
                        (Err(error), _, _) | (_, Err(error), _) | (_, _, Some((_, Err(error)))) => {
                            error!("HUD capture failed: {error}");
                            exit.write(AppExit::error());
                        }
                    }
                }
                Err(error) => {
                    error!("capture failed: {error}");
                    exit.write(AppExit::error());
                }
            }
        },
    );
}

pub(crate) fn native_stage_admitted(stage: &stage_catalog::StageId) -> bool {
    stage_entry::native_stage_admitted(stage)
}



/// Optional developer fixture: allocate one original score sprite without awarding points.
#[derive(Resource)]
struct ScorePopupFixture { model: i32, placed: bool }
fn inject_score_popup_fixture(
    fixture: Option<ResMut<ScorePopupFixture>>, run: Res<game::StageRun>,
    camera: Res<camera_heading::CameraHeading>, mut items: ResMut<game::world_items::WorldItems>,
    player: Query<&game::Body, With<game::Player>>,
) {
    let Some(mut fixture) = fixture else { return; };
    if fixture.placed || !run.started || run.ticks < 8 { return; }
    let Ok(body) = player.single() else { return; };
    items.spawn_score_popup(fixture.model, [body.source_position.x, -192 << 16, body.source_position.z], camera.current);
    fixture.placed = true;
}

fn fixture_source_fixed(raw: String) -> Result<i32, String> {
    let metres = raw.parse::<f64>()
        .map_err(|_| format!("invalid fixture coordinate {raw}"))?;
    let fixed = (metres * 16_777_216.0).round();
    if !fixed.is_finite() || fixed < i32::MIN as f64 || fixed > i32::MAX as f64 {
        return Err(format!("fixture coordinate outside source range: {raw}"));
    }
    Ok(fixed as i32)
}

#[derive(Resource)]
struct NativeSessionLog(session_log::SessionWriter);

fn native_session_log_layer(app: &mut App) -> Option<bevy::log::BoxedLayer> {
    let writer = app.world().get_resource::<NativeSessionLog>()?.0.clone();
    Some(Box::new(bevy::log::tracing_subscriber::fmt::layer()
        .with_ansi(false).with_writer(move || writer.clone())))
}

fn main() -> Result<(), String> {
    let result = run_remaster();
    // Explorer and desktop stage changes have no terminal for startup errors.
    // Automated runs return errors to the harness without a desktop dialog.
    #[cfg(windows)]
    if let Err(message) = &result
        && env::var_os("DEVPC").is_none()
        && !env::args_os().any(|s| s == "--screen-player" || s == "--menu-rehearsal" || s == "--held-inspection")
        && (env::args_os().len() == 1
            || env::args_os().any(|s| s == "--play")
            || (env::args_os().len() == 2 && env::args_os().nth(1)
                .is_some_and(|s| !s.to_string_lossy().starts_with('-'))))
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
        let detail: Vec<u16> = message.encode_utf16().chain([0]).collect();
        let title = windows_sys::w!("Fighting Force — Afterglow");
        // SAFETY: Both strings are terminated and live throughout this synchronous call.
        unsafe { MessageBoxW(std::ptr::null_mut(), detail.as_ptr(), title, MB_ICONERROR | MB_OK) };
    }
    result
}

fn run_remaster() -> Result<(), String> {
    let screen = screen_player::Options::parse(env::args_os().skip(1))?;
    let mut args = env::args().skip(1).peekable();
    let desktop_launch = args.peek().is_none();
    let explicit_game_root = match args.peek() {
        Some(argument) if !argument.starts_with('-') => args.next().map(PathBuf::from),
        _ => None,
    };
    let mut mods = Vec::new();
    let mut play = desktop_launch;
    let mut post_game_preview = None;
    let mut restir = false;
    let mut modern_raster = false;
    let mut afterglow = false;
    let mut original_textures = false;
    let mut ground_relief = false;
    let mut original_grade = false;
    let mut modern_controls_enabled = false;
    let mut dev_wave = None;
    let mut dev_position = None;
    let mut ground_item_position = None;
    let mut dev_heading = None;
    let mut arm_gate = false;
    let mut god_mode = false;
    let mut developer_stage = false;
    let mut armed_grab_probe = false;
    let mut enemy_grab_fixture = false;
    let mut enemy_pistol_lane_fixture = false;
    let mut enemy_weapon_fixture = None;
    let mut enemy_pickup_fixture = false;
    let mut thrown_tire_fixture = false;
    let mut score_popup_fixture = None;
    let mut autoplay = false;
    let mut give_item_model = None;
    let mut give_item_left = false;
    let mut give_item_on_ground = false;
    let mut give_item_uses = None;
    let mut spawn_probe_item = false;
    let mut defeat_enemies_at = None;
    let mut defeat_enemies_from = None;
    let mut lives = None;
    let mut defeat_player_at = None;
    let mut inspect_motion_ticks = Vec::new();
    let mut trace_path = None;
    let mut input_script = None;
    let mut fast_replay = None;
    let mut checkpoint_smoke = None;
    let mut blast_fixture = None;
    let mut explosion_fixture = None;
    let mut missile_fixture = None;
    let mut capture = None;
    let mut verify_audio_output = false;
    let mut capture_window = false;
    let mut validate_stage = false;
    let mut asset_probe = None;
    let mut character_probe = None;
    let mut encounter_probe = None;
    let mut scene_probe = None;
    let mut initial_world_probe = None;
    let mut selected_stage = stage_catalog::StageId::parse("11")?;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                println!("Fighting Force native remaster\n\
Usage: remaster [GAME_DIRECTORY] [--play] [--stage ID] [--modern-raster | --afterglow] [--mod DIRECTORY]\n\
Afterglow accepts --original-textures for PC artwork, --original-grade for 0 EV and --ground-relief for displaced paving.\n\n\
With no arguments, finds the original PC files and waits at the main menu.\n\
Put the executable beside FFORCE.EXE and the WADS folder, or supply GAME_DIRECTORY.\n\
FF_GAME_ROOT can also select the original game directory.\n\
An explicit game directory keeps the existing developer inspection mode unless --play is supplied.");
                return Ok(());
            }
            "--mod" => mods.push(PathBuf::from(args.next().ok_or("--mod needs a directory")?)),
            "--play" => play = true,
            "--screen-player" => {
                args.next();
                play = true;
            }
            "--menu-rehearsal" | "--held-inspection" => play = true,
            "--record-frames" | "--label-frames" | "--retina" | "--coop-rehearsal" => {}
            "--post-game-preview" => {
                post_game_preview = Some(args.next().ok_or("--post-game-preview needs a score")?
                    .parse::<u32>().map_err(|_| "invalid post-game preview score")?);
            }
            "--developer-stage" => {
                selected_stage = stage_catalog::StageId::parse(
                    &args.next().ok_or("--developer-stage needs a numbered stage")?,
                )?;
                developer_stage = true;
                play = true;
            }
            "--stage" => {
                selected_stage = stage_catalog::StageId::parse(
                    &args.next().ok_or("--stage needs a numbered stage")?,
                )?;
                play = true;
            }
            "--asset-probe" => {
                asset_probe = Some(stage_catalog::StageId::parse(
                    &args.next().ok_or("--asset-probe needs a numbered stage")?,
                )?);
            }
            "--character-probe" => {
                character_probe = Some(stage_catalog::StageId::parse(
                    &args.next().ok_or("--character-probe needs a numbered stage")?,
                )?);
            }
            "--encounter-probe" => {
                let stage = stage_catalog::StageId::parse(
                    &args.next().ok_or("--encounter-probe needs a numbered stage and zero-based event index")?,
                )?;
                let index = args.next().ok_or("--encounter-probe needs an event index")?
                    .parse::<usize>().map_err(|_| "invalid encounter index")?;
                encounter_probe = Some((stage, index));
            }
            "--initial-world-probe" => {
                let stage = stage_catalog::StageId::parse(
                    &args.next().ok_or("--initial-world-probe needs stage and incoming RNG")?)?;
                let raw = args.next().ok_or("--initial-world-probe needs incoming RNG")?;
                let seed = if let Some(hex) = raw.strip_prefix("0x") {
                    u32::from_str_radix(hex,16).map_err(|e|e.to_string())?
                } else { raw.parse::<u32>().map_err(|e|e.to_string())? };
                initial_world_probe = Some((stage, seed));
            }
            "--scene-probe" => {
                scene_probe = Some(stage_catalog::StageId::parse(
                    &args.next().ok_or("--scene-probe needs a numbered stage")?,
                )?);
            }
            "--restir" => restir = true,
            "--modern-raster" => modern_raster = true,
            "--original-textures" => original_textures = true,
            "--ground-relief" => ground_relief = true,
            "--original-grade" => original_grade = true,
            "--afterglow" => {
                modern_raster = true;
                afterglow = true;
            }
            "--modern-controls" => modern_controls_enabled = true,
            "--probe-armed-grab" => {
                armed_grab_probe = true;
                play = true;
            }
            "--enemy-pickup-fixture" => enemy_pickup_fixture = true,
            "--thrown-tire-fixture" => thrown_tire_fixture = true,
            "--score-popup-fixture" => {
                score_popup_fixture = Some(match args.next().as_deref() {
                    Some("50") => 0x35e, Some("100") => 0x35f, Some("250") => 0x360,
                    _ => return Err("--score-popup-fixture needs 50, 100, or 250".into()),
                });
                play = true;
            }
            "--enemy-weapon-fixture" => {
                enemy_weapon_fixture = Some(match args.next().as_deref() {
                    Some("pistol") => game::enemy_fire::DeveloperWeapon::Pistol,
                    Some("empty-left") => game::enemy_fire::DeveloperWeapon::EmptyLeft,
                    Some("rocket") => game::enemy_fire::DeveloperWeapon::Rocket,
                    Some("heavy") => game::enemy_fire::DeveloperWeapon::Heavy,
                    Some("combo-box") => game::enemy_fire::DeveloperWeapon::ComboBox,
                    Some("combo-bat") => game::enemy_fire::DeveloperWeapon::ComboBat,
                    _ => return Err("--enemy-weapon-fixture needs pistol, rocket, heavy, empty-left, combo-box or combo-bat".into()),
                });
            }
            "--enemy-pistol-lane-fixture" => {
                enemy_pistol_lane_fixture = true;
            }
            "--enemy-grab-fixture" => {
                enemy_grab_fixture = true;
                play = true;
            }
            "--wave" => {
                let value: usize = args
                    .next()
                    .ok_or("--wave needs a positive encounter number")?
                    .parse()
                    .map_err(|_| "invalid --wave number")?;
                if value == 0 {
                    return Err("--wave must be positive".into());
                }
                dev_wave = Some(value - 1);
                play = true;
            }
            "--spawn-xz" => {
                let x = args
                    .next()
                    .ok_or("--spawn-xz needs X and Z metres")?
                    .parse::<f32>()
                    .map_err(|_| "invalid spawn X")?;
                let z = args
                    .next()
                    .ok_or("--spawn-xz needs X and Z metres")?
                    .parse::<f32>()
                    .map_err(|_| "invalid spawn Z")?;
                dev_position = Some(Vec2::new(x, z));
                play = true;
            }
            "--spawn-item-xz" => {
                let x=args.next().ok_or("--spawn-item-xz needs X and Z metres")?
                    .parse::<f32>().map_err(|_|"invalid item X")?;
                let z=args.next().ok_or("--spawn-item-xz needs X and Z metres")?
                    .parse::<f32>().map_err(|_|"invalid item Z")?;
                if !x.is_finite() || !z.is_finite() {return Err("item position must be finite".into());}
                ground_item_position=Some(Vec2::new(x,z));
            }
            "--heading-index" => {
                let heading = args
                    .next()
                    .ok_or("--heading-index needs 0..2047")?
                    .parse::<u16>()
                    .map_err(|_| "invalid heading index")?;
                if heading > 2047 {
                    return Err("heading index must be 0..2047".into());
                }
                dev_heading = Some(heading);
                play = true;
            }
            "--arm-gate" => {
                arm_gate = true;
                play = true;
            }
            "--god-mode" => {
                god_mode = true;
                play = true;
            }
            "--autoplay" => {
                autoplay = true;
                play = true;
            }
            "--give-pistol" => {
                give_item_on_ground = false;
                spawn_probe_item = true;
                give_item_model = Some(0x1f3);
                play = true;
            }
            "--give-bat" => {
                give_item_on_ground = false;
                spawn_probe_item = true;
                give_item_model = Some(0x1dd);
                play = true;
            }
            "--give-bazooka" => {
                give_item_on_ground = false;
                give_item_model = Some(0x1fa);
                play = true;
            }
            "--give-model" | "--spawn-item" => {
                let value = args.next().ok_or_else(|| format!("{arg} needs a PC model ID"))?;
                let model = if let Some(hex) = value.strip_prefix("0x") {
                    i32::from_str_radix(hex, 16)
                } else {
                    value.parse::<i32>()
                }.map_err(|_| format!("invalid {arg} ID"))?;
                if !(0..=0x2ff).contains(&model) {
                    return Err(format!("{arg} ID must be 0..0x2ff"));
                }
                give_item_model = Some(model);
                give_item_on_ground = arg == "--spawn-item";
                spawn_probe_item = true;
                play = true;
            }
            "--give-uses" => {
                give_item_uses = Some(args.next().ok_or("--give-uses needs a signed item count")?
                    .parse::<i16>().map_err(|_| "invalid --give-uses count")?);
                play = true;
            }
            "--give-left-model" => {
                give_item_on_ground = false;
                let value = args.next().ok_or("--give-left-model needs a PC model ID")?;
                let model = if let Some(hex) = value.strip_prefix("0x") {
                    i32::from_str_radix(hex, 16)
                } else {
                    value.parse::<i32>()
                }.map_err(|_| "invalid --give-left-model ID")?;
                if !matches!(model, 0x1f8 | 0x203) {
                    return Err("--give-left-model currently supports source left-hand models 0x1f8 and 0x203".into());
                }
                give_item_model = Some(model);
                give_item_left = true;
                spawn_probe_item = true;
                play = true;
            }
            "--lives" => {
                let count = args.next().ok_or("--lives needs a count")?
                    .parse::<i32>().map_err(|_| "invalid --lives value")?;
                // Developer route coverage can preserve normal death and
                // respawn behavior across more encounters than two lives.
                if count < 1 {
                    return Err("--lives must be positive".into());
                }
                lives = Some(count);
                play = true;
            }
            "--defeat-player-at" => {
                let tick = args.next().ok_or("--defeat-player-at needs a tick")?
                    .parse::<u64>().map_err(|_| "invalid defeat tick")?;
                if tick == 0 {
                    return Err("defeat tick must be positive".into());
                }
                defeat_player_at = Some(tick);
                play = true;
            }
            "--defeat-enemies-at" => {
                let tick = args
                    .next()
                    .ok_or("--defeat-enemies-at needs a tick")?
                    .parse::<u64>()
                    .map_err(|_| "invalid defeat tick")?;
                if tick == 0 {
                    return Err("defeat tick must be positive".into());
                }
                defeat_enemies_at = Some(tick);
                play = true;
            }
            "--defeat-enemies-from" => {
                let tick = args
                    .next()
                    .ok_or("--defeat-enemies-from needs a tick")?
                    .parse::<u64>()
                    .map_err(|_| "invalid defeat tick")?;
                if tick == 0 {
                    return Err("defeat tick must be positive".into());
                }
                defeat_enemies_from = Some(tick);
                play = true;
            }
            "--trace" => {
                trace_path = Some(PathBuf::from(args.next().ok_or("--trace needs a path")?))
            }
            "--inspect-motion-tick" => {
                let tick = args
                    .next()
                    .ok_or("--inspect-motion-tick needs a fixed tick")?
                    .parse::<u64>()
                    .map_err(|_| "invalid --inspect-motion-tick value")?;
                if tick == 0 {
                    return Err("--inspect-motion-tick must be positive".into());
                }
                inspect_motion_ticks.push(tick);
                play = true;
            }
            "--input-script" => {
                input_script = Some(PathBuf::from(
                    args.next().ok_or("--input-script needs a path")?,
                ));
                play = true;
            }
            "--fast-replay" => {
                let ticks = args
                    .next()
                    .ok_or("--fast-replay needs a fixed ticks-per-frame count")?
                    .parse::<u32>()
                    .map_err(|_| "invalid --fast-replay count")?;
                if !(1..=64).contains(&ticks) {
                    return Err("--fast-replay count must be 1..64".into());
                }
                fast_replay = Some(ticks);
            }
            "--checkpoint-smoke" => {
                let save_at = args.next().ok_or("--checkpoint-smoke needs save and load ticks")?
                    .parse::<u64>().map_err(|_| "invalid checkpoint save tick")?;
                let load_at = args.next().ok_or("--checkpoint-smoke needs save and load ticks")?
                    .parse::<u64>().map_err(|_| "invalid checkpoint load tick")?;
                if save_at == 0 || load_at <= save_at {
                    return Err("checkpoint load tick must follow a positive save tick".into());
                }
                checkpoint_smoke = Some((save_at, load_at));
                play = true;
            }
            "--blast-fixture" => {
                let age = args.next().ok_or("--blast-fixture needs age, X, and Z")?
                    .parse::<i16>().map_err(|_| "invalid BLAST1 age")?;
                if !(0..=15).contains(&age) {
                    return Err("BLAST1 age must be 0..15".into());
                }
                let x = fixture_source_fixed(args.next().ok_or("--blast-fixture needs X")?)?;
                let z = fixture_source_fixed(args.next().ok_or("--blast-fixture needs Z")?)?;
                blast_fixture = Some(stage_visual::BlastFixture {
                    position: [x, 0, z], age, placed: false,
                });
                play = true;
            }
            "--explosion-fixture" => {
                let age = args.next().ok_or("--explosion-fixture needs age, X, and Z")?
                    .parse::<i16>().map_err(|_| "invalid explosion age")?;
                if !(0..=35).contains(&age) {
                    return Err("explosion age must be 0..35".into());
                }
                let x = fixture_source_fixed(args.next().ok_or("--explosion-fixture needs X")?)?;
                let z = fixture_source_fixed(args.next().ok_or("--explosion-fixture needs Z")?)?;
                explosion_fixture = Some(stage_visual::ExplosionFixture {
                    model_id: 0x37c, position: [x, 0, z], age, placed: false,
                });
                play = true;
            }
            "--effect-explosion" => {
                let model = args.next().ok_or("--effect-explosion needs model, age, X, Y, Z")?;
                let model_id = if let Some(hex) = model.strip_prefix("0x") {
                    i32::from_str_radix(hex, 16)
                } else { model.parse::<i32>() }.map_err(|_| "invalid explosion model")?;
                if !matches!(model_id, 0x37c..=0x37e | 0x36f) {
                    return Err("effect model must be 0x36f, 0x37c, 0x37d or 0x37e".into());
                }
                let age = args.next().ok_or("missing explosion age")?
                    .parse::<i16>().map_err(|_| "invalid explosion age")?;
                if !(0..=if model_id==0x36f {3} else {35}).contains(&age) { return Err("effect age outside source lifetime".into()); }
                let x = fixture_source_fixed(args.next().ok_or("missing explosion X")?)?;
                let y = fixture_source_fixed(args.next().ok_or("missing explosion Y")?)?;
                let z = fixture_source_fixed(args.next().ok_or("missing explosion Z")?)?;
                explosion_fixture = Some(stage_visual::ExplosionFixture {
                    model_id, position: [x, y, z], age, placed: false,
                });
                play = true;
            }
            "--missile-fixture" => {
                let x = fixture_source_fixed(args.next().ok_or("--missile-fixture needs X Y Z")?)?;
                let y = fixture_source_fixed(args.next().ok_or("missing missile Y")?)?;
                let z = fixture_source_fixed(args.next().ok_or("missing missile Z")?)?;
                missile_fixture = Some(MissileFixture {
                    spawn: fighting_force_pc_core::pc_missile_spawn::MissileSpawn {
                        model_id: 0x23c, position: [x, y, z], heading: 0,
                        speed: 256, target_actor: -1, owner: 0,
                    },
                    placed: false,
                });
                play = true;
            }
            "--capture-tick" => {
                let tick = args
                    .next()
                    .ok_or("--capture-tick needs a tick and path")?
                    .parse::<u64>()
                    .map_err(|_| "invalid capture tick")?;
                let path = PathBuf::from(args.next().ok_or("--capture-tick needs a path")?);
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
                }
                capture = Some(CaptureRequest {
                    tick,
                    path,
                    requested: false,
                    render_settle_frames: 0,
                    target: None,
                    include_ui: false,
                });
                play = true;
            }
            "--validate-stage" => validate_stage = true,
            "--verify-audio-output" => verify_audio_output = true,
            "--capture-window" => capture_window = true,
            _ => return Err(format!("unknown option {arg}")),
        }
    }
    if let Some(capture) = &mut capture { capture.include_ui = capture_window; }
    if ground_item_position.is_some() && !give_item_on_ground {
        return Err("--spawn-item-xz requires --spawn-item".into());
    }
    if env::var_os("DEVPC").is_some() && screen.is_none() {
        return Err("The shared PC only accepts offscreen --screen-player sessions".into());
    }
    if verify_audio_output && capture.is_none() {
        return Err("--verify-audio-output requires --capture-tick".into());
    }
    let configured_game_root = env::var_os("FF_GAME_ROOT").map(PathBuf::from);
    // Explicit roots do not depend on the host's executable/cwd discovery.
    let (executable, working_directory) = if explicit_game_root.is_some() || configured_game_root.is_some() {
        (PathBuf::new(), PathBuf::new())
    } else {
        (env::current_exe().map_err(|error| format!("Cannot locate the native executable: {error}"))?,
         env::current_dir().map_err(|error| format!("Cannot locate the working directory: {error}"))?)
    };
    let installation = game_installation::locate(explicit_game_root, configured_game_root,
        &executable, &working_directory)?;
    eprintln!("Original PC assets: {} ({:?})", installation.root.display(), installation.origin);
    let game_root = installation.root;
    #[cfg(feature = "owner-data")]
    fighting_force_pc_core::pc_local_catalog::install(&game_root)?;
    // Equipment probes use the installed callback table. Parsing arguments
    // must work before an explicit or adjacent game directory is available.
    if let Some(model) = give_item_model {
        fighting_force_pc_core::pc_free_item_physics::validate_item_updater(model)?;
    }
    let repository = AssetRepository::new(&game_root, mods.clone());
    if let Some((stage_id, index)) = encounter_probe {
        let wave = stage_encounter_content::scripted_encounter(
            &repository, &game_root, &stage_id, index,
        )?;
        println!("Stage {} event {}: {:?}, {} source spawns", stage_id.as_str(),
            index, wave.kind, wave.spawns.len());
        for (spawn_index, spawn) in wave.spawns.iter().enumerate() {
            println!("  {spawn_index}: PC type {} -> {:?}, HP {}/{}, position ({:.3}, {:.3})",
                spawn.enemy.source_type, spawn.enemy.character, spawn.enemy.health,
                spawn.enemy.maximum_health, spawn.enemy.position.x, spawn.enemy.position.y);
        }
        return Ok(());
    }
    if let Some(stage_id) = character_probe {
        let characters = character_visual::CharacterAssets::from_stage(&repository, &game_root, &stage_id)?;
        characters.verify_roster_meshes()?;
        let exe = fighting_force_pc_core::pc_assets::installed_image(&game_root)?;
        let motion = content::MotionProfile::from_stage(&repository, &stage_id, &exe)?;
        characters.verify_motion_bindings(&motion)?;
        println!("Stage {} character roster: {} source ACH models loaded", stage_id.as_str(), characters.source_count());
        println!("Source enemy movement: idle {} / walk {} / run {} frames",
            motion.suit_stand_steps.len(), motion.suit_walk_steps.len(), motion.suit_run_steps.len());
        return Ok(());
    }
    if let Some((stage_id, seed)) = initial_world_probe {
        let initial = stage_id.initial_world_plan(&repository, &game_root, seed, 0)?
            .ok_or("stage has no verified ordered initializer")?;
        println!("WORLD,{},{},{},{:#010x}",stage_id.as_str(),initial.objects.len(),initial.items.len(),initial.post_load_rng_state);
        for (slot,item) in initial.items.iter().enumerate() {
            println!("ITEM,{slot},{},{},{},{},{}",item.model_id,item.x_fixed,item.z_fixed,item.heading,item.use_count);
        }
        return Ok(());
    }
    if let Some(stage_id) = scene_probe {
        let scene = stage_scene_visual::StageSceneAssets::from_stage(
            &repository,
            &game_root,
            &stage_id,
        )?;
        let door_checks=scene.verify_proximity_door_meshes()?;
        if door_checks>0 {println!("Proximity door mesh updates checked: {door_checks}");}
        println!(
            "Stage {} source scene: {} MOD instances validated",
            stage_id.as_str(),
            scene.instance_count()
        );
        return Ok(());
    }
    if let Some(stage_id) = asset_probe {
        if stage_id.as_str()=="61" {
            let initial=stage_id.initial_world_plan(&repository,&game_root,1,0)?
                .ok_or("Stage61 ordered world missing")?;
            let blueprint=scripted_stage_blueprint::from_pc(&repository,&game_root,stage_id.clone(),&initial)?;
            let collision=world_collision::WorldCollision::from_initialized_stage(&repository,&game_root,&stage_id,Some(&initial))?;
            let _objects=scripted_object_runtime::SequenceObjects::from_initialized(&repository,collision.executable(),&stage_id,&initial)?;
            let mut run=stage_flow::StageRun::default();
            run.scripted_sequence=fighting_force_pc_core::pc_scripted_sequence_host::ScriptedSequenceHost::from_initialized(&initial)?;
            let mut camera=camera_heading::CameraHeading::from_stage(&game_root,&stage_id,
                blueprint.starting_camera_heading,blueprint.player_start)?;
            let point=world_collision::FixedPoint::from_world(blueprint.player_start);
            for tick in 0..240 {
                run.ticks=tick;run.scripted_sequence.state.active=tick>=120;
                run.scripted_sequence.state.camera_point=[tick as i32-120,-4000];
                run.scripted_sequence.state.pitch_override=if tick>=120 {0x400} else {0};
                camera.advance(point,380,std::iter::empty(),&mut run,None,None,None)?;
            }
            let saved_run=run.clone();let saved_camera=camera.save_state();
            for _ in 0..60 {camera.advance(point,380,std::iter::empty(),&mut run,None,None,None)?;}
            let expected=camera.pose();camera.load_state(saved_camera);run=saved_run;
            for _ in 0..60 {camera.advance(point,380,std::iter::empty(),&mut run,None,None,None)?;}
            let actual=camera.pose();
            if (actual.offset,actual.yaw,actual.pitch)!=(expected.offset,expected.yaw,expected.pitch) {
                return Err("Stage61 native sequence/camera snapshot replay differs".into());
            }
            println!("Stage61 source content: {} events, {} actors, {} props, {} collision rows",
                blueprint.waves.len(),blueprint.waves.iter().map(|w|w.spawns.len()).sum::<usize>(),blueprint.props.len(),collision.source_collision_count());
            println!("Stage61 camera: ordinary/sequence states and 60-frame snapshot replay checked; this probe does not execute gameplay");
            return Ok(());
        }
        if matches!(stage_id.as_str(),"62"|"63"|"65") {
            sky_visual::SkyArt::from_stage(&repository,&stage_id)?;
            damage::DamageRules::from_stage(&repository,&game_root,&stage_id)?;
            let initial=stage_id.initial_world_plan(&repository,&game_root,1,0)?
                .ok_or("Stage65 ordered world missing")?;
            let blueprint=scripted_stage_blueprint::from_pc(&repository,&game_root,stage_id.clone(),&initial)?;
            let collision=world_collision::WorldCollision::from_initialized_stage(&repository,&game_root,&stage_id,Some(&initial))?;
            println!("Stage{} source assets: {} waves, {} props, {} items, {} collision rows",stage_id.as_str(),blueprint.waves.len(),blueprint.props.len(),blueprint.ground_items.len(),collision.source_collision_count());
            return Ok(());
        }
        if stage_id.as_str()=="51" {
            sky_visual::SkyArt::from_stage(&repository, &stage_id)?;
            damage::DamageRules::from_stage(&repository, &game_root, &stage_id)?;
            let initial=stage_id.initial_world_plan(&repository,&game_root,1,0)?
                .ok_or("Stage51 ordered world missing")?;
            let blueprint=scripted_stage_blueprint::from_pc(&repository,&game_root,stage_id.clone(),&initial)?;
            println!("Stage51 shared blueprint: {} waves, {} props, {} ground items",blueprint.waves.len(),blueprint.props.len(),blueprint.ground_items.len());
            let script=stage_script::StageScript::load(&game_root,stage_id.clone())?;
            let mut actor_count=0;
            for index in 0..script.encounters.len()-1 {
                let wave=stage_encounter_content::scripted_encounter(&repository,&game_root,&stage_id,index)?;
                if wave.spawns.len()!=script.encounters[index].spawns.len() {
                    return Err("Stage51 encounter lost source actors".into());
                }
                actor_count+=wave.spawns.len();
            }
            println!("Stage51 encounter profiles: {} waves, {actor_count} actors decoded",script.encounters.len()-1);
            let mut collision=world_collision::WorldCollision::from_stage(&repository,&game_root,&stage_id)?;
            let mut gate=script_gate_runtime::ScriptGateRuntime::from_stage(&repository,&game_root,&stage_id)?
                .ok_or("Stage51 callback host missing")?;
            let initial_gates:Vec<_>=collision.active_shapes(false,false,[])?.runtime_shapes().iter().map(|s|s.collision_gate).collect();
            let completion_gates:Vec<_>=collision.active_shapes(true,false,[])?.runtime_shapes().iter().map(|s|s.collision_gate).collect();
            if completion_gates!=initial_gates {
                return Err("Stage51 completion changed collision without an exit barrier".into());
            }
            let mut players=fighting_force_pc_core::pc_stage_control::PlayerGate {
                player_count:1,positions:[(0,-4500<<16),(0,0)],health:[380,0],
            };
            let mut sounds=game_audio::SoundCueQueue::default();
            gate.install_lock(content::ScriptLock::Callback)?;
            for _ in 0..32 {gate.advance(&players,&[(0,0);6],&mut collision,&mut sounds)?;}
            let controls=collision.active_shapes(false,false,[])?;
            if gate.proximity_door_counters()!=Some([64,0]) || gate.source_stage_state()!=1
                || controls.runtime_shapes()[1].collision_gate!=0 || controls.runtime_shapes()[46].collision_gate!=0 {
                return Err("Stage51 native proximity door did not open".into());
            }
            let saved_gate=gate.clone();let saved_collision=collision.save_state();
            players.positions[0].1=-6000<<16;
            for _ in 0..32 {gate.advance(&players,&[(0,0);6],&mut collision,&mut sounds)?;}
            let controls=collision.active_shapes(false,false,[])?;
            if gate.proximity_door_counters()!=Some([0,0]) || controls.runtime_shapes()[1].collision_gate!=3
                || controls.runtime_shapes()[46].collision_gate!=3 {
                return Err("Stage51 native proximity door did not close".into());
            }
            gate=saved_gate;collision.load_state(&saved_collision);
            if gate.proximity_door_counters()!=Some([64,0]) || collision.active_shapes(false,false,[])?.runtime_shapes()[46].collision_gate!=0 {
                return Err("Stage51 open door snapshot did not restore".into());
            }
            gate.reset();collision.reset_dynamic_objects();
            let reset_gates:Vec<_>=collision.active_shapes(false,false,[])?.runtime_shapes().iter().map(|s|s.collision_gate).collect();
            if gate.proximity_door_counters()!=Some([0,0]) || reset_gates!=initial_gates {
                return Err("Stage51 callback/collision reset differs from source initial state".into());
            }
            let start=stage_id.source_start_pose()?;
            let position=bevy::prelude::Vec2::new(start.x_units as f32/256.0,start.z_units as f32/256.0);
            let point=world_collision::FixedPoint::from_world(position);
            let mut camera=camera_heading::CameraHeading::from_stage(&game_root,&stage_id,start.camera_heading,position)?;
            let mut run=stage_flow::StageRun::default();
            for tick in 0..240 {
                run.ticks=tick;if run.prop_shake>0 {run.prop_shake-=1;}
                camera.advance(point,380,std::iter::empty(),&mut run,None,None,None)?;
            }
            let saved_camera=camera.save_state();let saved_run=run.clone();
            for tick in 240..300 {
                run.ticks=tick;if run.prop_shake>0 {run.prop_shake-=1;}
                camera.advance(point,380,std::iter::empty(),&mut run,None,None,None)?;
            }
            let expected=camera.pose();let expected_shake=run.prop_shake;
            camera.load_state(saved_camera);run=saved_run;
            for tick in 240..300 {
                run.ticks=tick;if run.prop_shake>0 {run.prop_shake-=1;}
                camera.advance(point,380,std::iter::empty(),&mut run,None,None,None)?;
            }
            let actual=camera.pose();
            if (actual.offset,actual.yaw,actual.pitch,run.prop_shake)!=(expected.offset,expected.yaw,expected.pitch,expected_shake) {
                return Err("Stage51 native camera replay after snapshot differs".into());
            }
            println!("Stage51 source collision rows: {}; door open/close/restore/reset checked",collision.source_collision_count());
            println!("Stage51 native camera: 300 updates and frame240 restore/replay checked");
            return Ok(());
        }
        if stage_id.as_str() == "22" {
            // PC 00448020 deliberately reuses STG21.PDT. This read-only
            // boundary validates the shared MPD loader without claiming the
            // type-32 actor or Stage-22 opcode-3 callback can run in Bevy.
            let source = stage_catalog::StageSource::load(&repository, stage_id.clone())?;
            let terrain = stage_catalog::StageSource::terrain(&repository, &stage_id)?;
            let mpd = repository.read_record(&stage_id.stage_wad(), &stage_id.terrain_record("MPD"))?;
            let exe = fighting_force_pc_core::pc_assets::installed_image(&game_root)?;
            let map = fighting_force_pc_core::pc_level_data::stage_map_with_model_table(
                &exe, &mpd.region[..mpd.declared_len],
                stage_id.model_table_va().ok_or("Stage 22 model table missing")?,
            )?;
            let script = stage_script::StageScript::load(&game_root, stage_id.clone())?;
            let opening_wave = stage_encounter_content::scripted_encounter(
                &repository, &game_root, &stage_id, 0,
            )?;
            if opening_wave.spawns.len() != 1
                || opening_wave.spawns[0].enemy.character != content::CharacterId::Driver
                || opening_wave.spawns[0].enemy.health != 596
                || !matches!(opening_wave.spawns[0].enemy.opening,
                    content::SpawnOpening::Motion(content::SpawnMotion::Stand))
            {
                return Err("Stage 22 DRIVER opening differs from the decoded PC event".into());
            }
            let motion = content::MotionProfile::from_stage(&repository, &stage_id, &exe)?;
            if motion.suit_birth_frames.is_some()
                || [motion.suit_stand_steps.len(), motion.suit_walk_steps.len(), motion.suit_run_steps.len()]
                    != [49, 32, 20]
                || [0xea, 0xeb, 0xec, 0xed, 0xee, 0xef]
                    .into_iter().any(|slot| motion.has_enemy_slot(slot))
                || ![0x45, 0x52, 0x57].into_iter().all(|slot| motion.has_enemy_slot(slot))
                || motion.enemy_reaction_name(enemy_reaction::EnemyReactionClip::Null86) != Some("HIT1B")
                || motion.enemy_reaction_name(enemy_reaction::EnemyReactionClip::Null87) != Some("HIT1C")
                || motion.enemy_reaction_name(enemy_reaction::EnemyReactionClip::Null88).is_some()
            {
                return Err("Stage 22 DRIVER motion bindings differ from the PC ADT".into());
            }
            if source.placements != 68 || map.collision_records.len() != 8
                || script.encounters.len() != 2
                || map.collision_records.iter().any(|record| record.initial_collision_gate != 2)
            {
                return Err("Stage 22 asset boundary differs from the checked PC source".into());
            }
            repository.read_record(&stage_id.stage_wad(), "STG21.PDT")?;
            let mut collision = world_collision::WorldCollision::from_stage(
                &repository, &game_root, &stage_id,
            )?;
            let opening = collision.active_shapes(false, false, [])?;
            if opening.runtime_shapes().len() != 8
                || opening.runtime_shapes().iter().any(|shape| shape.collision_gate != 2)
            {
                return Err("Stage 22 opening collision differs from the PC MPD".into());
            }
            let saved_opening = collision.save_state();
            collision.advance_stage22_presentation(1, 0);
            let opened = collision.active_shapes(false, false, [])?;
            for (index, shape) in opened.runtime_shapes().iter().enumerate() {
                if shape.collision_gate != if [0, 2, 3].contains(&index) { 0 } else { 2 } {
                    return Err(format!("Stage 22 opened collision row {index} differs from PC"));
                }
            }
            let saved_open = collision.save_state();
            collision.reset_dynamic_objects();
            if collision.active_shapes(false, false, [])?.runtime_shapes()
                .iter().any(|shape| shape.collision_gate != 2)
            {
                return Err("Stage 22 collision reset did not restore the MPD".into());
            }
            collision.load_state(&saved_open);
            if collision.active_shapes(false, false, [])?.runtime_shapes()
                .iter().enumerate().any(|(index, shape)| {
                    shape.collision_gate != if [0, 2, 3].contains(&index) { 0 } else { 2 }
                })
            {
                return Err("Stage 22 open-gate save did not restore".into());
            }
            collision.load_state(&saved_opening);
            println!(
                "Stage 22 source probe: {}x{} terrain, {} placements, {} map collisions, {} script records; backdrop, DRIVER opening, motion bindings, gate transition and save/load checked; live world effects and combat still need PC comparison",
                terrain.width, terrain.height, source.placements,
                map.collision_records.len(), script.encounters.len(),
            );
            return Ok(());
        }
        if stage_id.as_str() == "21" {
            let source = stage_catalog::StageSource::load(&repository, stage_id.clone())?;
            let terrain = stage_catalog::StageSource::terrain(&repository, &stage_id)?;
            world_collision::WorldCollision::from_stage(&repository, &game_root, &stage_id)?;
            let scene = stage_scene_visual::StageSceneAssets::from_stage(
                &repository, &game_root, &stage_id,
            )?;
            sky_visual::SkyArt::from_stage(&repository, &stage_id)?;
            for record in ["DUMMY.DAT", "GENMALE.ADT", "CASBIKER.ADT", "BIKE.ADT"] {
                repository.read_record(&stage_id.characters_wad(), record)?;
            }
            let script = stage_script::StageScript::load(&game_root, stage_id.clone())?;
            let ordinary_wave = stage_encounter_content::scripted_encounter(
                &repository, &game_root, &stage_id, 2,
            )?;
            let opening = stage_encounter_content::scripted_encounter(
                &repository, &game_root, &stage_id, 0,
            )?;
            let second = stage_encounter_content::scripted_encounter(
                &repository, &game_root, &stage_id, 1,
            )?;
            let linked = opening.spawns.iter().chain(second.spawns.iter())
                .filter(|spawn| spawn.enemy.linked_actor_type == Some(51)).count();
            if linked != 2 {
                return Err(format!("Stage 21 opening expected two PC rider-bike pairs; found {linked}"));
            }
            let exe = fighting_force_pc_core::pc_assets::installed_image(&game_root)?;
            let motion = content::MotionProfile::from_stage(&repository, &stage_id, &exe)?;
            let pair = opening.spawns.iter().find(|spawn| spawn.enemy.linked_actor_type == Some(51))
                .ok_or("Stage 21 opening has no rider-bike pair")?;
            let pair_slots = game::probe_mounted_spawn(&pair.enemy, &motion, &exe, &game_root)?;
            let characters = character_visual::CharacterAssets::from_stage(
                &repository, &game_root, &stage_id,
            )?;
            let seat = characters.bike_rider_joint(
                bike_motion::BikeAction::Riding, 0,
                pair.enemy.position, pair.enemy.heading_index,
                camera_heading::CameraPose { offset: [0; 3], yaw: 0, pitch: 0 },
            )?;
            if !seat.is_finite() {
                return Err("Stage 21 source bike joint 1 is not finite".into());
            }
            println!(
                "Stage 21 source-only assets: {} MOD instances, {}x{} terrain, {} map collisions, {} script records, {} typed opening actors including {linked} rider-bike pairs, {} bound ordinary actors in event 3; first Bevy pair slots {:?}, source bike seat ({:.3},{:.3}) with neutral camera; vehicle callbacks unsupported",
                scene.instance_count(), terrain.width, terrain.height,
                source.collision_records, script.encounters.len(),
                opening.spawns.len() + second.spawns.len(), ordinary_wave.spawns.len(), pair_slots,
                seat.x, seat.y,
            );
            return Ok(());
        }
        let collision = world_collision::WorldCollision::from_stage(&repository, &game_root, &stage_id)?;
        content::MotionProfile::from_stage(&repository, &stage_id, collision.executable())?;
        presentation::GameArt::from_stage(&repository, &stage_id)?;
        character_visual::CharacterAssets::from_stage(&repository, &game_root, &stage_id)?;
        let sky = sky_visual::SkyArt::optional_from_stage(&repository, &stage_id)?;
        if matches!(stage_id.as_str(), "41" | "42") {
            let initial = stage_id.initial_world_plan(&repository, &game_root, 1, 0)?
                .ok_or("subway ordered initialization missing")?;
            let scene = stage_scene_visual::StageSceneAssets::from_initialized_stage(
                &repository, &game_root, &stage_id, Some(&initial))?;
            let carry = stage41_host::SubwayCarry::fresh_process(collision.executable(), 0)?;
            let subway = stage41_host::Stage41Host::from_initialized_stage(
                &repository, collision.executable(), &stage_id, &initial, carry,
                collision.source_collision_count())?;
            let blueprint = scripted_stage_blueprint::from_pc(&repository, &game_root,
                stage_id.clone(), &initial)?;
            let start = stage_id.source_start_pose()?;
            camera_heading::CameraHeading::from_stage(&game_root, &stage_id,
                start.camera_heading, Vec2::new(start.x_units as f32, start.z_units as f32) / 256.0)?;
            println!("Stage {} subway assets: {} scene instances, {} ordered static rows, {} items, {} collision records, {} trains, campaign index {}, slot two {:?}",
                stage_id.as_str(), scene.instance_count(), initial.objects.len(), initial.items.len(),
                collision.source_collision_count(), subway.runtime.objects.len(),
                subway.runtime.world.campaign_index, subway.carry(0).map_slot_two);
            println!("Subway script: {} events, ending {:?}", blueprint.waves.len(), blueprint.script_ending);
        }
        if stage_id.as_str() == "12" {
            let scene = stage_scene_visual::StageSceneAssets::from_stage(
                &repository,
                &game_root,
                &stage_id,
            )?;
            println!("Stage 12 scene: {} source MOD instances", scene.instance_count());
            let opening = stage_encounter_content::scripted_encounter(
                &repository,
                &game_root,
                &stage_id,
                0,
            )?;
            println!("Stage 12 opening: {} source enemies", opening.spawns.len());
        }
        println!(
            "Stage {} shared Bevy collision, motion, terrain, characters, and {} loaded",
            stage_id.as_str(),
            if sky.is_some() { "sky" } else { "enclosed scene" }
        );
        return Ok(());
    }
    let menu_rehearsal = screen.as_ref().is_some_and(screen_player::Options::is_menu_rehearsal);
    let menu_enabled = (screen.is_none() || menu_rehearsal) && !developer_stage && capture.is_none() && fast_replay.is_none() && input_script.is_none()
        && !autoplay && !restir && !validate_stage && env::var_os("FF_REM_NO_MENU").is_none();
    let settings_store = user_settings::SettingsStore::user_default();
    let (mut menu_preferences, menu_status) = if menu_enabled {
        match settings_store.load() { Ok(settings) => (settings, String::new()),
            Err(error) => (user_settings::Settings::default(), format!("Settings could not be read: {error}")) }
    } else { (user_settings::Settings::default(), String::new()) };
    if menu_enabled {
        if afterglow {
            menu_preferences.select_graphics(user_settings::GraphicsStyle::Afterglow);
        }
        modern_raster |= menu_preferences.modern_raster;
        afterglow = menu_preferences.afterglow;
        modern_controls_enabled |= menu_preferences.responsive_controls;
        god_mode |= menu_preferences.god_mode;
        menu_preferences.modern_raster = modern_raster;
        menu_preferences.responsive_controls = modern_controls_enabled;
        menu_preferences.god_mode = god_mode;
    }
    if original_textures { menu_preferences.hd_textures = false; }
    menu_preferences.ground_relief |= ground_relief;
    if original_grade { menu_preferences.afterglow_ev = 0.0; }
    // The offscreen recorder has its own profile. Exercise the same toggles as
    // the display menu without loading or writing a player's preferences.
    if screen.is_some() {
        menu_preferences.temporal_aa &= env::var("FF_MODERN_TAA").as_deref() != Ok("0");
        menu_preferences.motion_blur &= env::var("FF_MODERN_BLUR").as_deref() != Ok("0");
        let scene = &mut menu_preferences.scene;
        for (flag, value) in [
            ("FF_SCENE_DETAILS", &mut scene.details),
            ("FF_SCENE_CLEAR_VIEW", &mut scene.clear_view),
            ("FF_SCENE_IMPACTS", &mut scene.impacts),
            ("FF_SCENE_AMBIENCE", &mut scene.ambience),
        ] {
            *value &= env::var(flag).as_deref() != Ok("0");
        }
    }
    let entry_store = level_entries::EntryStore {
        directory: settings_store.directory.join("level-entries"),
        content_roots: std::iter::once(game_root.clone()).chain(mods.iter().cloned()).collect(),
    };
    let resumed_campaign = env::var_os("FF_REM_CAMPAIGN_TRACE_BASE");
    let recording = recording::Recording::choose(cfg!(feature = "distribution"),
        trace_path.is_some() || screen.is_some(),
        resumed_campaign.is_some() && env::var(recording::FULL_RECORDING).as_deref() == Ok("1"));
    let trace_base = if let Some(path) = resumed_campaign.clone().map(PathBuf::from).or(trace_path) {
        path
    } else {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        user_storage::log_directory()?
            .join(format!("session-{stamp}-{}", std::process::id()))
            .join("state.tsv")
    };
    let first_stage = resumed_campaign.is_none();
    // Shared effect fixtures use the selected stage's registered art, just
    // like gameplay effects; they no longer depend on first-level scenery.
    if enemy_pickup_fixture && selected_stage.as_str()!="11" {return Err("enemy pickup fixture requires Stage11 source profiles".into());}
    // Explicit developer entry does not publish an unreviewed level in the
    // normal campaign/menu. Only composed native runtime routes belong here.
    let developer_entry = developer_stage && matches!(selected_stage.as_str(), "66" | "67");
    if !native_stage_admitted(&selected_stage) && !developer_entry {
        return Err(format!("stage {} has no shared Bevy gameplay route", selected_stage.as_str()));
    }
    let campaign_state = env::var("FF_REM_CAMPAIGN_STATE")
        .ok()
        .map(|raw| CampaignState::from_env(&raw))
        .transpose()?;
    if let Some(state) = campaign_state {
        menu_preferences.difficulty = state.difficulty;
    }
    if !menu_enabled {
        menu_preferences.modern_raster = modern_raster;
        menu_preferences.afterglow = afterglow;
        menu_preferences.hd_textures &= afterglow;
        menu_preferences.anisotropic_filtering = env::var("FF_MODERN_ANISO").as_deref() != Ok("0");
        menu_preferences.lighting = env::var("FF_MODERN_LIT").as_deref() != Ok("0");
        menu_preferences.ambient_occlusion = env::var("FF_MODERN_AO").as_deref() != Ok("0");
        menu_preferences.ambient_brightness = env::var("FF_MODERN_AMBIENT").ok()
            .and_then(|raw| raw.parse::<u16>().ok()).unwrap_or(300);
    }
    let rendering = remaster_rendering::RemasterRenderingSettings::from_preferences(&menu_preferences);
    let selected_player=campaign_state.as_ref().map(CampaignState::player_character).transpose()?
        .unwrap_or(fighting_force_pc_core::pc_player_character::PcPlayerCharacter::Hawk);
    // The content revision includes the atlas layout. A menu session always
    // prepares switchable art, regardless of which look starts active.
    let stage_entry_source=stage_entry::StageEntrySource::new(game_root.clone(),mods.clone(),menu_enabled || rendering.anisotropic_atlases)
        .with_switchable_scenery(menu_enabled || afterglow);
    let player_content_source=stage_entry_source.player_source().clone();
    let entry=match campaign_state {
        Some(state)=>stage_entry::StageEntry::Recorded{state},
        None=>stage_entry::StageEntry::Fresh{player:selected_player},
    };
    let audio_enabled = (screen.is_none() && capture.is_none() && fast_replay.is_none()) || verify_audio_output;
    let stage_entry::PreparedStageLoad{runtime:prepared_runtime,assets:prepared_assets,loaded:loaded_stage_entry}=
        stage_entry_source.prepare_complete(&selected_stage,entry,audio_enabled,verify_audio_output)?;
    // Persisted couch entries require the two local devices chosen in the lobby.
    if prepared_runtime.pair.is_some() { return Err("Open two-player entries from Local co-op".into()); }
    let stage_entry::PreparedStageEntry{entry:_,pair:_,stage,initial_world,collision,enemy_targets,close_attack_tables,bike_spawn_profile,cryo_runtime,script_gates,subway_carry,subway,stage21_objects,sequence_objects,scene_update_order,static_scene_rows,environment_controls,car_frames,traffic,camera_heading,motion_math,combat,actor_names,characters,motion,damage,loaded_player_content,actor_controller_plan,hover_bike_rider_content}=*prepared_runtime;
    if let Some(initial)=&initial_world {
        println!("Stage {} ordered initialization: {} static rows, {} items, post-load RNG {:#010x}",
            selected_stage.as_str(),initial.objects.len(),initial.items.len(),initial.post_load_rng_state);
    }
    if first_stage && dev_wave.is_some_and(|index|index>=stage.waves.len()) {
        return Err(format!("stage {} has {} encounters; --wave must be 1..{}",selected_stage.as_str(),stage.waves.len(),stage.waves.len()));
    }
    let stage_entry::PreparedStageAssets{audio:game_audio,art,hud:hud_art,impacts:impact_art,
        effects:effect_art,scenery11,scenery:scenery12,sky,post_game:post_game_art,..}=prepared_assets;
    let post_game_host = if post_game_preview.is_some() {
        post_game_host::PostGameHost::preview(&repository, collision.executable())?
    } else {
        post_game_host::PostGameHost::load(&repository, collision.executable())?
    };
    if validate_stage { println!("Stage {} entry assets and source state validated", selected_stage.as_str()); return Ok(()); }
    let stage_trace_path = if first_stage {
        trace_base.clone()
    } else {
            trace_base.with_file_name(format!(
                "{}.stage-{}.{}",
                trace_base.file_stem().and_then(|name| name.to_str()).unwrap_or("trace"),
                selected_stage.as_str(),
                trace_base.extension().and_then(|name| name.to_str()).unwrap_or("tsv"),
            ))
    };
    let telemetry = if recording.is_full() { telemetry::Telemetry::new(Some(stage_trace_path))? }
        else { telemetry::Telemetry::silent(stage_trace_path) };
    let replay = input_script
        .as_deref()
        .filter(|_| first_stage)
        .map(dev_input::InputScript::from_path)
        .transpose()?;
    let wave_count = stage.waves.len();
    let spawn_count: usize = stage.waves.iter().map(|wave| wave.spawns.len()).sum();
    println!(
        "PC Stage {} loaded: {wave_count} opening waves, {spawn_count} enemy spawns in shared Bevy runtime.", selected_stage.as_str()
    );
    if recording.is_full() { println!("Fixed-tick trace: {}", telemetry.path().display()); }
    println!("Original PC audio samples loaded: {}", game_audio.clip_count());
    let handoff = CampaignHandoff(Arc::new(Mutex::new(None)));
    let menu_navigation = modern_menu::Navigation::default();
    if modern_raster && restir {
        return Err("--modern-raster and --restir select different renderers".into());
    }
    // The external playtest launcher already captures stdout/stderr. Direct
    // launches need their own file layer beside the trace and issue reports.
    let native_log = if recording.is_full() && env::var_os("FF_PLAYTEST_SESSION").is_none() {
        let directory = trace_base.parent().filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(std::path::Path::new("."));
        std::fs::create_dir_all(directory).map_err(|e| format!("session directory: {e}"))?;
        let writer = session_log::SessionWriter::open(&directory.join("game.log"))
            .map_err(|e| format!("session log: {e}"))?;
        session_log::install_panic_log(directory);
        let executable = env::current_exe().map_err(|e| e.to_string())?;
        let mut hasher = blake3::Hasher::new();
        let mut file = std::fs::File::open(&executable).map_err(|e| e.to_string())?;
        hasher.update_reader(&mut file).map_err(|e| e.to_string())?;
        let receipt = serde_json::json!({
            "capture_owner":"native", "pid":std::process::id(),
            "executable":executable, "executable_blake3":hasher.finalize().to_hex().to_string(),
            "arguments":env::args_os().map(|s|s.to_string_lossy().into_owned()).collect::<Vec<_>>(),
            "game_root":game_root, "stage":selected_stage.as_str(), "trace_base":trace_base,
            "log":"game.log", "panic_log":"panic.log", "log_limit_bytes":16*1024*1024,
            "issue_shortcuts":["F8","Ctrl+B"],
            "scope":"Current process receipt; campaign processes append to the session log."
        });
        std::fs::write(directory.join("session.json"),serde_json::to_vec_pretty(&receipt).map_err(|e|e.to_string())?)
            .map_err(|e| format!("session receipt: {e}"))?;
        Some(writer)
    } else { None };
    let mut app = App::new();
    if let Some(writer) = native_log { app.insert_resource(NativeSessionLog(writer)); }
    app.insert_resource(actor_controller_plan);
    if let Some(tables) = close_attack_tables { app.insert_resource(tables); }
    if let Some(profile) = bike_spawn_profile { app.insert_resource(profile); }
    if let Some(content) = hover_bike_rider_content { app.insert_resource(content); }

    let plugins = DefaultPlugins.set(bevy::log::LogPlugin {
        custom_layer: native_session_log_layer, ..default()
    }).set(WindowPlugin {
        primary_window: Some(Window {
            title: "Fighting Force — Afterglow".into(),
            resolution: (960, 600).into(),
            ..default()
        }),
        close_when_requested:false,
        exit_condition:bevy::window::ExitCondition::DontExit,
        ..default()
    });
    let plugins = if screen.is_some() { screen_player::offscreen_plugins(plugins) } else { plugins };
    app.add_plugins(plugins)
    .add_plugins(game::save_state::CheckpointControllerPlugin)
    .insert_resource(game::save_state::RestoreSupport { ordinary: true, terminal: true, finale: true, campaign_scene: true })
    .insert_resource(campaign_scene_host::CampaignSceneRestoreSupported)
    .insert_resource(post_game_host)
    .insert_resource(post_game_art)
    .insert_resource(stage)
    .insert_resource(player_life::PlayerRunTerminal::default())
    .insert_resource(campaign_state.map_or_else(player_life::PlayerLives::default, |state| {
        player_life::PlayerLives::solo_continued(state.lives, state.score, state.next_life_score)
    }))
    .insert_resource(handoff.clone())
    .insert_resource(collision)
    .insert_resource(enemy_targets)
    .insert_resource(game_audio)
    .insert_resource(camera_heading)
    .insert_resource(motion)
    .insert_resource(player_content_source)
    .insert_resource(loaded_stage_entry)
    .insert_resource(stage_entry_source)
    .insert_resource(loaded_player_content)
    .insert_resource(content::SelectedPlayer(selected_player))
    .insert_resource(motion_math)
    .insert_resource(damage)
    .insert_resource(combat)
    .insert_resource(Time::<Fixed>::from_hz(modern_controls::SIMULATION_HZ as f64))
    .insert_resource(modern_controls::ModernControlsSettings {
        enabled: modern_controls_enabled,
        ..modern_controls::ModernControlsSettings::from(&menu_preferences)
    })
    .insert_resource(art)
    .insert_resource(hud_art)
    .insert_resource(actor_names)
    .insert_resource(characters)
    .insert_resource(impact_art)
    .insert_resource(effect_art)
    .insert_resource(telemetry)
    .insert_resource(rendering)
    .insert_resource(game::DevStart {
        wave: if first_stage { dev_wave } else { None },
        position: if first_stage { dev_position } else { None },
        heading: if first_stage { dev_heading } else { None },
        arm_gate: first_stage && arm_gate,
        god_mode,
        give_item_model: if first_stage { give_item_model } else { None },
        give_item_left: first_stage && give_item_left,
        give_item_on_ground: first_stage && give_item_on_ground,
        ground_item_position: if first_stage {ground_item_position} else {None},
        give_item_uses: if first_stage { give_item_uses } else { None },
        spawn_probe_item: first_stage && spawn_probe_item,
        defeat_enemies_at,
        defeat_enemies_from,
        lives: if first_stage { lives } else { None },
        defeat_player_at: if first_stage { defeat_player_at } else { None },
        inspect_motion_ticks,
    })
    .add_plugins((
        cinematic_projection::CinematicProjectionPlugin,
        cinematic_view_isolation::CinematicViewIsolationPlugin,
        game::RemasterGamePlugin,
        campaign_transition::CampaignTransitionPlugin,
        finale_host::FinaleHostPlugin,
        game_audio::GameAudioPlugin,
        impact_visual::ImpactVisualPlugin,
        effect_visual::EffectsVisualPlugin,
        presentation::GamePresentationPlugin,
        post_game_host::PostGameHostPlugin,
        post_game_visual::PostGameVisualPlugin,
        remaster_rendering::RemasterRenderingPlugin,
        character_visual::CharacterVisualPlugin,
        sky_visual::SkyVisualPlugin,
    ));
    // The recorder advances a simulated clock and can share the GPU with
    // other jobs. Only the desktop game measures application frame pacing.
    if screen.is_none() {
        app.add_plugins(frame_metrics::FrameMetricsPlugin);
    } else if !menu_enabled && env::var("FF_SCREEN_PLAYTEST_OVERLAY").as_deref() != Ok("0") {
        app.insert_resource(presentation::ShowPlaytestOverlay);
    }
    if !restir {
        app.add_plugins(character_visual::ActorRgbPlugin);
    }
    app.add_plugins(campaign_scene_host::CampaignSceneHostPlugin);
    if menu_enabled {
        if screen.is_none() {
            afterglow::finish::install(&mut app);
        }
        app.insert_resource(campaign_transition::CampaignEntryStore(entry_store.clone()));
        modern_menu::install(&mut app, settings_store.clone(), menu_preferences, entry_store.clone(),
            game_root.clone(), mods.clone(), selected_stage.as_str().into(),
            menu_navigation.clone(), menu_status);
    }
    if let Some(state) = campaign_state {
        app.insert_resource(campaign_route::CampaignRoute::from_source_byte(state.route)?);
        app.insert_resource(player_life::CampaignPlayerState { contact_grace:state.contact_grace,
            health: state.health,
            bonus_tokens: state.bonus_tokens,
            entry_weapon_reward: state.entry_weapon_reward,
        });
    }
    if autoplay {
        app.insert_resource(game::dev_autoplay::DevAutoplay);
    }
    if armed_grab_probe {
        if selected_stage.as_str() != "11" {
            return Err("--probe-armed-grab requires Stage 11".into());
        }
        app.insert_resource(game::ArmedGrabProbe::default());
    }
    if enemy_grab_fixture {
        game::enemy_grab::install_developer_fixture(&mut app);
    }
    if thrown_tire_fixture { thrown_tire_fixture::install(&mut app); }
    if enemy_pickup_fixture {game::enemy_fire::install_developer_pickup_fixture(&mut app);}
    if let Some(model) = score_popup_fixture {
        app.insert_resource(ScorePopupFixture { model, placed: false })
            .add_systems(FixedUpdate, inject_score_popup_fixture.before(game::missile_runtime::advance_item_pool));
    }
    if let Some(pistol) = enemy_weapon_fixture { game::enemy_fire::install_developer_weapon_fixture(&mut app, pistol); }
    if enemy_pistol_lane_fixture {
        game::enemy_fire::install_developer_pistol_lane(&mut app);
    }
    if let Some((save_at, load_at)) = checkpoint_smoke {
        app.insert_resource(game::save_state::QuickSave::smoke(save_at, load_at));
    }
    if let Some(fixture) = blast_fixture {
        app.insert_resource(fixture);
    }
    if let Some(fixture) = explosion_fixture {
        app.insert_resource(fixture);
    }
    if let Some(fixture) = missile_fixture {
        app.insert_resource(fixture).add_systems(
            FixedUpdate,
            inject_missile_fixture.before(game::missile_runtime::advance_item_pool),
        );
    }
    if let Some(ticks) = fast_replay {
        app.insert_resource(bevy::time::TimeUpdateStrategy::FixedTimesteps(ticks));
    }
    if let Some(sky) = sky {
        app.insert_resource(sky);
    }
    if let Some(scenery) = scenery11 {
        app.world_mut().resource_mut::<cinematic_render_offsets::RenderOffsets>().merge_loaded(scenery.loaded_render_offsets())?;
        app.insert_resource(scenery);
    }
    if let Some(host) = script_gates { app.insert_resource(host); }
    if let Some(host) = stage21_objects { app.insert_resource(host); }
    //Transfer retained C5DE58 before begin_stage/queued script commands.
    game::scene_clock::seed_new_run(&mut app.world_mut().resource_mut::<stage_flow::StageRun>(), &subway_carry);
    if let Some(objects)=sequence_objects {app.insert_resource(objects);}
    if let Some(cryo)=cryo_runtime {app.insert_resource(cryo);}
    if let Some(host) = subway { app.insert_resource(host); }
    else { app.insert_resource(subway_carry); }
    // Register the optional-resource-safe projector even when the first stage has no sparse rows.
    app.add_plugins(game::static_scene_rows::visual::StaticSceneRowVisualPlugin);
    if let Some(rows)=static_scene_rows{app.insert_resource(rows);}
    if let Some(controls)=environment_controls{app.insert_resource(controls);}
    app.add_plugins(game::actor_environment_visual::EnvironmentControlVisualPlugin);
    app.insert_resource(car_frames);
    if let Some(order)=scene_update_order{app.insert_resource(order);}
    if let Some(traffic) = traffic {
        app.insert_resource(traffic);
    }
    if let Some(scenery) = scenery12 {
        app.world_mut().resource_mut::<cinematic_render_offsets::RenderOffsets>().merge_loaded(scenery.loaded_render_offsets())?;
        app.insert_resource(scenery);
    }
    //Both stage families remain available for later in-process entry/restore.
    app.add_plugins((
        stage_visual::StageVisualPlugin,
        stage_scene_visual::StageSceneVisualPlugin,
        stage_scene_visual::StageOverlayProjectionPlugin,
    ));
    if restir {
        app.add_plugins(restir_lighting::RestirLightingPlugin::default());
    }
    if let Some(replay) = replay {
        app.insert_resource(replay);
    }
    if let Some(capture) = capture.take() {
        app.insert_resource(capture);
        app.add_systems(FixedPostUpdate, pause_capture_at_tick);
        app.add_systems(Update, capture_at_tick);
    }
    app.add_systems(OnEnter(game::GamePhase::Cleared), request_campaign_handoff);
    if let Some(score) = post_game_preview {
        //A direct UI fixture: no gameplay actors or scripted clearing route.
        app.world_mut().resource_mut::<player_life::PlayerLives>().get_mut(crate::game::PlayerSlot::FIRST).score = score as i32;
        app.add_systems(Startup, |mut next: ResMut<NextState<game::GamePhase>>| {
            next.set(game::GamePhase::Lost);
        });
    } else if play || !first_stage {
        let wait_for_player = menu_rehearsal || screen.as_ref().is_some_and(screen_player::Options::is_rehearsal)
            || (desktop_launch && menu_enabled)
            || std::env::var("FF_WAIT_FOR_PLAYER").ok().as_deref() == Some("1");
        app.add_systems(Startup, move |mut next: ResMut<NextState<game::GamePhase>>| {
            if !wait_for_player {
                next.set(game::GamePhase::Playing);
            }
        });
    }
    if let Some(options) = screen {
        return screen_player::drive(app, options, trace_base.parent().unwrap_or(std::path::Path::new(".")));
    }
    let exit_status = app.run();
    info!("native application exit: {exit_status:?}");
    if exit_status.is_error() {
        return Err(format!("Stage {} stopped after an unsupported or failed runtime callback", selected_stage.as_str()));
    }
    let request = if let Some(request) = menu_navigation.take() {
        Some((request.stage, request.state, false))
    } else {
        let next = handoff.0.lock().expect("campaign handoff lock").take();
        match next {Some(result) => result?.map(|(stage,state)|(stage,Some(state),true)),None=>None}
    };
    let Some((next, state, campaign_transition)) = request else { return Ok(()) };
    if menu_enabled && campaign_transition {
        if let Some(state)=state {if let Err(error)=entry_store.record(&next,state){eprintln!("Could not save Stage {} entry: {error}",next.as_str());}}
    }
    let executable = env::current_exe().map_err(|error| error.to_string())?;
    let mut command = Command::new(executable);
    command.arg(&game_root).arg("--stage").arg(next.as_str());
    for mod_root in &mods {
        command.arg("--mod").arg(mod_root);
    }
    if !menu_enabled && god_mode { command.arg("--god-mode"); }
    if restir { command.arg("--restir"); }
    if !menu_enabled && modern_raster { command.arg(if afterglow { "--afterglow" } else { "--modern-raster" }); }
    if !menu_enabled && modern_controls_enabled { command.arg("--modern-controls"); }
    if original_textures { command.arg("--original-textures"); }
    if ground_relief { command.arg("--ground-relief"); }
    if original_grade { command.arg("--original-grade"); }
    if let Some(ticks) = fast_replay {
        command.arg("--fast-replay").arg(ticks.to_string());
    }
    if let Some(tick) = defeat_enemies_from {
        command.arg("--defeat-enemies-from").arg(tick.to_string());
    }
    let next_trace = if campaign_transition {trace_base.clone()} else {
        let stamp=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
        trace_base.with_file_name(format!("{}.jump-{stamp}.tsv", trace_base.file_stem().and_then(|s|s.to_str()).unwrap_or("playtest")))
    };
    command.env("FF_REM_CAMPAIGN_TRACE_BASE", &next_trace);
    if recording.is_full() { command.env(recording::FULL_RECORDING, "1"); } else { command.env_remove(recording::FULL_RECORDING); }
    if let Some(state)=state{command.env("FF_REM_CAMPAIGN_STATE", state.to_env()?);}else{command.env_remove("FF_REM_CAMPAIGN_STATE");}
    if menu_enabled {command.env("FF_WAIT_FOR_PLAYER","0");command.arg("--play");}
    // Desktop navigation relaunches the host. Screen play keeps the same
    // headless world and never reaches this process boundary.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(format!("cannot enter Stage {}: {}", next.as_str(), command.exec()))
    }
    #[cfg(not(unix))]
    {
        command.spawn().map(|_| ()).map_err(|e| format!("cannot enter Stage {}: {e}", next.as_str()))
    }
}


#[path="../remaster/actor_contact_effect.rs"]
mod actor_contact_effect;

#[path="../remaster/close_attack_requirements.rs"]
mod close_attack_requirements;

#[path = "../remaster/actor_turn_intent.rs"]
mod actor_turn_intent;

#[path = "../remaster/bike_contact_credit.rs"]
mod bike_contact_credit;

pub(crate) use stage_scene_visual::scene_row_visual;


#[path="../remaster/stage72_environment_visual.rs"]
mod stage72_environment_visual;



#[path="../remaster/scene_checkpoint_values.rs"]
mod scene_checkpoint_values;
