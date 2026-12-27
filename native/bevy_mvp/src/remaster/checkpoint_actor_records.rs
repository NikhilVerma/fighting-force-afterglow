//!Complete detached actor records. The full envelope owns graph/content admission.
use super::*;
use crate::enemy_reaction::{
    BikeActorSnapshot, EnemyReactionSnapshot, MountedRiderSnapshot, PendingNpcReactionSnapshot,
};
use serde::{Deserialize, Serialize};
fn required_option<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}

/// Missing only in wire versions1/2, whose runtime had no player grace owner.
/// Retain absence on re-encoding so old envelope byte counts remain valid.
#[derive(Default)]
pub(super) enum ContactGraceField {
    #[default]
    LegacyAbsent,
    Present(Option<crate::player_contact_grace::PlayerContactGrace>),
}
impl ContactGraceField {
    fn absent(&self) -> bool { matches!(self, Self::LegacyAbsent) }
}
impl Serialize for ContactGraceField {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::LegacyAbsent => serializer.serialize_none(),
            Self::Present(value) => value.serialize(serializer),
        }
    }
}
impl<'de> Deserialize<'de> for ContactGraceField {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Self::Present(Option::deserialize(deserializer)?))
    }
}
#[derive(Default)]
pub(super) enum ActionCompletionField {
    #[default]
    LegacyAbsent,
    Present(Option<crate::game::player_action_completion::PlayerActionCompletion>),
}
impl ActionCompletionField {
    fn absent(&self) -> bool { matches!(self, Self::LegacyAbsent) }
}
impl Serialize for ActionCompletionField {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::LegacyAbsent => serializer.serialize_none(),
            Self::Present(value) => value.serialize(serializer),
        }
    }
}
impl<'de> Deserialize<'de> for ActionCompletionField {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Self::Present(Option::deserialize(deserializer)?))
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, bound(deserialize = "Id: Deserialize<'de>"))]
pub(super) struct ActorSnapshot<Id> {
    pub(super) original: Id,
    pub(super) slot: ActorSlot,
    pub(super) contacts: ActorContactHistory,
    pub(super) region: crate::game::actor_region_trigger::ActorRegionState,
    pub(super) elevation: crate::actor_elevation::ActorElevation,
    pub(super) character: CharacterId,
    #[serde(deserialize_with = "required_option")]
    pub(super) simulation_pose: Option<SimulationPose>,
    pub(super) fighter: Fighter,
    pub(super) body: Body,
    #[serde(deserialize_with = "required_option")]
    pub(super) player: Option<(PlayerStride, PlayerHeading, PlayerEquipment)>,
    #[serde(default, skip_serializing_if = "ContactGraceField::absent")]
    pub(super) contact_grace: ContactGraceField,
    #[serde(default,skip_serializing_if="ActionCompletionField::absent")]
    pub(super) action_completion:ActionCompletionField,
    #[serde(deserialize_with = "required_option")]
    pub(super) action_audio: Option<crate::game::player_action_audio::PlayerActionAudio>,
    #[serde(deserialize_with = "required_option")]
    pub(super) enemy: Option<(EnemyBrain, ComboState, EnemyEquipment)>,
    #[serde(deserialize_with = "required_option")]
    pub(super) startup: Option<EnemyStartupAction>,
    #[serde(deserialize_with = "required_option")]
    pub(super) source_playback: Option<crate::source_action_playback::SourceActionPlayback>,
    #[serde(deserialize_with = "required_option")]
    pub(super) scripted_playback:
        Option<crate::game::scripted_movement_owner::ScriptedActorPlayback>,
    #[serde(deserialize_with = "required_option")]
    pub(super) scripted_swing: Option<crate::actor_swing_marker::ActorSwingMarker>,
    #[serde(deserialize_with = "required_option")]
    pub(super) carry_state: Option<crate::game::actor_carry_state::ActorCarryState>,
    #[serde(deserialize_with = "required_option")]
    pub(super) turn_intent: Option<crate::actor_turn_intent::ActorTurnIntent>,
    #[serde(deserialize_with = "required_option")]
    pub(super) ordinary_drop: Option<crate::game::ordinary_airborne_drop::OrdinaryDropState>,
    #[serde(deserialize_with = "required_option")]
    pub(super) vulkan_planning: Option<crate::vulkan_planning::VulkanPlanningState>,
    #[serde(deserialize_with = "required_option")]
    pub(super) vulkan_runtime: Option<crate::vulkan_runtime::VulkanRuntime>,
    #[serde(deserialize_with = "required_option")]
    pub(super) jet_runtime: Option<crate::game::jet_native_controller::JetRuntime>,
    #[serde(deserialize_with = "required_option")]
    pub(super) npc_hit_feedback: Option<crate::game::npc_hit_feedback::NpcHitFeedback>,
    #[serde(deserialize_with = "required_option")]
    pub(super) pending_npc_reaction: Option<PendingNpcReactionSnapshot<Id>>,
    #[serde(deserialize_with = "required_option")]
    pub(super) jet_flight: Option<crate::game::jet_native_controller::JetFlightState>,
    #[serde(deserialize_with = "required_option")]
    pub(super) jet_actions: Option<crate::jet_ground_movement::JetActionState>,
    #[serde(deserialize_with = "required_option")]
    pub(super) jet_movement: Option<crate::jet_ground_movement::JetMovementState>,
    #[serde(deserialize_with = "required_option")]
    pub(super) close_attack: Option<crate::vulkan_close_attack::CloseAttackState>,
    #[serde(deserialize_with = "required_option")]
    pub(super) electrical_contact: Option<crate::vulkan_runtime::ElectricalContactState>,
    #[serde(deserialize_with = "required_option")]
    pub(super) player_contact_counter: Option<crate::vulkan_runtime::PlayerContactCounter>,
    #[serde(deserialize_with = "required_option")]
    pub(super) vehicle: Option<VehicleBrain>,
    #[serde(deserialize_with = "required_option")]
    pub(super) reaction: Option<EnemyReactionSnapshot<Id>>,
    #[serde(deserialize_with = "required_option")]
    pub(super) death: Option<EnemyDeath>,
    #[serde(deserialize_with = "required_option")]
    pub(super) drop: Option<Stage13Drop>,
    pub(super) guard_hit: bool,
    #[serde(deserialize_with = "required_option")]
    pub(super) hud_name: Option<HudName>,
    #[serde(deserialize_with = "required_option")]
    pub(super) displayed_health: Option<HudDisplayedHealth>,
    #[serde(deserialize_with = "required_option")]
    pub(super) mounted: Option<MountedRiderSnapshot<Id>>,
}
impl<Id> ActorSnapshot<Id> {
    pub(super) fn validate_contact_grace(&self, version: u32) -> Result<(), String> {
        match (version, &self.contact_grace) {
            (1 | 2, ContactGraceField::LegacyAbsent) => Ok(()),
            (current, ContactGraceField::Present(value))
                if matches!(current,3|super::checkpoint_wire::SNAPSHOT_WIRE_VERSION|super::checkpoint_wire::COOP_VERSION)
                    && value.is_some() == self.player.is_some() => Ok(()),
            _ => Err("snapshot version or actor role disagrees with contact-grace field".into()),
        }
    }
    pub(super) fn validate_action_completion(&self,version:u32)->Result<(),String>{
        match(version,&self.action_completion){
            (1..=3,ActionCompletionField::LegacyAbsent)=>Ok(()),
            (super::checkpoint_wire::SNAPSHOT_WIRE_VERSION|super::checkpoint_wire::COOP_VERSION,ActionCompletionField::Present(value))if value.is_some()==self.player.is_some()=>Ok(()),
            _=>Err("snapshot version or actor role disagrees with action-completion field".into()),
        }
    }
    pub(super) fn from_saved(
        saved: &SavedActor,
        identify: &mut impl FnMut(Entity) -> Result<Id, String>,
    ) -> Result<Self, String> {
        Ok(Self {
            original: identify(saved.original)?,
            slot: saved.slot.clone(),
            contacts: saved.contacts.clone(),
            region: saved.region.clone(),
            elevation: saved.elevation.clone(),
            character: saved.character.clone(),
            simulation_pose: saved.simulation_pose.clone(),
            fighter: saved.fighter.clone(),
            body: saved.body.clone(),
            player: saved.player.clone(),
            contact_grace: ContactGraceField::Present(saved.contact_grace),
            action_completion:ActionCompletionField::Present(saved.action_completion),
            action_audio: saved.action_audio.clone(),
            enemy: saved.enemy.clone(),
            startup: saved.startup.clone(),
            source_playback: saved.source_playback.clone(),
            scripted_playback: saved.scripted_playback.clone(),
            scripted_swing: saved.scripted_swing.clone(),
            carry_state: saved.carry_state.clone(),
            turn_intent: saved.turn_intent.clone(),
            ordinary_drop: saved.ordinary_drop.clone(),
            vulkan_planning: saved.vulkan_planning.clone(),
            vulkan_runtime: saved.vulkan_runtime.clone(),
            jet_runtime: saved.jet_runtime.clone(),
            npc_hit_feedback: saved.npc_hit_feedback.clone(),
            pending_npc_reaction: saved
                .pending_npc_reaction
                .as_ref()
                .map(|value| value.snapshot_with_ids(&mut *identify))
                .transpose()?,
            jet_flight: saved.jet_flight.clone(),
            jet_actions: saved.jet_actions.clone(),
            jet_movement: saved.jet_movement.clone(),
            close_attack: saved.close_attack.clone(),
            electrical_contact: saved.electrical_contact.clone(),
            player_contact_counter: saved.player_contact_counter.clone(),
            vehicle: saved.vehicle.clone(),
            reaction: saved
                .reaction
                .as_ref()
                .map(|value| value.snapshot_with_ids(&mut *identify))
                .transpose()?,
            death: saved.death.clone(),
            drop: saved.drop.clone(),
            guard_hit: saved.guard_hit.clone(),
            hud_name: saved.hud_name.clone(),
            displayed_health: saved.displayed_health.clone(),
            mounted: saved
                .mounted
                .as_ref()
                .map(|value| value.snapshot_with_ids(&mut *identify))
                .transpose()?,
        })
    }
    ///Detached values only: no component insertion or source-data preparation.
    pub(super) fn into_saved(
        self,
        resolve: &mut impl FnMut(Id) -> Result<Entity, String>,
    ) -> Result<SavedActor, String> {
        let contact_grace = match self.contact_grace {
            ContactGraceField::LegacyAbsent => self.player.is_some().then(Default::default),
            ContactGraceField::Present(value) => {
                if value.is_some() != self.player.is_some() {
                    return Err("snapshot contact-grace owner does not match actor role".into());
                }
                value
            }
        };
        let action_completion=match self.action_completion{
            ActionCompletionField::LegacyAbsent=>self.player.is_some().then(Default::default),
            ActionCompletionField::Present(value)=>{if value.is_some()!=self.player.is_some(){return Err("snapshot action-completion owner differs from actor role".into())}value},
        };
        Ok(SavedActor {
            original: resolve(self.original)?,
            slot: self.slot,
            contacts: self.contacts,
            region: self.region,
            elevation: self.elevation,
            character: self.character,
            simulation_pose: self.simulation_pose,
            fighter: self.fighter,
            body: self.body,
            player: self.player,
            contact_grace,
            action_completion,
            action_audio: self.action_audio,
            enemy: self.enemy,
            startup: self.startup,
            source_playback: self.source_playback,
            scripted_playback: self.scripted_playback,
            scripted_swing: self.scripted_swing,
            carry_state: self.carry_state,
            turn_intent: self.turn_intent,
            ordinary_drop: self.ordinary_drop,
            vulkan_planning: self.vulkan_planning,
            vulkan_runtime: self.vulkan_runtime,
            jet_runtime: self.jet_runtime,
            npc_hit_feedback: self.npc_hit_feedback,
            pending_npc_reaction: self
                .pending_npc_reaction
                .map(|value| {
                    crate::game::npc_action_state::PendingNpcReaction::from_snapshot_with_ids(
                        value,
                        &mut *resolve,
                    )
                })
                .transpose()?,
            jet_flight: self.jet_flight,
            jet_actions: self.jet_actions,
            jet_movement: self.jet_movement,
            close_attack: self.close_attack,
            electrical_contact: self.electrical_contact,
            player_contact_counter: self.player_contact_counter,
            vehicle: self.vehicle,
            reaction: self
                .reaction
                .map(|value| EnemyReaction::from_snapshot_with_ids(value, &mut *resolve))
                .transpose()?,
            death: self.death,
            drop: self.drop,
            guard_hit: self.guard_hit,
            hud_name: self.hud_name,
            displayed_health: self.displayed_health,
            mounted: self
                .mounted
                .map(|value| MountedRider::from_snapshot_with_ids(value, &mut *resolve))
                .transpose()?,
        })
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, bound(deserialize = "Id: Deserialize<'de>"))]
pub(super) struct BikeSnapshot<Id> {
    pub(super) original: Id,
    pub(super) slot: ActorSlot,
    pub(super) contacts: ActorContactHistory,
    pub(super) region: crate::game::actor_region_trigger::ActorRegionState,
    pub(super) elevation: crate::actor_elevation::ActorElevation,
    pub(super) body: Body,
    pub(super) bike: BikeActorSnapshot<Id>,
    pub(super) playback: crate::game::scripted_movement_owner::ScriptedActorPlayback,
    pub(super) swing: crate::actor_swing_marker::ActorSwingMarker,
    pub(super) integrity: crate::game::bike_integrity::BikeIntegrity,
    pub(super) feedback: crate::game::npc_hit_feedback::NpcHitFeedback,
    #[serde(deserialize_with = "required_option")]
    pub(super) audio: Option<crate::game::bike_audio::BikeAudioState>,
    #[serde(deserialize_with = "required_option")]
    pub(super) profile: Option<crate::game::bike_profile::BikeProfileState>,
    #[serde(deserialize_with = "required_option")]
    pub(super) turn_intent: Option<crate::actor_turn_intent::ActorTurnIntent>,
    #[serde(deserialize_with = "required_option")]
    pub(super) contact_credit: Option<crate::bike_contact_credit::BikeContactCredit>,
    #[serde(deserialize_with = "required_option")]
    pub(super) carry_state: Option<crate::game::actor_carry_state::ActorCarryState>,
}
impl<Id> BikeSnapshot<Id> {
    pub(super) fn from_saved(
        saved: &SavedBike,
        identify: &mut impl FnMut(Entity) -> Result<Id, String>,
    ) -> Result<Self, String> {
        Ok(Self {
            original: identify(saved.original)?,
            slot: saved.slot.clone(),
            contacts: saved.contacts.clone(),
            region: saved.region.clone(),
            elevation: saved.elevation.clone(),
            body: saved.body.clone(),
            bike: saved.bike.snapshot_with_ids(&mut *identify)?,
            playback: saved.playback.clone(),
            swing: saved.swing.clone(),
            integrity: saved.integrity.clone(),
            feedback: saved.feedback.clone(),
            audio: saved.audio.clone(),
            profile: saved.profile.clone(),
            turn_intent: saved.turn_intent.clone(),
            contact_credit: saved.contact_credit.clone(),
            carry_state: saved.carry_state.clone(),
        })
    }
    ///Detached values only: no component insertion or source-data preparation.
    pub(super) fn into_saved(
        self,
        resolve: &mut impl FnMut(Id) -> Result<Entity, String>,
    ) -> Result<SavedBike, String> {
        Ok(SavedBike {
            original: resolve(self.original)?,
            slot: self.slot,
            contacts: self.contacts,
            region: self.region,
            elevation: self.elevation,
            body: self.body,
            bike: BikeActor::from_snapshot_with_ids(self.bike, &mut *resolve)?,
            playback: self.playback,
            swing: self.swing,
            integrity: self.integrity,
            feedback: self.feedback,
            audio: self.audio,
            profile: self.profile,
            turn_intent: self.turn_intent,
            contact_credit: self.contact_credit,
            carry_state: self.carry_state,
        })
    }
}


