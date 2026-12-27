//!Complete typed wire ENCODE for the simulation snapshot. This is not a loader.
//!All source-owned immutable data stays behind validated content descriptors.
use crate::game::{PlayerIntents, PlayerSlot};
use super::checkpoint_actor_records::{ActorSnapshot, BikeSnapshot};
use super::*;
use crate::game::checkpoint_objects::{
    CheckpointObjectWriter, CheckpointObjects, ObjectKind, SavedObjectId,
};
use serde::{Deserialize, Serialize};

pub(super) const SNAPSHOT_WIRE_VERSION: u32 = 4;
pub(super) const COOP_VERSION: u32 = 5;
fn required_option<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
fn required_value<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<T, D::Error> { T::deserialize(d) }
///Absent is solely legacy v1. Versions2/3 require an explicit value, including null.
///Keeping legacy absent on reserialization preserves envelope snapshot_bytes.
#[derive(Default)]
pub(super) enum CampaignField { #[default] LegacyAbsent, Present(Option<crate::campaign_scene_host::Snapshot>) }
impl CampaignField {
 fn absent(&self)->bool{matches!(self,Self::LegacyAbsent)}
 pub(super) fn get(&self)->Option<&crate::campaign_scene_host::Snapshot>{match self{Self::Present(s)=>s.as_ref(),Self::LegacyAbsent=>None}}
 pub(super) fn into_value(self)->Option<crate::campaign_scene_host::Snapshot>{match self{Self::Present(s)=>s,Self::LegacyAbsent=>None}}
}
impl Serialize for CampaignField {fn serialize<S:serde::Serializer>(&self,s:S)->Result<S::Ok,S::Error>{match self{Self::Present(value)=>value.serialize(s),Self::LegacyAbsent=>s.serialize_none()}}}
impl<'de> Deserialize<'de> for CampaignField {fn deserialize<D:serde::Deserializer<'de>>(d:D)->Result<Self,D::Error>{Ok(Self::Present(Option::deserialize(d)?))}}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GameSnapshotWire {
    pub(super) schema_version: u32,
    pub(super) object_ids: CheckpointObjects,
    ///Logical cues remain state even when no audio playback owner exists.
    #[serde(deserialize_with = "required_option")]
    pub(super) audio_without_device: Option<crate::game_audio::AudioSaveState>,
    pub(super) phase: GamePhase,
    #[serde(deserialize_with = "required_option")]
    pub(super) pending_phase: Option<GamePhase>,
    #[serde(deserialize_with = "required_option")]
    pub(super) terminal_session: Option<crate::post_game_host::PostGameSession>,
    #[serde(deserialize_with = "required_option")]
    pub(super) finale: Option<crate::finale_host::Snapshot>,
    #[serde(default, skip_serializing_if="CampaignField::absent")]
    pub(super) campaign_scene: CampaignField,
    #[serde(deserialize_with = "required_option")]
    pub(super) render_offsets: Option<crate::cinematic_render_offsets::RenderOffsets>,
    #[serde(deserialize_with = "required_option")]
    pub(super) player_content: Option<crate::player_content::SavedPlayerContent>,
    #[serde(deserialize_with = "required_option")]
    pub(super) stage_entry: Option<crate::stage_entry::SavedStageEntry>,
    pub(super) static_pipeline_active: bool,
    #[serde(deserialize_with = "required_option")]
    pub(super) environment_controls:
        Option<crate::game::actor_environment_suffix::EnvironmentSnapshot>,
    #[serde(deserialize_with = "required_option")]
    pub(super) static_scene_rows: Option<crate::game::static_scene_rows::StaticRowsSnapshot>,
    #[serde(deserialize_with = "required_option")]
    pub(super) frame_geometry:
        Option<crate::game::cached_actor_geometry::FrameGeometrySnapshot<SavedObjectId>>,
    pub(super) pose_pool: crate::game::actor_pose_pool::ActorPosePool,
    #[serde(deserialize_with = "required_option")]
    pub(super) action_metadata: Option<crate::character_visual::action_metadata::ActionMetadata>,
    pub(super) campaign_route: crate::campaign_route::CampaignRoute,
    #[serde(deserialize_with = "required_option")]
    pub(super) script_gates: Option<crate::script_gate_runtime::ScriptGateSnapshot>,
    pub(super) run: StageRun,
    #[serde(deserialize_with = "required_option")]
    pub(super) stage21: Option<crate::stage21_object_host::Stage21Snapshot<SavedObjectId>>,
    #[serde(deserialize_with = "required_option")]
    pub(super) stage72_motion: Option<crate::stage72_motion::Stage72MotionHost>,
    #[serde(deserialize_with = "required_option")]
    pub(super) subway: Option<crate::stage41_host::Stage41Snapshot>,
    #[serde(deserialize_with = "required_option")]
    pub(super) sequence_objects: Option<crate::scripted_object_runtime::SequenceObjectsSnapshot>,
    #[serde(deserialize_with = "required_option")]
    pub(super) scene_update_order:
        Option<crate::game::scene_update_order::SceneOrderSnapshot<SavedObjectId>>,
    #[serde(deserialize_with = "required_option")]
    pub(super) cryo_chambers: Option<crate::cryo_chamber_host::CryoSnapshot>,
    #[serde(deserialize_with = "required_option")]
    pub(super) subway_carry: Option<crate::stage41_host::SubwayCarry>,
    pub(super) slots: ActorSlots,
    pub(super) items: WorldItems,
    #[serde(deserialize_with = "required_option")]
    pub(super) audio: Option<crate::game_audio::AudioSaveState>,
    #[serde(deserialize_with = "required_option")]
    pub(super) shared_stage_audio: Option<crate::game::vulkan_bootstrap::SharedStageAudio>,
    pub(super) rails: crate::game::rail_weapon::ExtractedRails,
    pub(super) lives: crate::player_life::SoloLifeCheckpoint,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) partner: Option<super::coop::Partner>,
    #[serde(default, skip_serializing_if = "crate::campaign_state::difficulty_is_normal")]
    pub(super) difficulty: crate::damage::Difficulty,
    pub(super) intent: PlayerIntent,
    pub(super) modern_input: ModernInputMemory,
    pub(super) grapple: crate::game::player_grapple::SavedGrapples,
    //Transparent Option-backed resources otherwise accept a missing field.
    #[serde(deserialize_with = "required_value")]
    pub(super) enemy_grab: crate::game::enemy_grab::SavedEnemyGrabs,
    pub(super) target_selection: TargetSelection,
    pub(super) player_aim: crate::player_aim::PlayerAim,
    pub(super) action_trails: crate::action_trails::ActionTrails,
    pub(super) actor_names: crate::game::checkpoint_actor_names::ActorNamesSnapshot,
    pub(super) player_hud_displayed: i16,
    pub(super) pose: PlayerPoseBeforeUpdate,
    pub(super) effects: ImpactEffects,
    pub(super) world_effects: crate::game::world_effects::WorldEffectsSnapshot,
    pub(super) corpse_drops: crate::game::corpse_drops::CorpseDropsSnapshot,
    pub(super) camera: CameraSaveState,
    #[serde(deserialize_with = "required_option")]
    pub(super) sky_presentation: Option<crate::sky_visual::SkyPresentationState>,
    pub(super) collision: CollisionSaveState,
    pub(super) combat: CombatSaveState,
    pub(super) god_mode: bool,
    pub(super) actors: Vec<ActorSnapshot<SavedObjectId>>,
    pub(super) bikes: Vec<BikeSnapshot<SavedObjectId>>,
    pub(super) props: Vec<(SavedObjectId, Prop)>,
    pub(super) objects: Vec<WorldObjectVisual>,
}
impl GameSnapshotWire {
    ///Caller must first flush deferred commands and admit the capture boundary.
    ///The readonly borrow prevents simulation changes between capture and encode.
    pub(super) fn capture(world: &World) -> Result<Self, String> {
        if world.get_resource::<crate::game::enemy_fire::PendingShots>().is_some_and(|q| !q.0.is_empty()) {
            return Err("enemy shots are still queued inside a simulation tick; retry checkpoint at the tick boundary".into());
        }
        if world.get_resource::<crate::player_jump::SpecialMotionContacts>().is_some_and(|q| !q.0.is_empty()) {
            return Err("player map contacts are still queued inside a simulation tick; retry checkpoint at the tick boundary".into());
        }
        crate::stage_entry::checkpoint_capture_ready(world)?;
        crate::finale_host::checkpoint_capture_ready(world)?;
        crate::campaign_scene_host::checkpoint_capture_ready(world)?;
        if world.contains_resource::<crate::post_game_host::PendingCheckpointRestore>() {
            return Err("checkpoint restore is still being published; retry after the transition".into());
        }
        let snapshot = GameSnapshot::capture(world)?;
        Self::from_snapshot(&snapshot, world)
    }
    ///The snapshot must have just been captured from this unchanged World.
    ///Do not use this on an old in-session snapshot after its actors have retired.
    pub(super) fn from_snapshot(snapshot: &GameSnapshot, world: &World) -> Result<Self, String> {
        //Exhaustive destructuring intentionally makes newly added runtime fields
        //a compiler error until their wire representation is explicitly chosen.
        let GameSnapshot {
            phase,
            pending_phase,
            terminal_session,
            finale,
            campaign_scene,
            render_offsets,
            player_content,
            stage_entry,
            static_pipeline_active,
            environment_controls,
            static_scene_rows,
            frame_geometry,
            pose_pool,
            action_metadata,
            campaign_route,
            script_gates,
            run,
            stage21,
            stage72_motion,
            subway,
            sequence_objects,
            scene_update_order,
            cryo_chambers,
            subway_carry,
            slots,
            items,
            audio,
            shared_stage_audio,
            rails,
            lives,
            partner,
            difficulty,
            intent,
            modern_input,
            grapple,
            enemy_grab,
            target_selection,
            player_aim,
            action_trails,
            actor_names,
            player_hud_displayed,
            pose,
            effects,
            world_effects,
            corpse_drops,
            camera,
            sky_presentation,
            collision,
            combat,
            god_mode,
            actors,
            bikes,
            props,
            objects,
        } = snapshot;
        let mut writer = CheckpointObjectWriter::new(world);
        for actor in actors {
            writer.add_live(actor.original, ObjectKind::Actor { slot: actor.slot })?;
        }
        for bike in bikes {
            writer.add_live(bike.original, ObjectKind::Actor { slot: bike.slot })?;
        }
        for (entity, _) in props {
            writer.add_live(*entity, ObjectKind::Prop)?;
        }
        //Visit every reference only after every live payload has an identity.
        let actors = actors
            .iter()
            .map(|actor| ActorSnapshot::from_saved(actor, &mut |entity| writer.reference(entity)))
            .collect::<Result<Vec<_>, String>>()?;
        let bikes = bikes
            .iter()
            .map(|bike| BikeSnapshot::from_saved(bike, &mut |entity| writer.reference(entity)))
            .collect::<Result<Vec<_>, String>>()?;
        let props = props
            .iter()
            .map(|(entity, prop)| Ok((writer.reference(*entity)?, prop.clone())))
            .collect::<Result<Vec<_>, String>>()?;
        let frame_geometry = frame_geometry
            .as_ref()
            .map(|owner| owner.snapshot_with_ids(|entity| writer.reference(entity)))
            .transpose()?;
        let stage21 = stage21
            .as_ref()
            .map(|owner| owner.snapshot_with_ids(|entity| writer.reference(entity)))
            .transpose()?;
        let scene_update_order = scene_update_order
            .as_ref()
            .map(|owner| owner.snapshot_with_ids(|entity| writer.reference(entity)))
            .transpose()?;
        let object_ids = writer.finish()?;
        let audio_without_device = if audio.is_none() {
            world
                .get_resource::<crate::game_audio::SoundCueQueue>()
                .map(|queue| {
                    crate::game_audio::GameAudio::empty(false)
                        .save_state_with_pending(queue.pending())
                })
        } else {
            None
        };
        Ok(Self {
            schema_version: if partner.is_some() { COOP_VERSION } else { SNAPSHOT_WIRE_VERSION },
            object_ids,
            audio_without_device,
            phase: (*phase).clone(),
            pending_phase: (*pending_phase).clone(),
            terminal_session: (*terminal_session).clone(),
            finale: (*finale).clone(),
            campaign_scene:CampaignField::Present((*campaign_scene).clone()),
            render_offsets: (*render_offsets).clone(),
            player_content: player_content
                .as_ref()
                .map(|owner| owner.checkpoint_descriptor()),
            stage_entry: stage_entry
                .as_ref()
                .map(|owner| owner.checkpoint_descriptor())
                .transpose()?,
            static_pipeline_active: (*static_pipeline_active).clone(),
            environment_controls: environment_controls
                .as_ref()
                .map(|owner| owner.checkpoint_value())
                .transpose()?,
            static_scene_rows: static_scene_rows
                .as_ref()
                .map(|owner| owner.checkpoint_value())
                .transpose()?,
            frame_geometry,
            pose_pool: (*pose_pool).clone(),
            action_metadata: (*action_metadata).clone(),
            campaign_route: (*campaign_route).clone(),
            script_gates: script_gates.as_ref().map(|owner| owner.checkpoint_value()),
            run: (*run).clone(),
            stage21,
            stage72_motion: (*stage72_motion).clone(),
            subway: subway
                .as_ref()
                .map(|owner| owner.checkpoint_value())
                .transpose()?,
            sequence_objects: sequence_objects
                .as_ref()
                .map(|owner| owner.checkpoint_value())
                .transpose()?,
            scene_update_order,
            cryo_chambers: cryo_chambers
                .as_ref()
                .map(|owner| owner.checkpoint_value())
                .transpose()?,
            subway_carry: (*subway_carry).clone(),
            slots: (*slots).clone(),
            items: (*items).clone(),
            audio: (*audio).clone(),
            shared_stage_audio: (*shared_stage_audio).clone(),
            rails: (*rails).clone(),
            lives: (*lives).clone(),
            partner: (*partner).clone(),
            difficulty: *difficulty,
            intent: (*intent).clone(),
            modern_input: (*modern_input).clone(),
            grapple: crate::game::player_grapple::SavedGrapples::capture(grapple, partner.is_some()),
            enemy_grab: crate::game::enemy_grab::SavedEnemyGrabs::capture(enemy_grab, partner.is_some()),
            target_selection: (*target_selection).clone(),
            player_aim: (*player_aim).clone(),
            action_trails: (*action_trails).clone(),
            actor_names: actor_names.checkpoint_value()?,
            player_hud_displayed: (*player_hud_displayed).clone(),
            pose: (*pose).clone(),
            effects: (*effects).clone(),
            world_effects: world_effects.checkpoint_value()?,
            corpse_drops: corpse_drops.checkpoint_value(),
            camera: (*camera).clone(),
            sky_presentation: (*sky_presentation).clone(),
            collision: (*collision).clone(),
            combat: (*combat).clone(),
            god_mode: (*god_mode).clone(),
            actors,
            bikes,
            props,
            objects: (*objects).clone(),
        })
    }
    ///Only format/table/audio exclusivity checks; this is NOT restore preflight.
    ///The loader still must validate every payload/reference/content capability.
    pub(super) fn validate_format_and_ids(&self) -> Result<(), String> {
        if self.partner.is_some() != (self.schema_version == COOP_VERSION) {
            return Err("checkpoint version and co-op participant count differ".into());
        }
        match (self.schema_version,&self.campaign_scene) {
            (1,CampaignField::LegacyAbsent)|(2|3|SNAPSHOT_WIRE_VERSION|COOP_VERSION,CampaignField::Present(_))=>{},
            _=>return Err("unsupported snapshot version or missing required campaign_scene field".into()),
        }
        for actor in &self.actors {
            actor.validate_contact_grace(self.schema_version)?;
            actor.validate_action_completion(self.schema_version)?;
        }
        let phase=self.pending_phase.unwrap_or(self.phase);
        if self.campaign_scene.get().is_some() != (phase==GamePhase::Cinematic) {
            return Err("campaign scene owner and Cinematic phase must agree".into());
        }
        if self.finale.is_some() && self.campaign_scene.get().is_some(){return Err("checkpoint has two exclusive cinematic owners".into())}
        if self.audio.is_some() && self.audio_without_device.is_some() {
            return Err("snapshot contains duplicate audio-owner and no-device audio state".into());
        }
        self.object_ids.validate()
    }
}


