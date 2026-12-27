//! In-session gameplay checkpoints. Rendering assets stay in Bevy; this is the
//! mutable simulation state needed to resume on the next fixed tick.
use crate::game::PlayerPosesBeforeUpdate;
use crate::game::{PlayerIntents, PlayerSlot};
use super::{
    ActorNameRegistry, ActorSlot, ActorSlots, BikeActor, Body, DevStart, Enemy, EnemyBrain, EnemyStartupAction, Fighter, GamePhase,
    GuardHit, Player, PlayerIntent, PlayerPoseBeforeUpdate, PlayerStride, Prop,
    HudDisplayedHealth, HudName, MountedRider, StageRun, TargetSelection, VehicleBrain, WorldObjectVisual,
    corpse_drops::CorpseDrops,
    world_items::{EnemyEquipment, PlayerEquipment, WorldItems},
};
use super::player_grapple::PlayerGrapple;
use crate::actor_contact_history::ActorContactHistory;
use crate::presentation::SourceHudState;
use crate::character_pose::SimulationPose;
use crate::{
    camera_heading::{CameraHeading, CameraSaveState},
    content::CharacterId,
    enemy_combat::{CombatDirector, CombatSaveState, ComboState},
    enemy_life::EnemyDeath,
    enemy_reaction::EnemyReaction,
    impact_effects::ImpactEffects,
    player_heading::PlayerHeading,
    player_life::PlayerLives,
    modern_controls::{ModernInputMemory, PlayerModernInputMemories},
    stage13_drop::Stage13Drop,
    stage_visual::{ModelFragmentVisual, GroundItemVisual, MissileVisual},
    telemetry::Telemetry,
    world_collision::{CollisionSaveState, WorldCollision},
};
use super::world_effects::WorldEffects;
use bevy::prelude::*;
use std::collections::{HashMap, VecDeque};
#[path = "checkpoint_coop.rs"]
mod coop;
#[path = "issue_context.rs"]
mod issue_context;
pub use issue_context::issue_context;

pub const ISSUE_CHECKPOINT_LIMIT: usize = 8;



/// Full in-session snapshots retained independently of the player's F5 slot.
/// The report JSON is diagnostic context, not a serialized GameSnapshot.
#[derive(Resource, Default)]
pub struct IssueCheckpoints {
    entries: VecDeque<IssueCheckpoint>,
}
struct IssueCheckpoint {
    id: String,
    stage: String,
    snapshot: Box<GameSnapshot>,
}
impl IssueCheckpoints {
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|entry|entry.id.as_str())
    }
}

pub fn capture_issue_checkpoint(world: &mut World, id: &str) -> Result<(), String> {
    if id.trim().is_empty() { return Err("issue checkpoint needs an ID".into()); }
    let stage=world.get_resource::<crate::content::StageBlueprint>()
        .ok_or("issue checkpoint needs a loaded stage")?.stage_id.as_str().to_owned();
    let snapshot=Box::new(GameSnapshot::capture(world)?);
    world.init_resource::<IssueCheckpoints>();
    let mut checkpoints=world.resource_mut::<IssueCheckpoints>();
    checkpoints.entries.retain(|entry|entry.id!=id);
    checkpoints.entries.push_back(IssueCheckpoint {id:id.to_owned(),stage,snapshot});
    while checkpoints.entries.len()>ISSUE_CHECKPOINT_LIMIT {checkpoints.entries.pop_front();}
    Ok(())
}

/// Explicit developer restore, without consuming or replacing the F5 snapshot.
///Cross-stage restore requires its saved validated source recipe. Legacy
///snapshots without that owner retain the original same-stage boundary.
pub fn restore_issue_checkpoint(world: &mut World, id: &str) -> Result<(), String> {
    let (stage,snapshot)=world.get_resource::<IssueCheckpoints>()
        .and_then(|checkpoints|checkpoints.entries.iter().find(|entry|entry.id==id))
        .map(|entry|(entry.stage.clone(),entry.snapshot.clone()))
        .ok_or_else(||format!("issue checkpoint {id} is not retained"))?;
    let current=world.get_resource::<crate::content::StageBlueprint>()
        .ok_or("issue checkpoint restore needs a loaded stage")?.stage_id.as_str();
    if current!=stage {
        let saved=snapshot.stage_entry.as_ref().ok_or_else(||format!("issue checkpoint is for stage {stage}, current stage is {current}; saved source recipe absent"))?;
        if saved.stage().as_str()!=stage{return Err("issue checkpoint label disagrees with its saved source recipe".into())}
        if !world.contains_resource::<crate::stage_entry::StageEntrySource>(){return Err("issue checkpoint cross-stage restore has no configured source".into())}
    }
    snapshot.restore(world)
}

#[derive(Resource, Default)]
pub struct QuickSave {
    saved: Option<Box<GameSnapshot>>,
    pub status: String,
    smoke_save_at: Option<u64>,
    smoke_load_at: Option<u64>,
    smoke_loaded: bool,
    smoke_save_requested: bool,
    smoke_load_requested: bool,
}

impl QuickSave {
    pub fn smoke(save_at: u64, load_at: u64) -> Self {
        Self {
            smoke_save_at: Some(save_at),
            smoke_load_at: Some(load_at),
            ..Default::default()
        }
    }
}

#[derive(Clone)]
struct SavedActor {
    original: Entity,
    slot: ActorSlot,
    contacts: ActorContactHistory,
    region: super::actor_region_trigger::ActorRegionState,
    elevation: crate::actor_elevation::ActorElevation,
    character: CharacterId,
    simulation_pose: Option<SimulationPose>,
    fighter: Fighter,
    body: Body,
    player: Option<(PlayerStride, PlayerHeading, PlayerEquipment)>,
    contact_grace: Option<crate::player_contact_grace::PlayerContactGrace>,
    action_completion:Option<super::player_action_completion::PlayerActionCompletion>,
    action_audio:Option<super::player_action_audio::PlayerActionAudio>,
    enemy: Option<(EnemyBrain, ComboState, EnemyEquipment)>,
    startup: Option<EnemyStartupAction>,
    source_playback: Option<crate::source_action_playback::SourceActionPlayback>,
    scripted_playback: Option<super::scripted_movement_owner::ScriptedActorPlayback>,
    scripted_swing:Option<crate::actor_swing_marker::ActorSwingMarker>,
    carry_state:Option<super::actor_carry_state::ActorCarryState>,
    turn_intent:Option<crate::actor_turn_intent::ActorTurnIntent>,
    ordinary_drop:Option<super::ordinary_airborne_drop::OrdinaryDropState>,
    vulkan_planning: Option<crate::vulkan_planning::VulkanPlanningState>,
    vulkan_runtime: Option<crate::vulkan_runtime::VulkanRuntime>,
    jet_runtime: Option<super::jet_native_controller::JetRuntime>,
    npc_hit_feedback: Option<super::npc_hit_feedback::NpcHitFeedback>,
    pending_npc_reaction: Option<super::npc_action_state::PendingNpcReaction>,
    jet_flight: Option<super::jet_native_controller::JetFlightState>,
    jet_actions: Option<crate::jet_ground_movement::JetActionState>,
    jet_movement: Option<crate::jet_ground_movement::JetMovementState>,
    close_attack: Option<crate::vulkan_close_attack::CloseAttackState>,
    electrical_contact: Option<crate::vulkan_runtime::ElectricalContactState>,
    player_contact_counter: Option<crate::vulkan_runtime::PlayerContactCounter>,
    vehicle: Option<VehicleBrain>,
    reaction: Option<EnemyReaction>,
    death: Option<EnemyDeath>,
    drop: Option<Stage13Drop>,
    guard_hit: bool,
    hud_name: Option<HudName>,
    displayed_health: Option<HudDisplayedHealth>,
    mounted: Option<MountedRider>,
}

#[derive(Clone)]
struct SavedBike {
    original: Entity,
    slot: ActorSlot,
    contacts: ActorContactHistory,
    region: super::actor_region_trigger::ActorRegionState,
    elevation: crate::actor_elevation::ActorElevation,
    body: Body,
    bike: BikeActor,
    playback: super::scripted_movement_owner::ScriptedActorPlayback,
    swing:crate::actor_swing_marker::ActorSwingMarker,
    integrity:super::bike_integrity::BikeIntegrity,
    feedback:super::npc_hit_feedback::NpcHitFeedback,
    audio:Option<super::bike_audio::BikeAudioState>,
    profile:Option<super::bike_profile::BikeProfileState>,
    turn_intent:Option<crate::actor_turn_intent::ActorTurnIntent>,
    contact_credit:Option<crate::bike_contact_credit::BikeContactCredit>,
    carry_state:Option<super::actor_carry_state::ActorCarryState>,
}

#[derive(Clone)]
struct GameSnapshot {
    phase:GamePhase,
    pending_phase:Option<GamePhase>,
    terminal_session:Option<crate::post_game_host::PostGameSession>,
    finale:Option<crate::finale_host::Snapshot>,
    campaign_scene:Option<crate::campaign_scene_host::Snapshot>,
    render_offsets:Option<crate::cinematic_render_offsets::RenderOffsets>,
    player_content:Option<crate::player_content::LoadedPlayerContent>,
    stage_entry:Option<crate::stage_entry::LoadedStageEntry>,
    ///Accepted execution capability, not a copied derived plan or a stage fallback.
    static_pipeline_active:bool,
    environment_controls:Option<super::actor_environment_suffix::EnvironmentControls>,
    static_scene_rows:Option<super::static_scene_rows::StaticSceneRows>,
    frame_geometry:Option<super::cached_actor_geometry::ActorFrameGeometry>,
    pose_pool:super::actor_pose_pool::ActorPosePool,
    action_metadata: Option<crate::character_visual::action_metadata::ActionMetadata>,
    campaign_route: crate::campaign_route::CampaignRoute,
    script_gates: Option<crate::script_gate_runtime::ScriptGateRuntime>,
    run: StageRun,
    stage21: Option<crate::stage21_object_host::Stage21ObjectHost>,
    stage72_motion: Option<crate::stage72_motion::Stage72MotionHost>,
    subway: Option<crate::stage41_host::Stage41Host>,
    sequence_objects: Option<crate::scripted_object_runtime::SequenceObjects>,
    scene_update_order:Option<super::scene_update_order::SceneUpdateOrder>,
    cryo_chambers: Option<crate::cryo_chamber_host::CryoChamberRuntime>,
    subway_carry: Option<crate::stage41_host::SubwayCarry>,
    slots: ActorSlots,
    items: WorldItems,
    audio: Option<crate::game_audio::AudioSaveState>,
    shared_stage_audio: Option<super::vulkan_bootstrap::SharedStageAudio>,
    rails: super::rail_weapon::ExtractedRails,
    lives: crate::player_life::SoloLifeCheckpoint,
    partner: Option<coop::Partner>,
    difficulty: crate::damage::Difficulty,
    intent: PlayerIntent,
    modern_input: ModernInputMemory,
    grapple: PlayerGrapple,
    enemy_grab: super::enemy_grab::EnemyGrab,
    target_selection: TargetSelection,
    player_aim: crate::player_aim::PlayerAim,
    action_trails: crate::action_trails::ActionTrails,
    actor_names: ActorNameRegistry,
    player_hud_displayed: i16,
    pose: PlayerPoseBeforeUpdate,
    effects: ImpactEffects,
    world_effects: WorldEffects,
    corpse_drops: CorpseDrops,
    camera: CameraSaveState,
    sky_presentation: Option<crate::sky_visual::SkyPresentationState>,
    collision: CollisionSaveState,
    combat: CombatSaveState,
    god_mode: bool,
    actors: Vec<SavedActor>,
    bikes: Vec<SavedBike>,
    props: Vec<(Entity,Prop)>,
    objects: Vec<WorldObjectVisual>,
}

impl GameSnapshot {
    fn capture(world: &World) -> Result<Self, String> {
        let partner = coop::Partner::capture(world)?;
        //Legacy headless fixtures lack State; normal runtime records the real phase.
        let phase=world.get_resource::<State<GamePhase>>().map_or(GamePhase::Playing,|phase|*phase.get());
        let pending_phase=world.get_resource::<NextState<GamePhase>>().and_then(|next|match next{
            NextState::Pending(next)|NextState::PendingIfDifferent(next)=>Some(*next),NextState::Unchanged=>None,
        });
        let terminal_session=crate::post_game_host::capture_checkpoint_session(world,pending_phase.unwrap_or(phase))?;
        let finale=crate::finale_host::capture_checkpoint(world)?;
        let campaign_scene=crate::campaign_scene_host::capture_checkpoint(world)?;
        if let Some(loaded)=world.get_resource::<crate::player_content::LoadedPlayerContent>() {
            if !world.contains_resource::<crate::player_content::PlayerContentSource>() {
                return Err("loaded player content has no runtime source for checkpoint restore".into());
            }
            if world.get_resource::<crate::content::SelectedPlayer>().map(|p|p.0)!=Some(loaded.player())
                ||world.get_resource::<crate::content::MotionProfile>().map(|p|p.player_character())!=Some(loaded.player()) {
                return Err("selected player and loaded CPU content disagree".into());
            }
            let character=crate::player_configuration::PlayerConfiguration::from_selection(loaded.player())?.character();
            if world.iter_entities().filter(|e|e.contains::<Player>() && e.get::<ActorSlot>()==Some(&ActorSlot(0))).any(|e|e.get::<CharacterId>()!=Some(&character)) {
                return Err("player actor and loaded CPU content disagree".into());
            }
        }
        if let Some(loaded)=world.get_resource::<crate::stage_entry::LoadedStageEntry>() {
            if !world.contains_resource::<crate::stage_entry::StageEntrySource>() {
                return Err("loaded stage recipe has no configured restore source".into());
            }
            if loaded.stage()!=&world.resource::<crate::content::StageBlueprint>().stage_id {
                return Err("loaded stage recipe and active stage disagree".into());
            }
        }
        let mut actors = Vec::new();
        let mut bikes = Vec::new();
        let mut props = Vec::new();
        let mut objects = Vec::new();
        for entity in world.iter_entities() {
            if let Some(fighter) = entity.get::<Fighter>() {
                let slot = *entity.get::<ActorSlot>().ok_or("fighter has no actor slot")?;
                let character = *entity.get::<CharacterId>().ok_or("fighter has no character")?;
                let body = *entity.get::<Body>().ok_or("fighter has no body")?;
                let player = entity.get::<Player>().map(|_| {
                    Ok::<_, String>((
                        *entity.get::<PlayerStride>().ok_or("player has no stride")?,
                        *entity.get::<PlayerHeading>().ok_or("player has no heading")?,
                        entity.get::<PlayerEquipment>().ok_or("player has no equipment")?.clone(),
                    ))
                }).transpose()?;
                let enemy = entity.get::<Enemy>().map(|_| {
                    Ok::<_, String>((
                        *entity.get::<EnemyBrain>().ok_or("enemy has no brain")?,
                        *entity.get::<ComboState>().ok_or("enemy has no combo state")?,
                        *entity.get::<EnemyEquipment>().ok_or("enemy has no equipment")?,
                    ))
                }).transpose()?;
                let contact_grace = entity.get::<crate::player_contact_grace::PlayerContactGrace>().copied();
                let action_completion=entity.get::<super::player_action_completion::PlayerActionCompletion>().copied();
                if player.is_some()!=action_completion.is_some(){return Err("snapshot completion owner differs from actor role".into())}
                if player.is_some() != contact_grace.is_some() {
                    return Err("player contact-grace owner does not match actor role".into());
                }
                actors.push(SavedActor {
                    original: entity.id(), slot, character, fighter: *fighter, body,
                    contacts:*entity.get::<ActorContactHistory>().ok_or("actor has no canonical contact history")?,
                    region:*entity.get::<super::actor_region_trigger::ActorRegionState>().ok_or("actor has no region state")?,
                    elevation:*entity.get::<crate::actor_elevation::ActorElevation>().ok_or("actor has no canonical elevation")?,
                    simulation_pose: entity.get::<SimulationPose>().cloned(),
                    player, enemy, contact_grace,action_completion,
                    action_audio:entity.get::<super::player_action_audio::PlayerActionAudio>().copied(),
                    startup: entity.get::<EnemyStartupAction>().copied(),
                    source_playback: entity.get::<crate::source_action_playback::SourceActionPlayback>().cloned(),
                    scripted_playback: entity.get::<super::scripted_movement_owner::ScriptedActorPlayback>().cloned(),
                    scripted_swing:entity.get::<crate::actor_swing_marker::ActorSwingMarker>().copied(),
                    carry_state:entity.get::<super::actor_carry_state::ActorCarryState>().copied(),
                    turn_intent:entity.get::<crate::actor_turn_intent::ActorTurnIntent>().copied(),
                    ordinary_drop:entity.get::<super::ordinary_airborne_drop::OrdinaryDropState>().copied(),
                    vulkan_planning: entity.get::<crate::vulkan_planning::VulkanPlanningState>().cloned(),
                    vulkan_runtime: entity.get::<crate::vulkan_runtime::VulkanRuntime>().cloned(),
                    jet_runtime: entity.get::<super::jet_native_controller::JetRuntime>().copied(),
                    npc_hit_feedback: entity.get::<super::npc_hit_feedback::NpcHitFeedback>().copied(),
                    pending_npc_reaction: entity.get::<super::npc_action_state::PendingNpcReaction>().cloned(),
                    jet_flight: entity.get::<super::jet_native_controller::JetFlightState>().copied(),
                    jet_actions: entity.get::<crate::jet_ground_movement::JetActionState>().copied(),
                    jet_movement: entity.get::<crate::jet_ground_movement::JetMovementState>().copied(),
                    close_attack: entity.get::<crate::vulkan_close_attack::CloseAttackState>().copied(),
                    electrical_contact: entity.get::<crate::vulkan_runtime::ElectricalContactState>().copied(),
                    player_contact_counter: entity.get::<crate::vulkan_runtime::PlayerContactCounter>().copied(),
                    vehicle: entity.get::<VehicleBrain>().copied(),
                    reaction: entity.get::<EnemyReaction>().copied(),
                    death: entity.get::<EnemyDeath>().copied(),
                    drop: entity.get::<Stage13Drop>().copied(),
                    guard_hit: entity.contains::<GuardHit>(),
                    hud_name: entity.get::<HudName>().cloned(),
                    displayed_health: entity.get::<HudDisplayedHealth>().copied(),
                    mounted: entity.get::<MountedRider>().copied(),
                });
            } else if let Some(bike) = entity.get::<BikeActor>() {
                bikes.push(SavedBike {
                    original: entity.id(),
                    slot: *entity.get::<ActorSlot>().ok_or("bike has no actor slot")?,
                    contacts:*entity.get::<ActorContactHistory>().ok_or("bike has no canonical contact history")?,
                    region:*entity.get::<super::actor_region_trigger::ActorRegionState>().ok_or("bike has no region state")?,
                    elevation:*entity.get::<crate::actor_elevation::ActorElevation>().ok_or("bike has no canonical elevation")?,
                    body: *entity.get::<Body>().ok_or("bike has no body")?,
                    bike: *bike,
                    playback:entity.get::<super::scripted_movement_owner::ScriptedActorPlayback>().ok_or("bike has no canonical playback")?.clone(),
                    swing:*entity.get::<crate::actor_swing_marker::ActorSwingMarker>().ok_or("bike has no scripted marker owner")?,
                    integrity:*entity.get::<super::bike_integrity::BikeIntegrity>().ok_or("bike has no actual integrity owner")?,
                    audio:entity.get::<super::bike_audio::BikeAudioState>().copied(),
                    profile:entity.get::<super::bike_profile::BikeProfileState>().copied(),
                    turn_intent:entity.get::<crate::actor_turn_intent::ActorTurnIntent>().copied(),
                    contact_credit:entity.get::<crate::bike_contact_credit::BikeContactCredit>().copied(),
                    carry_state:entity.get::<super::actor_carry_state::ActorCarryState>().copied(),
                    feedback:*entity.get::<super::npc_hit_feedback::NpcHitFeedback>().ok_or("bike has no actual contact feedback owner")?,
                });
            } else if let Some(prop) = entity.get::<Prop>() {
                props.push((entity.id(),prop.clone()));
            } else if let Some(object) = entity.get::<WorldObjectVisual>() {
                objects.push(*object);
            }
        }
        coop::validate_players(world.get_resource(), partner.is_some(),
            actors.iter().filter(|actor| actor.player.is_some()).map(|a| (a.slot, a.character)))?;
        Ok(Self {
            partner, phase,pending_phase,terminal_session,finale,campaign_scene,
            render_offsets:world.get_resource::<crate::cinematic_render_offsets::RenderOffsets>().cloned(),
            player_content:world.get_resource::<crate::player_content::LoadedPlayerContent>().cloned(),
            stage_entry:world.get_resource::<crate::stage_entry::LoadedStageEntry>().cloned(),
            static_pipeline_active:world.contains_resource::<super::static_frame_pipeline::StaticFramePlan>(),
            environment_controls:world.get_resource::<super::actor_environment_suffix::EnvironmentControls>().cloned(),
            static_scene_rows:world.get_resource::<super::static_scene_rows::StaticSceneRows>().cloned(),
            frame_geometry:world.get_resource::<super::cached_actor_geometry::ActorFrameGeometry>().cloned(),
            pose_pool:world.get_resource::<super::actor_pose_pool::ActorPosePool>().cloned().unwrap_or_default(),
            action_metadata:world.get_resource::<crate::character_visual::CharacterAssets>().map(|assets|assets.saved_action_metadata()),
            campaign_route: *world.resource::<crate::campaign_route::CampaignRoute>(),
            script_gates: world.get_resource::<crate::script_gate_runtime::ScriptGateRuntime>().cloned(),
            run: world.resource::<StageRun>().clone(),
            stage21: world.get_resource::<crate::stage21_object_host::Stage21ObjectHost>().cloned(),
            stage72_motion: world.get_resource::<crate::stage72_motion::Stage72MotionHost>().copied(),
            subway: world.get_resource::<crate::stage41_host::Stage41Host>().cloned(),
            sequence_objects:world.get_resource::<crate::scripted_object_runtime::SequenceObjects>().cloned(),
            scene_update_order:world.get_resource::<super::scene_update_order::SceneUpdateOrder>().cloned(),
            cryo_chambers:world.get_resource::<crate::cryo_chamber_host::CryoChamberRuntime>().cloned(),
            subway_carry: world.get_resource::<crate::stage41_host::SubwayCarry>().copied(),
            slots: *world.resource::<ActorSlots>(),
            items: world.resource::<WorldItems>().clone(),
            shared_stage_audio: world.get_resource::<super::vulkan_bootstrap::SharedStageAudio>().cloned(),
            audio: world.get_resource::<crate::game_audio::GameAudio>().map(|audio|
                audio.save_state_with_pending(world.get_resource::<crate::game_audio::SoundCueQueue>()
                    .map_or(&[][..],|cues|cues.pending()))),
            rails: world.resource::<super::rail_weapon::ExtractedRails>().clone(),
            difficulty: world.get_resource::<crate::damage::DamageRules>()
                .map_or_else(Default::default, |rules| rules.difficulty()),
            lives: crate::player_life::SoloLifeCheckpoint::capture(
                world.resource::<PlayerLives>().get(crate::game::PlayerSlot::FIRST),
                world.resource::<crate::player_life::PlayerRunTerminal>()),
            intent: *world.resource::<PlayerIntents>().get(PlayerSlot::FIRST),
            modern_input: *world.resource::<PlayerModernInputMemories>().get(PlayerSlot::FIRST),
            grapple: world.resource::<PlayerGrapple>().clone(),
            enemy_grab: world.resource::<super::enemy_grab::EnemyGrab>().clone(),
            target_selection: *world.resource::<crate::game::PlayerTargetSelections>().get(crate::game::PlayerSlot::FIRST),
            player_aim: *world.resource::<crate::player_aim::PlayerAim>(),
            action_trails: world.resource::<crate::action_trails::ActionTrails>().clone(),
            actor_names: world.resource::<ActorNameRegistry>().clone(),
            player_hud_displayed: world.resource::<SourceHudState>().displayed_health(),
            pose: *world.resource::<PlayerPosesBeforeUpdate>().get(PlayerSlot::FIRST),
            effects: world.resource::<ImpactEffects>().clone(),
            world_effects: world.resource::<WorldEffects>().clone(),
            corpse_drops: world.resource::<CorpseDrops>().clone(),
            camera: world.resource::<CameraHeading>().save_state(),
            sky_presentation:world.get_resource::<crate::sky_visual::SkyPresentationState>().copied(),
            collision: world.resource::<WorldCollision>().save_state(),
            combat: world.resource::<CombatDirector>().save_state(),
            god_mode: world.resource::<DevStart>().god_mode,
            actors, bikes, props, objects,
        })
    }

    fn restore(&self, world: &mut World)->Result<(),String> {
        if self.campaign_scene.is_some(){return Err("campaign scene restore requires complete accepted disk-domain transaction".into())}
        //Resume ending ownership in Cleared first, including saved pending menu
        //intent; it will request Title through actual lifecycle after commit.
        let target_phase=if self.finale.is_some(){GamePhase::Cleared}else{self.pending_phase.unwrap_or(self.phase)};
        crate::post_game_host::validate_checkpoint_session(world,target_phase,self.terminal_session.as_ref())?;
        if let Some(host)=&self.stage21{let identities=self.props.iter().map(|(entity,_)|(*entity,*entity)).collect();host.clone().remap_prop_entities(&identities)?;}

        if let Some(rows)=&self.static_scene_rows{rows.validate(self.scene_update_order.as_ref().ok_or("sparse snapshot missing scene index")?)?;}

        //Validate all new owner references BEFORE destructive restoration.
        if self.action_metadata.is_some() && !world.contains_resource::<crate::character_visual::CharacterAssets>() {
            return Err("snapshot action metadata has no character asset owner".into());
        }
        let saved_stage=self.stage_entry.as_ref().map(|entry|entry.stage().clone())
            .unwrap_or_else(||world.resource::<crate::content::StageBlueprint>().stage_id.clone());
        //A saved recipe reconstructs its own target controller plan. Legacy
        //active snapshots instead require their existing actual content plan.
        if self.static_pipeline_active&&self.stage_entry.is_none(){
            let plan=world.get_resource::<super::ordinary_actor_capability::ActorControllerPlan>()
                .ok_or("active static checkpoint lacks its actual controller plan")?;
            if plan.stage()!=&saved_stage{return Err("active static checkpoint controller plan stage differs".into())}
        }
        if let Some(order)=&self.scene_update_order{
            if order.stage()!=&saved_stage{return Err("scene order snapshot differs from its saved stage recipe".into())}
            let identities=self.props.iter().map(|(entity,_)|(*entity,*entity)).collect();
            order.clone().remap_entities(&identities)?;
        }
        //The saved RNG/carry recipe may differ from the current same-stage entry.
        //Reconstruct and validate its base map/controller/render owners first.
        let devices = self.partner.as_ref().map(|_| coop::devices(world)).transpose()?;
        let prepared_stage=if let Some(saved)=&self.stage_entry {
            Some(crate::stage_entry::prepare_snapshot_baseline(world,saved)?)
        } else {None};
        let prepared_finale=if let Some(saved)=&self.finale{
            Some(crate::finale_host::prepare_restore(world,saved,&self.items,&self.world_effects,self.combat,self.render_offsets.as_ref().ok_or("finale checkpoint lacks retained render table")?)?)
        }else{None};
        //Prepare actual saved CPU banks BEFORE despawning any live actor.
        //Legacy headless fixtures without a content identity retain their existing path.
        let prepared_content=if let Some(saved)=self.player_content.as_ref().filter(|_| self.partner.is_none()) {
            if saved.stage()!=&saved_stage {
                return Err("snapshot player content differs from its saved stage recipe".into());
            }
            let source=world.get_resource::<crate::player_content::PlayerContentSource>()
                .ok_or("snapshot player content has no runtime load source")?;
            Some(source.prepare_snapshot(saved,self.action_metadata.ok_or("snapshot player content has no final metadata")?)?)
        }else{None};
        if self.difficulty != crate::damage::Difficulty::Normal
            && prepared_stage.is_none() && prepared_content.is_none()
            && !world.contains_resource::<crate::damage::DamageRules>()
        {
            return Err("snapshot difficulty has no runtime damage owner".into());
        }
        crate::finale_host::cancel_accepted_transition(world)?;
        let current: Vec<_> = world.iter_entities()
            .filter(|entity| entity.contains::<Fighter>()
                || entity.contains::<BikeActor>()
                || entity.contains::<Prop>()
                || entity.contains::<WorldObjectVisual>()
                || entity.contains::<GroundItemVisual>()
                || entity.contains::<MissileVisual>()
                || entity.contains::<ModelFragmentVisual>())
            .map(|entity| entity.id())
            .collect();
        world.init_resource::<super::actor_pose_pool::ActorPosePool>();
        world.remove_resource::<crate::player_motion::SecondaryPlayerMotion>();
        world.remove_resource::<super::player_session::SessionPlayers>();
        for entity in current { world.despawn(entity); }
        let restored_stage_render=if let Some(prepared)=prepared_stage {
            Some(prepared.install(world)?)
        } else {None};
        world.insert_resource(self.pose_pool.clone());

        if let Some(content)=prepared_content {content.install(world);}
        else if let Some(metadata)=self.action_metadata {
            world.resource_mut::<crate::character_visual::CharacterAssets>().restore_action_metadata(metadata);
        }
        if let Some(mut rules) = world.get_resource_mut::<crate::damage::DamageRules>() {
            rules.set_difficulty(self.difficulty);
        }
        *world.resource_mut::<StageRun>() = self.run.clone();
        if let Some(host)=self.stage72_motion {world.insert_resource(host);} else {world.remove_resource::<crate::stage72_motion::Stage72MotionHost>();}
        if let Some(host) = &self.subway { world.insert_resource(host.clone()); }
        if let Some(objects)=&self.sequence_objects {world.insert_resource(objects.clone());}
        if let Some(cryo)=&self.cryo_chambers {world.insert_resource(cryo.clone());} else {world.remove_resource::<crate::cryo_chamber_host::CryoChamberRuntime>();}
        if let Some(carry) = self.subway_carry { world.insert_resource(carry); }
        *world.resource_mut::<ActorSlots>() = self.slots;
        *world.resource_mut::<WorldItems>() = self.items.clone();
        if let Some(audio) = &self.shared_stage_audio {
            world.insert_resource(audio.clone());
        } else {
            world.remove_resource::<super::vulkan_bootstrap::SharedStageAudio>();
        }
        if let Some(mut cues)=world.get_resource_mut::<crate::game_audio::SoundCueQueue>() {cues.clear_pending();}
        if let (Some(saved),Some(mut audio))=(&self.audio,world.get_resource_mut::<crate::game_audio::GameAudio>()) {
            audio.restore_state(saved);
        }
        *world.resource_mut::<super::rail_weapon::ExtractedRails>() = self.rails.clone();
        let (restored_lives,restored_terminal)=self.lives.restore_solo();
        // Exclusive World publication joins both canonical owners before return.
        world.insert_resource(restored_lives);
        world.insert_resource(restored_terminal);
        *world.resource_mut::<PlayerPosesBeforeUpdate>() = PlayerPosesBeforeUpdate::from_solo(self.pose);
        *world.resource_mut::<ImpactEffects>() = self.effects.clone();
        *world.resource_mut::<WorldEffects>() = self.world_effects.clone();
        *world.resource_mut::<CorpseDrops>() = self.corpse_drops.clone();
        *world.resource_mut::<PlayerIntents>() = PlayerIntents::from_solo(self.intent);
        *world.resource_mut::<crate::campaign_route::CampaignRoute>() = self.campaign_route;
        if let Some(host) = &self.script_gates { world.insert_resource(host.clone()); }
        else { world.remove_resource::<crate::script_gate_runtime::ScriptGateRuntime>(); }
        *world.resource_mut::<PlayerModernInputMemories>() = PlayerModernInputMemories::from_solo(self.modern_input);
        *world.resource_mut::<PlayerGrapple>() = self.grapple.clone();
        *world.resource_mut::<super::enemy_grab::EnemyGrab>() = self.enemy_grab.clone();
        *world.resource_mut::<crate::game::PlayerTargetSelections>() = crate::game::PlayerTargetSelections::from_solo(self.target_selection);
        *world.resource_mut::<crate::player_aim::PlayerAim>() = self.player_aim;
        *world.resource_mut::<crate::action_trails::ActionTrails>() = self.action_trails.clone();
        *world.resource_mut::<ActorNameRegistry>() = self.actor_names.clone();
        world.insert_resource(SourceHudState::new(self.player_hud_displayed));
        if let Some(partner) = &self.partner {
            world.insert_resource(devices.expect("paired devices admitted before restoration"));
            partner.install(world, self.player_hud_displayed);
        } else {
            world.remove_resource::<crate::game::InputAssignments>();
        }
        world.resource_mut::<CameraHeading>().load_state(self.camera);
        if let Some(sky)=self.sky_presentation {world.insert_resource(sky);} else {world.remove_resource::<crate::sky_visual::SkyPresentationState>();}
        world.resource_mut::<WorldCollision>().load_state(&self.collision);
        world.resource_mut::<CombatDirector>().load_state(self.combat);
        //Baseline preparation merged stage headers; saved live table wins.
        if let Some(offsets)=&self.render_offsets{world.insert_resource(offsets.clone());}
        world.resource_mut::<DevStart>().god_mode = self.god_mode;

        let mut replacement = HashMap::new();
        for actor in &self.actors {
            let new = if let Some((stride, heading, equipment)) = &actor.player {
                world.spawn((
                    Player, actor.slot, actor.contacts, actor.region, actor.elevation, actor.character, actor.fighter, actor.body,
                    *stride, *heading, equipment.clone(),
                )).id()
            } else if let Some((brain, combo, equipment)) = &actor.enemy {
                world.spawn((
                    Enemy, actor.slot, actor.contacts, actor.region, actor.elevation, actor.character, actor.fighter, actor.body,
                    *brain, *combo, *equipment,
                )).id()
            } else {
                unreachable!("saved fighter is neither player nor enemy")
            };
            if let Some(completion)=actor.action_completion{world.entity_mut(new).insert(completion);}
            if let Some(grace) = actor.contact_grace {
                world.entity_mut(new).insert(grace);
            }
            replacement.insert(actor.original, new);
        }
        for saved in &self.bikes {
            let mut bike = saved.bike;
            bike.rider = replacement.get(&bike.rider).copied().unwrap_or(bike.rider);
            let new = world.spawn((
                saved.slot, saved.contacts, saved.region, saved.elevation, CharacterId::Bike, saved.body, bike, saved.playback.clone(), saved.swing, saved.integrity, saved.feedback,
            )).id();
            if let Some(value)=saved.audio{world.entity_mut(new).insert(value);}
            if let Some(value)=saved.profile{world.entity_mut(new).insert(value);}
            if let Some(value)=saved.turn_intent{world.entity_mut(new).insert(value);}
            if let Some(value)=saved.contact_credit{world.entity_mut(new).insert(value);}
            if let Some(value)=saved.carry_state{world.entity_mut(new).insert(value);}
            replacement.insert(saved.original, new);
        }
        for actor in &self.actors {
            let entity = replacement[&actor.original];
            let mut entity = world.entity_mut(entity);
            if let Some(pose) = &actor.simulation_pose { entity.insert(pose.clone()); }
            if let Some(audio)=actor.action_audio{entity.insert(audio);}
            if let Some(startup) = actor.startup { entity.insert(startup); }
            if let Some(playback) = &actor.source_playback { entity.insert(playback.clone()); }
            if let Some(playback) = &actor.scripted_playback { entity.insert(playback.clone()); }
            if let Some(marker)=actor.scripted_swing{entity.insert(marker);}
            if let Some(state)=actor.carry_state{entity.insert(state);}
            if let Some(state)=actor.turn_intent{entity.insert(state);}
            if let Some(state)=actor.ordinary_drop{entity.insert(state);}
            if let Some(planning) = &actor.vulkan_planning { entity.insert(planning.clone()); }
            if let Some(runtime) = &actor.vulkan_runtime { entity.insert(runtime.clone()); }
            if let Some(runtime) = actor.jet_runtime { entity.insert(runtime); }
            if let Some(feedback) = actor.npc_hit_feedback { entity.insert(feedback); }
            if let Some(pending) = &actor.pending_npc_reaction {
                let mut pending=pending.clone();
                if let Some(reaction)=&mut pending.new_reaction {
                    reaction.owner=reaction.owner.map(|owner|replacement.get(&owner).copied().unwrap_or(owner));
                }
                entity.insert(pending);
            }
            if let Some(flight) = actor.jet_flight { entity.insert(flight); }
            if let Some(actions) = actor.jet_actions { entity.insert(actions); }
            if let Some(movement) = actor.jet_movement { entity.insert(movement); }
            if let Some(close) = actor.close_attack { entity.insert(close); }
            if let Some(contact) = actor.electrical_contact { entity.insert(contact); }
            if let Some(counter) = actor.player_contact_counter { entity.insert(counter); }
            if let Some(vehicle) = actor.vehicle { entity.insert(vehicle); }
            if let Some(mut reaction) = actor.reaction {
                reaction.owner = reaction.owner.map(|owner|replacement.get(&owner).copied().unwrap_or(owner));
                entity.insert(reaction);
            }
            if let Some(death) = actor.death { entity.insert(death); }
            if let Some(drop) = actor.drop { entity.insert(drop); }
            if let Some(name) = &actor.hud_name { entity.insert(name.clone()); }
            if let Some(displayed) = actor.displayed_health { entity.insert(displayed); }
            if actor.guard_hit { entity.insert(GuardHit); }
            if let Some(mut mounted) = actor.mounted {
                mounted.bike = replacement.get(&mounted.bike).copied().unwrap_or(mounted.bike);
                entity.insert(mounted);
            }
        }
        //Restored pending selections are real saved state, not lost command
        //queues. Publish them before the first pose/render observer.
        for entity in replacement.values().copied(){
            super::npc_action_state::PendingNpcReaction::publish(world,entity);
        }
        for (old,prop) in &self.props {let entity=world.spawn(prop.clone()).id();replacement.insert(*old,entity);}
        if let Some(host)=&self.stage21{let mut host=host.clone();host.remap_prop_entities(&replacement)?;world.insert_resource(host);}else{world.remove_resource::<crate::stage21_object_host::Stage21ObjectHost>();}
        if let Some(order)=&self.scene_update_order{
            let mut order=order.clone();order.remap_entities(&replacement)?;world.insert_resource(order);
        }else{world.remove_resource::<super::scene_update_order::SceneUpdateOrder>();}
        if let Some(rows)=&self.static_scene_rows{
            rows.validate(world.get_resource::<super::scene_update_order::SceneUpdateOrder>().ok_or("restored sparse scene index missing")?)?;
            world.insert_resource(rows.clone());
        }else{world.remove_resource::<super::static_scene_rows::StaticSceneRows>();}
        for object in &self.objects { world.spawn(*object); }

        if let Some(controls)=&self.environment_controls{world.insert_resource(controls.clone());}else{world.remove_resource::<super::actor_environment_suffix::EnvironmentControls>();}
        if let Some(cache)=&self.frame_geometry{world.insert_resource(cache.remapped(&replacement));}
        else{world.remove_resource::<super::cached_actor_geometry::ActorFrameGeometry>();}
        world.insert_resource(self.roster(|id| replacement[&id]));
        //All saved canonical owners/references now exist. Derive only services,
        //never replay fresh row claims, reset timers or begin_stage.
        if prepared_finale.is_none(){super::restored_stage_services::rebuild(world,self.static_pipeline_active)?;}
        else{world.remove_resource::<super::static_frame_pipeline::StaticFramePlan>();}
        crate::post_game_host::request_checkpoint_restore_from_phase(world,self.phase,target_phase,self.terminal_session.clone());
        if let Some(finale)=prepared_finale{
            //Don't paint/replace the cinematic bank with stage73 presentation.
            //Invalidate old binding so a later ordinary entry cannot reuse it.
            world.remove_resource::<crate::stage_render_binding::StageRenderBinding>();
            crate::finale_host::queue_restore(world,finale,self.audio.clone());
        }else if let Some(render)=restored_stage_render {render.apply(world)?;}
        let restored_tick=world.resource::<StageRun>().ticks;
        if let Some(mut telemetry)=world.get_resource_mut::<Telemetry>() {
            telemetry.begin_ordinary_decision_epoch(restored_tick,"snapshot_restore");
        }
        Ok(())
    }
}

/// F5/F9 operate on a live state snapshot. F6 toggles the playtest invulnerability
/// switch, which is kept separate from the original PC life rules.
pub fn handle_hotkeys(world: &mut World) {
    if world.get_resource::<crate::modern_menu::MenuState>().is_some_and(|m| m.binding_input_active()) { return; }
    let (key_save,key_load,god)={let keys=world.resource::<ButtonInput<KeyCode>>();
        (keys.just_pressed(KeyCode::F5),keys.just_pressed(KeyCode::F9),
        (keys.just_pressed(KeyCode::F6)||keys.just_pressed(KeyCode::KeyG))&&!world.get_resource::<crate::modern_menu::MenuState>().is_some_and(|m|m.capture||m.wait_for_release))};
    let tick=world.resource::<StageRun>().ticks;
    let(save,load)={let quick=world.resource::<QuickSave>();
        (key_save||quick.smoke_save_at.is_some_and(|at|tick>=at&&!quick.smoke_save_requested),key_load||quick.smoke_load_at.is_some_and(|at|tick>=at&&!quick.smoke_load_requested&&!quick.smoke_loaded))};
    if god{
        let enabled={let mut dev=world.resource_mut::<DevStart>();dev.god_mode=!dev.god_mode;dev.god_mode};
        if let Some(mut telemetry)=world.get_resource_mut::<Telemetry>(){telemetry.record_event(tick,"god_mode",if enabled{"on"}else{"off"});}
        world.resource_mut::<QuickSave>().status=format!("GOD MODE {}",if enabled{"ON"}else{"OFF"});
    }
    if save{match checkpoint_controller::request_quick_save(world){
        Ok(_)=>world.resource_mut::<QuickSave>().smoke_save_requested=true,
        Err(reason)=>{world.resource_mut::<QuickSave>().status=format!("SAVE REJECTED: {reason}");}
    }}
    if load{match checkpoint_controller::request_quick_load(world){Ok(_)=>world.resource_mut::<QuickSave>().smoke_load_requested=true,Err(reason)=>world.resource_mut::<QuickSave>().status=format!("LOAD REJECTED: {reason}")}}
}



























#[path="checkpoint_actor_materialization.rs"]
mod checkpoint_actor_materialization;

#[path = "checkpoint_actor_records.rs"]
mod checkpoint_actor_records;

#[path="checkpoint_wire.rs"]
pub(crate) mod checkpoint_wire;
#[path="checkpoint_file_store.rs"]
pub(crate) mod checkpoint_file_store;

#[path="checkpoint_domain.rs"]
mod checkpoint_domain;
#[path="checkpoint_io_worker.rs"]
pub(crate) mod checkpoint_io_worker;
#[path="checkpoint_io_resource.rs"]
pub(crate) mod checkpoint_io_resource;
#[path="checkpoint_restore.rs"]
mod checkpoint_restore;

#[path="checkpoint_domain_publication.rs"]
mod checkpoint_domain_publication;

#[path="checkpoint_controller.rs"]
pub(crate) mod checkpoint_controller;
pub(crate) use checkpoint_controller::{CheckpointControllerPlugin,RestoreSupport,request_issue_checkpoint,request_issue_restore,request_quit};




