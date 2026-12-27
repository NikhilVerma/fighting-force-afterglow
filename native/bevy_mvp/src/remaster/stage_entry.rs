//! Authoritative stage-entry construction shared by startup and future reloads.
//! Preparation owns no World and cannot mutate the current attempt.
use crate::content_receipts::{ContentReceipts, field};
use crate::{
    camera_heading, close_attack_requirements, content, cryo_chamber_host, enemy_combat, game,
    motion_math, player_content, script_gate_runtime, scripted_object_runtime,
    scripted_stage_blueprint, stage_encounter_content, stage12_blueprint, stage13_blueprint,
    stage14_blueprint, stage15_blueprint, stage21_blueprint, stage21_object_host,
    stage22_blueprint, stage41_host, traffic_motion, world_collision,
};
use crate::{campaign_state::CampaignState, stage_catalog::StageId};
use bevy::prelude::Resource;
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository, pc_player_character::PcPlayerCharacter,
};
use std::path::{Path, PathBuf};
#[path = "stage_entry_assets.rs"]
mod assets;
pub(crate) use assets::PreparedStageAssets;
/// Immutable construction recipe, not a copy of live RNG or mutable controllers.
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub(crate) struct LoadedStageEntry {
    stage: StageId,
    recipe: StageEntry,
    revision: [u8; 32],
    presentation_revision: [u8; 32],
    presentation_sources: crate::content_receipts::ReceiptSnapshot,
}
impl LoadedStageEntry {
    pub(crate) fn stage(&self) -> &StageId {
        &self.stage
    }
    pub(crate) fn recipe(&self) -> StageEntry {
        self.recipe
    }
    pub(crate) fn revision(&self) -> [u8; 32] {
        self.revision
    }
    pub(crate) fn presentation_revision(&self) -> [u8; 32] {
        self.presentation_revision
    }
    ///Only intersecting immutable sources are retained (frontend/common art).
    ///Stage-specific owners are replaced by the complete prepared graph.
    pub(crate) fn validate_presentation_reuse(&self, next: &Self) -> Result<(), String> {
        self.presentation_sources
            .ensure_common_sources_unchanged(&next.presentation_sources)
    }
}
pub(crate) struct PreparedStageLoad {
    // A stage owns all the content for both fighters. Move one handle
    // through the load, menu and checkpoint transactions until install.
    pub runtime: Box<PreparedStageEntry>,
    pub assets: PreparedStageAssets,
    pub loaded: LoadedStageEntry,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StageEntry {
    Fresh { player: PcPlayerCharacter },
    FreshPair { players: [PcPlayerCharacter; 2] },
    Recorded { state: CampaignState },
}
impl StageEntry {
    pub(crate) fn player(self) -> Result<PcPlayerCharacter, String> {
        let player = match self {
            Self::Fresh { player } => player,
            Self::FreshPair { players } => players[0],
            Self::Recorded { state } => state.player_character()?,
        };
        crate::player_configuration::PlayerConfiguration::from_selection(player)?;
        Ok(player)
    }
    pub(crate) fn pair(self) -> Result<Option<([PcPlayerCharacter; 2], crate::player_content::paired_attempt::PairEntry)>, String> {
        match self {
            Self::FreshPair { players } => {
                crate::local_coop::validate_characters(players)?;
                Ok(Some((players, crate::player_content::paired_attempt::PairEntry::Fresh)))
            }
            Self::Recorded { state } => state.cooperative.map(|carry| carry.entry(state)).transpose(),
            Self::Fresh { .. } => Ok(None),
        }
    }
    pub(crate) fn campaign_state(self) -> Option<CampaignState> {
        match self {
            Self::Fresh { .. } | Self::FreshPair { .. } => None,
            Self::Recorded { state } => Some(state),
        }
    }
}
///Immutable source/override configuration, shared by startup and fresh reload.
///It contains no chosen fighter or live attempt state.
#[derive(Resource, Clone)]
pub(crate) struct StageEntrySource {
    root: PathBuf,
    mods: Vec<PathBuf>,
    player_source: player_content::PlayerContentSource,
    pack_scenery: bool,
    switchable_scenery: bool,
}
impl StageEntrySource {
    pub(crate) fn new(root: PathBuf, mods: Vec<PathBuf>, modern_atlases: bool) -> Self {
        let player_source =
            player_content::PlayerContentSource::new(root.clone(), mods.clone(), modern_atlases);
        Self {
            root,
            mods,
            player_source,
            pack_scenery: modern_atlases,
            switchable_scenery: false,
        }
    }

    /// Reserve room for larger art even when the player prefers bilinear filtering.
    pub(crate) fn with_switchable_scenery(mut self, enabled: bool) -> Self {
        self.switchable_scenery = enabled;
        self.pack_scenery |= enabled;
        if enabled {
            self.player_source.enable_wardrobe();
        }
        self
    }

    pub(crate) fn repository(&self) -> AssetRepository {
        AssetRepository::new(&self.root, self.mods.clone())
    }
    pub(crate) fn player_source(&self) -> &player_content::PlayerContentSource {
        &self.player_source
    }
    pub(crate) fn prepare(
        &self,
        stage: &StageId,
        entry: StageEntry,
    ) -> Result<PreparedStageEntry, String> {
        let receipts = ContentReceipts::default();
        let repository = AssetRepository::new(&self.root, self.mods.clone())
            .with_read_observer(receipts.observer());
        PreparedStageEntry::prepare(
            &repository,
            &self.root,
            stage,
            entry,
            &self.player_source,
            &receipts,
        )
    }
    pub(crate) fn prepare_complete(
        &self,
        stage: &StageId,
        entry: StageEntry,
        audio_enabled: bool,
        silent_probe: bool,
    ) -> Result<PreparedStageLoad, String> {
        self.prepare_complete_with_receipts(stage, entry, audio_enabled, silent_probe, &ContentReceipts::default())
    }
    fn prepare_complete_with_receipts(
        &self, stage: &StageId, entry: StageEntry, audio_enabled: bool, silent_probe: bool,
        receipts: &ContentReceipts,
    ) -> Result<PreparedStageLoad, String> {
        let repository = AssetRepository::new(&self.root, self.mods.clone())
            .with_read_observer(receipts.observer());
        let runtime = Box::new(PreparedStageEntry::prepare(
            &repository,
            &self.root,
            stage,
            entry,
            &self.player_source,
            receipts,
        )?);
        let modern = self.player_source.modern_atlases();
        let presentation_receipts = ContentReceipts::default();
        presentation_receipts.observer()(
            "FFORCE.EXE",
            None,
            runtime.collision.executable(),
            runtime.collision.executable().len(),
        )?;
        let full_observer = receipts.observer();
        let presentation_observer = presentation_receipts.observer();
        let observer: std::sync::Arc<
            fighting_force_pc_core::pc_asset_repository::AssetReadObserver,
        > = std::sync::Arc::new(move |archive, record, bytes, declared| {
            full_observer(archive, record, bytes, declared)?;
            presentation_observer(archive, record, bytes, declared)
        });
        let asset_repository =
            AssetRepository::new(&self.root, self.mods.clone()).with_read_observer(observer);
        let mut assets = PreparedStageAssets::prepare(
            &asset_repository,
            &self.root,
            &runtime,
            self.pack_scenery,
            audio_enabled,
            silent_probe,
        )?;
        let mut presentation_hash = blake3::Hasher::new();
        field(
            &mut presentation_hash,
            b"fighting-force-stage-presentation-v1",
        );
        field(&mut presentation_hash, stage.as_str().as_bytes());
        field(&mut presentation_hash, &[self.pack_scenery as u8]);
        field(&mut presentation_hash, runtime.collision.executable());
        presentation_receipts.append_to(&mut presentation_hash)?;
        let loaded = LoadedStageEntry {
            stage: stage.clone(),
            recipe: entry,
            revision: Self::stage_revision(stage, entry, modern, &runtime, receipts)?,
            presentation_revision: *presentation_hash.finalize().as_bytes(),
            presentation_sources: presentation_receipts.snapshot()?,
        };
        assets.accepted = Some(loaded.clone());
        Ok(PreparedStageLoad {
            runtime,
            assets,
            loaded,
        })
    }
    fn stage_revision(
        stage: &StageId, entry: StageEntry, modern: bool, runtime: &PreparedStageEntry,
        receipts: &ContentReceipts,
    ) -> Result<[u8; 32], String> {
        let mut hash = blake3::Hasher::new();
        field(&mut hash, b"fighting-force-stage-entry-v1");
        field(&mut hash, stage.as_str().as_bytes());
        field(&mut hash, &[entry.player()?.index() as u8, modern as u8]);
        if runtime.pair.is_some() {
            field(&mut hash, b"two-player-v1");
            field(&mut hash, &runtime.loaded_player_content.revision().0);
        }
        field(&mut hash, runtime.collision.executable());
        receipts.append_to(&mut hash)?;
        Ok(*hash.finalize().as_bytes())
    }
    /// Prepare the saved baseline before any mutable snapshot is applied.
    /// A different current attempt recipe is valid; changed source bytes are not.
    pub(crate) fn prepare_snapshot(
        &self,
        saved: &LoadedStageEntry,
        audio_enabled: bool,
        silent_probe: bool,
    ) -> Result<PreparedStageLoad, String> {
        let prepared =
            self.prepare_complete(saved.stage(), saved.recipe(), audio_enabled, silent_probe)?;
        if prepared.loaded.revision() != saved.revision() {
            return Err("saved stage entry source bytes changed; current world retained".into());
        }
        Ok(prepared)
    }
}
///This bundle contains the existing startup owners, not a reset list inferred
///from a completed World. Immutable visual/audio assets are constructed by their
///existing factories using its stage/collision/initial_world inputs.
pub(crate) struct PreparedStageEntry {
    pub pair: Option<crate::local_coop::PreparedPair>,
    pub entry: StageEntry,
    pub stage: content::StageBlueprint,
    pub initial_world: Option<fighting_force_pc_core::pc_ordered_stage_map::OrderedMapInit>,
    pub collision: world_collision::WorldCollision,
    pub enemy_targets: game::enemy_targeting::EnemyTargetCatalog,
    pub close_attack_tables: Option<crate::vulkan_close_attack::CloseAttackTables>,
    pub bike_spawn_profile: Option<game::bike_integrity::BikeSpawnProfile>,
    pub cryo_runtime: Option<cryo_chamber_host::CryoChamberRuntime>,
    pub script_gates: Option<script_gate_runtime::ScriptGateRuntime>,
    pub subway_carry: stage41_host::SubwayCarry,
    pub subway: Option<stage41_host::Stage41Host>,
    pub stage21_objects: Option<stage21_object_host::Stage21ObjectHost>,
    pub sequence_objects: Option<scripted_object_runtime::SequenceObjects>,
    pub scene_update_order: Option<game::scene_update_order::SceneUpdateOrder>,
    pub static_scene_rows: Option<game::static_scene_rows::StaticSceneRows>,
    pub environment_controls: Option<game::actor_environment_suffix::EnvironmentControls>,
    pub car_frames: game::car_frame_motion::CarFrameProfiles,
    pub traffic: Option<traffic_motion::TrafficProfiles>,
    pub camera_heading: camera_heading::CameraHeading,
    pub motion_math: motion_math::MotionMath,
    pub combat: enemy_combat::CombatDirector,
    pub actor_names: game::ActorNameRegistry,
    pub characters: crate::character_visual::CharacterAssets,
    pub motion: content::MotionProfile,
    pub damage: crate::damage::DamageRules,
    pub loaded_player_content: player_content::LoadedPlayerContent,
    pub actor_controller_plan: game::ordinary_actor_capability::ActorControllerPlan,
    pub hover_bike_rider_content: Option<stage_encounter_content::HoverBikeRiderContent>,
}
impl PreparedStageEntry {
    pub(crate) fn prepare(
        repository: &AssetRepository,
        game_root: &Path,
        selected_stage: &StageId,
        entry: StageEntry,
        player_content_source: &player_content::PlayerContentSource,
        receipts: &ContentReceipts,
    ) -> Result<Self, String> {
        let selected_player = entry.player()?;
        let campaign_state = entry.campaign_state();
        // New handoffs carry the live RNG before ordered map initialization.
        // Legacy handoff records omit it and retain the old diagnostic seed.
        let incoming_rng = campaign_state
            .and_then(|state| state.source_rng)
            .unwrap_or(1);
        let initial_world =
            selected_stage.initial_world_plan(&repository, &game_root, incoming_rng, 0)?;
        let mut stage = match selected_stage.as_str() {
            "11" => content::StageBlueprint::from_pc(&repository, &game_root)?,
            "12" => stage12_blueprint::opening(&repository, &game_root)?,
            "13" => stage13_blueprint::opening(&repository, &game_root)?,
            "14" => stage14_blueprint::opening_with_initial(
                &repository,
                &game_root,
                initial_world
                    .as_ref()
                    .ok_or("Stage14 ordered initialization absent")?,
            )?,
            "15" => stage15_blueprint::opening(&repository, &game_root)?,
            "21" => stage21_blueprint::opening(&repository, &game_root)?,
            "22" => stage22_blueprint::opening(&repository, &game_root)?,
            "31" | "32A" | "32B" | "33" | "33A" | "41" | "42" | "51" | "61" | "62" | "63"
            | "64" | "65" | "66" | "67" | "71" | "72" | "73" => scripted_stage_blueprint::from_pc(
                &repository,
                &game_root,
                selected_stage.clone(),
                initial_world
                    .as_ref()
                    .expect("Stage31 ordered initialization"),
            )?,
            _ => {
                return Err(format!(
                    "stage {} has no shared startup factory",
                    selected_stage.as_str()
                ));
            }
        };
        //11/21 retain their source-backed legacy static-row builders. Their
        //final item headings and the shared continuation must still use the
        //incoming session stream, not those builders' cold-process seed1.
        let post_load_rng = match initial_world.as_ref() {
            Some(initial) => initial.post_load_rng_state,
            None if matches!(selected_stage.as_str(), "11" | "21") => {
                item_rng::initialize(&mut stage.ground_items, incoming_rng)
            }
            None => return Err("stage entry has no ordered RNG initializer".into()),
        };
        let collision = world_collision::WorldCollision::from_initialized_stage(
            &repository,
            &game_root,
            &selected_stage,
            initial_world.as_ref(),
        )?;
        let enemy_targets = game::enemy_targeting::EnemyTargetCatalog::from_stage(
            &repository,
            &selected_stage,
            collision.executable(),
        )?;
        let close_actor_config = fighting_force_pc_core::pc_campaign_character_registry::StageCharacterConfig::from_stage(selected_stage.as_str())?;
        let close_attack_tables = close_attack_requirements::CloseAttackRequirements::from_content(
            &close_actor_config,
            &stage,
        )?
        .load(&repository, &selected_stage, collision.executable())?;
        let bike_spawn_profile = if matches!(selected_stage.as_str(), "21" | "32A" | "32B") {
            Some(game::bike_integrity::BikeSpawnProfile::from_stage(
                &repository,
                &selected_stage,
                collision.executable(),
            )?)
        } else {
            None
        };
        let cryo_runtime = if selected_stage.as_str() == "71" {
            let record = repository.read_record(
                &selected_stage.stage_wad(),
                &selected_stage.terrain_record("MPD"),
            )?;
            let map = fighting_force_pc_core::pc_level_data::stage_map_with_model_table(
                collision.executable(),
                &record.region[..record.declared_len],
                selected_stage
                    .model_table_va()
                    .ok_or("Stage71 model table absent")?,
            )?;
            Some(cryo_chamber_host::CryoChamberRuntime::from_initial(
                &map,
                initial_world
                    .as_ref()
                    .ok_or("Stage71 ordered initialization absent")?,
            )?)
        } else {
            None
        };
        let script_gates = if matches!(selected_stage.as_str(), "41" | "42") {
            None
        } else {
            script_gate_runtime::ScriptGateRuntime::from_stage_with_cryo(
                &repository,
                &game_root,
                &selected_stage,
                cryo_runtime.as_ref(),
            )?
        };
        let subway_carry = if let Some(carry) = campaign_state.and_then(|state| state.subway) {
            carry
        } else {
            stage41_host::SubwayCarry::fresh_process(
                collision.executable(),
                campaign_state.map_or(0, |state| state.route as i8),
            )?
        };
        let subway = if matches!(selected_stage.as_str(), "41" | "42") {
            Some(stage41_host::Stage41Host::from_initialized_stage(
                &repository,
                collision.executable(),
                &selected_stage,
                initial_world
                    .as_ref()
                    .expect("Stage41 source initialization"),
                subway_carry,
                collision.source_collision_count(),
            )?)
        } else {
            None
        };
        let stage21_objects = stage21_object_host::Stage21ObjectHost::from_stage(
            &repository,
            &game_root,
            &selected_stage,
        )?;
        if let Some(host) = stage21_objects.as_ref() {
            host.validate_prop_profiles(&stage.props)?;
        }

        //These registered callbacks require actual canonical row/state services.
        //Passive decorations still use the sparse owner; no stage-name inference.
        let street_scene_pool = initial_world
            .as_ref()
            .map(|initial| {
                initial.objects.iter().try_fold(false, |required, row| {
                    let callback =
                        fighting_force_pc_core::pc_item_update_registry::callback_address(
                            row.model_id,
                        )?;
                    Ok::<bool, String>(
                        required
                            || matches!(callback, Some(0x41d090 | 0x41dce0 | 0x41e1a0 | 0x41e280)),
                    )
                })
            })
            .transpose()?
            .unwrap_or(false);
        let sequence_objects = if matches!(
            selected_stage.as_str(),
            "31" | "33" | "61" | "64" | "71" | "72" | "73"
        ) || street_scene_pool
        {
            Some(scripted_object_runtime::SequenceObjects::from_initialized(
                &repository,
                collision.executable(),
                &selected_stage,
                initial_world.as_ref().expect("sequence initialized world"),
            )?)
        } else {
            None
        };
        let mut scene_update_order = if let Some(initial) = initial_world.as_ref() {
            Some(
                game::scene_update_order::SceneUpdateOrder::from_initialized(
                    &selected_stage,
                    initial,
                )?,
            )
        } else if let Some(host) = stage21_objects.as_ref() {
            Some(host.scene_order_foundation()?)
        } else if selected_stage.as_str() == "11" {
            let mpd = repository.read_record("STAGE11.WAD", "STG11.MPD")?;
            Some(game::scene_update_order::SceneUpdateOrder::from_stage11(
                collision.executable(),
                &mpd.region[..mpd.declared_len],
            )?)
        } else {
            None
        };
        if let (Some(host), Some(order)) = (subway.as_ref(), scene_update_order.as_mut()) {
            host.bind_scene_update_owners(order)?;
        }
        let static_scene_rows = if let Some(initial) = initial_world.as_ref() {
            Some(game::static_scene_rows::StaticSceneRows::from_initialized(
                &selected_stage,
                initial,
            )?)
        } else if selected_stage.as_str() == "11" {
            Some(game::static_scene_rows::StaticSceneRows::from_stage11(
                &repository,
                collision.executable(),
            )?)
        } else {
            None
        };
        let environment_controls = game::actor_environment_suffix::EnvironmentControls::from_stage(
            &repository,
            collision.executable(),
            &selected_stage,
            initial_world.as_ref(),
        )?;
        let car_frames = if let Some(initial) = initial_world.as_ref() {
            game::car_frame_motion::CarFrameProfiles::from_initialized(initial)?
        } else if selected_stage.as_str() == "11" {
            game::car_frame_motion::CarFrameProfiles::from_stage11(
                &repository,
                collision.executable(),
            )?
        } else {
            game::car_frame_motion::CarFrameProfiles::empty()
        };
        let traffic = traffic_motion::TrafficProfiles::from_stage(
            &repository,
            collision.executable(),
            &selected_stage,
        )?;
        let camera_heading = camera_heading::CameraHeading::from_stage(
            &game_root,
            &selected_stage,
            stage.starting_camera_heading,
            stage.player_start,
        )?;

        let motion_math = motion_math::MotionMath::from_pc(&game_root)?;

        let combat = enemy_combat::CombatDirector::from_stage_with_initialized_rng(
            &repository,
            &game_root,
            stage.base_enemy_claims,
            &selected_stage,
            Some(post_load_rng),
        )?;
        let mut actor_names = game::ActorNameRegistry(
            fighting_force_pc_core::pc_actor_hud_name::ActorHudNames::from_executable(
                collision.executable(),
            )?,
        );
        if let Some(state) = campaign_state {
            actor_names.0.restore_cursors(state.name_cursors)?;
        }
        let metadata = campaign_state.and_then(|state| state.action_metadata).unwrap_or_default();
        let (characters, motion, mut damage, loaded_player_content, pair) = if let Some((players, start)) = entry.pair()? {
            let prepared = player_content_source.prepare_paired(
                selected_stage, players, players.map(Some), metadata,
            ).map_err(|error| format!("Could not prepare the two fighters: {error:?}"))?;
            let (characters, motion, damage, loaded, pair) =
                crate::local_coop::PreparedPair::prepare(prepared, selected_stage, start, receipts)?;
            (characters, motion, damage, loaded, Some(pair))
        } else {
            let prepared = player_content_source.prepare_with_receipts(
                selected_stage, selected_player, player_content::MetadataLoad::StageEntry(metadata), receipts,
            )?;
            let (characters, motion, damage, loaded) = prepared.into_parts();
            (characters, motion, damage, loaded, None)
        };
        if let Some(state) = campaign_state {
            damage.set_difficulty(state.difficulty);
        }
        let actor_controller_plan =
            game::ordinary_actor_capability::ActorControllerPlan::from_content(
                &close_actor_config,
                &stage,
                &characters,
                close_attack_tables.as_ref(),
            )?;
        let hover_bike_rider_content = if matches!(selected_stage.as_str(), "63" | "64" | "72") {
            Some(stage_encounter_content::HoverBikeRiderContent::load(
                &repository,
                &game_root,
                &selected_stage,
            )?)
        } else {
            None
        };
        Ok(Self {
            pair,
            entry,
            stage,
            initial_world,
            collision,
            enemy_targets,
            close_attack_tables,
            bike_spawn_profile,
            cryo_runtime,
            script_gates,
            subway_carry,
            subway,
            stage21_objects,
            sequence_objects,
            scene_update_order,
            static_scene_rows,
            environment_controls,
            car_frames,
            traffic,
            camera_heading,
            motion_math,
            combat,
            actor_names,
            characters,
            motion,
            damage,
            loaded_player_content,
            actor_controller_plan,
            hover_bike_rider_content,
        })
    }
}


#[path = "stage_entry_install.rs"]
mod install;
#[path = "stage_entry_presentation.rs"]
mod presentation_entry;

#[path = "stage_entry_transaction.rs"]
mod transaction;
pub(crate) use transaction::{
    PreparedSnapshotPresentation, PreparedStageRestore, StageEntryLifecycle, StageRestoreRender,
    cancel_pending_entry, checkpoint_capture_ready, install_transactions, pending_entry,
    pending_target_stage, prepare_snapshot_baseline, queue_entry, queue_fresh, queue_target_entry,
    prepare_target_entry, accept_prepared_target, PreparedTargetEntry,
};

#[path = "stage_entry_item_rng.rs"]
mod item_rng;




///User entry and in-process handoff share the composed campaign factory.
///Admission is not a claim of gameplay fidelity; prepare_complete still
///validates actual content, controller and presentation capabilities.
pub(crate) fn native_stage_admitted(stage: &StageId) -> bool {
    stage.campaign_index().is_some()
}

#[path = "stage_entry_checkpoint.rs"]
mod checkpoint;
pub(crate) use checkpoint::{SavedStageEntry,SavedCampaignState};

pub(crate) use presentation_entry::AdmittedCheckpointRender;

/// Build the final saved projection using already-decoded CPU assets. No source
/// preparation or live mutation happens here; the domain must be fully overlaid.
pub(crate) fn admit_cached_checkpoint_projection(
    backend: &bevy::prelude::World,
    domain: &mut bevy::prelude::World,
    assets: PreparedStageAssets,
) -> Result<
    (
        crate::game_audio::PreparedAudioBank,
        presentation_entry::AdmittedCheckpointRender,
    ),
    String,
> {
    presentation_entry::PreparedPresentation::prepare_checkpoint(backend, domain, assets)?
        .admit_checkpoint(backend, domain)
}

///Validate cached incoming source for finale, without publishing any ordinary
///CPU/GPU generation. The outgoing ordinary projection pair remains dormant.
pub(crate) fn validate_cached_checkpoint_cpu(backend:&bevy::prelude::World,domain:&bevy::prelude::World,assets:&PreparedStageAssets)->Result<(),String>{
    presentation_entry::validate_cached_checkpoint_cpu(backend,domain,assets)
}

///Persist the source stream used by ONE actual entry in the existing recipe.
///The caller must run the factory with this recipe, never patch RNG onto an
///already initialized map. Saved entries reproduce this context; explicit
///retry rebases its incoming stream while retaining the entry's player state.
impl PreparedStageEntry {
    pub(crate) fn entry_with_source_rng(&self,rng:u32)->Result<StageEntry,String>{
        let mut state=match self.entry {
            StageEntry::Recorded{state}=>state,
            StageEntry::Fresh{player} | StageEntry::FreshPair{players:[player,_]}=>{
                let cooperative = self.pair.as_ref().and_then(|pair| pair.spawn.0.as_ref())
                    .map(|spawn| {
                        let [first, second] = spawn.actors;
                        let life = self.pair.as_ref().unwrap().lives.get(second.owner);
                        crate::local_coop::Carry {
                            second_character: second.character.player_source_kind().unwrap() as u8,
                            first_displayed_health: first.displayed_health, first_y_fixed: first.y_fixed,
                            second: crate::player_content::paired_attempt::CarriedPlayerEntry {
                                displayed_health: second.displayed_health, health: second.health,
                                remaining: life.remaining, score: life.score, next_life_score: life.next_life_score,
                                y_fixed: second.y_fixed, contact_grace: second.contact_grace,
                            },
                        }
                    });
                let lives=crate::player_life::PlayerLives::default();
                CampaignState{ cooperative,contact_grace:0,
        entry_weapon_reward: false,
                    selected_player:player.index() as u8,
                    difficulty: self.damage.difficulty(),
                    health:i32::from(self.stage.player_health),bonus_tokens:0,
                    lives:lives.get(crate::game::PlayerSlot::FIRST).remaining,score:lives.get(crate::game::PlayerSlot::FIRST).score,next_life_score:lives.get(crate::game::PlayerSlot::FIRST).next_life_score,
                    name_cursors:self.actor_names.0.cursors(),route:0,source_rng:None,
                    subway:Some(self.subway_carry),
                    action_metadata:Some(self.characters.saved_action_metadata()),
                }
            }
        };
        state.player_character()?;
        crate::campaign_route::CampaignRoute::from_source_byte(state.route)?;
        state.source_rng=Some(rng);
        Ok(StageEntry::Recorded{state})
    }
}
