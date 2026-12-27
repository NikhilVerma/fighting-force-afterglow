//! An ordinary Bevy game loop. Original PC data supplies content; ECS owns gameplay state.
#[path="player_input_routing.rs"]
mod player_input_routing;
#[path="control_feedback.rs"]
pub(crate) mod control_feedback;
#[path="player_commands.rs"]
mod player_commands;
#[path = "prior_player_pose.rs"]
mod prior_player_pose;
use prior_player_pose::capture_player_pose;
pub use prior_player_pose::PlayerPoseBeforeUpdate;
pub(crate) use prior_player_pose::PlayerPosesBeforeUpdate;
#[path = "player_ground_action.rs"]
mod player_ground_action;
#[path="pickup_prompt.rs"]
pub(crate) mod pickup_prompt;
#[path = "player_action_selection.rs"]
mod player_action_selection;
#[path="npc_death.rs"]pub(crate) mod npc_death;
#[path="unarmed_npc_receiver.rs"]mod unarmed_npc_receiver;
#[path="player_action_audio.rs"]
pub(crate) mod player_action_audio;
#[path="parked_wheels.rs"]pub(crate) mod parked_wheels;
use crate::actor_contact_history::ActorContactHistory;
use crate::character_pose::SimulationPose;
use super::camera_heading::{CameraHeading, CameraSubject};
use super::bike_motion::{BikeAction, BikeKinematics, RiderAction};
use scripted_movement_owner::ScriptedActorPlayback;
use super::character_visual::CharacterAssets;
use super::content::{
    CharacterId, EnemyKind, EnemySpawn, MotionProfile, PropKind, RootStep, SpawnMotion,
    StartupActionClip,
    SpawnOpening, StageBlueprint,
};
#[path = "vehicle_shell_damage.rs"]
mod vehicle_shell_damage;
#[path = "prop_damage.rs"]
mod prop_damage;
#[path="explosive_prop_damage.rs"]
mod explosive_prop_damage;
#[path="security_door_response.rs"]
mod security_door_response;
#[path = "fixture_damage.rs"]
mod fixture_damage;
#[path="bottle_dispenser.rs"]
pub(super) mod bottle_dispenser;
#[path = "wall_gate_damage.rs"]
pub(super) mod wall_gate_damage;
#[path = "vending_damage.rs"]
pub(super) mod vending_damage;
#[path = "vulkan_life.rs"]
pub(super) mod vulkan_life;
#[path = "vulkan_native_controller.rs"]
pub(super) mod vulkan_native_controller;
#[path = "vulkan_native_host.rs"]
pub(super) mod vulkan_native_host;
#[path = "jet_bootstrap.rs"]
pub(super) mod jet_bootstrap;
#[path = "jet_native_host.rs"]
pub(super) mod jet_native_host;
#[path = "jet_native_schedule.rs"]
pub(super) mod jet_native_schedule;
#[path = "jet_animation_events.rs"]
pub(super) mod jet_animation_events;
#[path = "player_grab_entry.rs"]
mod player_grab_entry;
#[path = "npc_hit_feedback.rs"]
pub(super) mod npc_hit_feedback;
#[path = "npc_action_state.rs"]
pub(super) mod npc_action_state;
#[path = "scripted_recovery.rs"]
pub(super) mod scripted_recovery;
#[path = "scripted_npc_planner.rs"]
pub(super) mod scripted_npc_planner;

#[path = "ordinary_enemy_controller.rs"]
pub(super) mod ordinary_enemy_controller;
#[path = "ordinary_enemy_actions.rs"]
pub(super) mod ordinary_enemy_actions;
#[path = "ordinary_enemy_events.rs"]
pub(super) mod ordinary_enemy_events;
#[path = "bike_integrity.rs"]
pub(super) mod bike_integrity;
#[path = "scripted_weapon_world.rs"]
pub(super) mod scripted_weapon_world;
#[path = "scripted_ordinary_services.rs"]
pub(super) mod scripted_ordinary_services;
#[path = "scripted_ordinary_world.rs"]
pub(super) mod scripted_ordinary_world;
#[path = "scripted_ordinary_host.rs"]
pub(super) mod scripted_ordinary_host;
#[path = "scripted_reaction_world.rs"]
pub(super) mod scripted_reaction_world;
#[path = "scripted_ordinary_schedule.rs"]
pub(super) mod scripted_ordinary_schedule;


#[path = "incoming_npc_action.rs"]
mod incoming_npc_action;
#[path = "turnstile_token.rs"]
pub(super) mod turnstile_token;
#[path = "car_frame_motion.rs"]
pub(crate) mod car_frame_motion;
#[path = "vehicle_body_motion.rs"]
mod vehicle_body_motion;
#[path = "vehicle_body_response.rs"]
mod vehicle_body_response;
#[path = "vehicle_body_pair.rs"]
pub(crate) mod vehicle_body_pair;
#[path = "breakable_panel_response.rs"]
mod breakable_panel_response;
#[path = "furniture_damage.rs"]
mod furniture_damage;
#[path = "firebox_response.rs"]
mod firebox_response;
#[path = "actor_region_trigger.rs"]
pub(crate) mod actor_region_trigger;
#[path = "actor_turnstile_trigger.rs"]
mod actor_turnstile_trigger;


#[path = "npc_action_selection.rs"]
mod npc_action_selection;
#[path = "scripted_movement_owner.rs"]
pub(super) mod scripted_movement_owner;
#[path = "dedicated_grab_release.rs"]
mod dedicated_grab_release;
#[path = "jet_pickup_actions.rs"]
pub(super) mod jet_pickup_actions;
#[path = "jet_weapon_fire.rs"]
pub(super) mod jet_weapon_fire;
#[path = "jet_weapon_world.rs"]
pub(super) mod jet_weapon_world;
#[path = "jet_reaction_events.rs"]
pub(super) mod jet_reaction_events;
#[path = "jet_reaction_world.rs"]
pub(super) mod jet_reaction_world;
#[path = "jet_held_victim.rs"]
pub(super) mod jet_held_victim;
#[path = "jet_world.rs"]
pub(super) mod jet_world;
#[path = "jet_pair_actions.rs"]
pub(super) mod jet_pair_actions;
#[path = "jet_shared_actions.rs"]
pub(super) mod jet_shared_actions;
#[path = "jet_native_controller.rs"]
pub(super) mod jet_native_controller;
#[path="player_special_slam.rs"]
mod player_special_slam;
#[path = "effect_projectile_context.rs"]
pub(super) mod effect_projectile_context;
#[path = "world_effect_blast_host.rs"]
pub(super) mod world_effect_blast_host;
#[path = "vulkan_outgoing.rs"]
pub(super) mod vulkan_outgoing;
#[path = "vulkan_bootstrap.rs"]
pub(super) mod vulkan_bootstrap;
#[path = "corpse_drops.rs"]
mod corpse_drops;
#[path = "consumable_pickups.rs"]
mod consumable_pickups;
#[path = "dev_autoplay.rs"]
pub mod dev_autoplay;
#[path = "zeng_controller.rs"]
pub(super) mod zeng_controller;
#[path = "native_area_contact.rs"]
pub(super) mod native_area_contact;
#[path = "stage15_boss.rs"]
mod stage15_boss;
use corpse_drops::CorpseDrops;
use super::damage::{ContactResponse, DamageRules, FighterStats, HitAction};
use super::dev_input::InputScript;
use super::enemy_claims::{self, ClaimMode, Claimant};
use super::enemy_combat::{CombatDirector, ComboState, MeleeAction};
use super::enemy_held_combat;
use super::enemy_defense::{self, GuardContext};
use super::enemy_life::EnemyDeath;
use super::enemy_navigation;
use super::enemy_navigation::{EnemyMotion, MotionContext, Neighbor, Steering};
use super::enemy_reaction::{self, EnemyReaction, EnemyReactionClip};
use super::enemy_steering;
#[path = "enemy_targeting.rs"]
pub mod enemy_targeting;
use enemy_targeting::{EnemyTarget, EnemyTargetCatalog};
use super::fighter_separation::{self, MovingFighter, SeparationEvent};
use super::hit_reaction::{self, HitReaction};
use super::impact_effects::ImpactEffects;
use crate::jeep_impact::{JeepBreakState, JeepContact, JeepResponse};
use super::motion_math::MotionMath;
use super::object_contact::{
    CarBodyHit, CarBodyPhase, ContactShape, GateMotion, apply_car_body_contact,
    apply_stage11_gate_contact, route_gate_events,
};
use super::player_heading::PlayerHeading;
#[path = "enemy_grab.rs"]
pub mod enemy_grab;
#[path = "player_grapple.rs"]
pub mod player_grapple;
#[path="pair_link_projection.rs"]pub(crate) mod pair_link_projection;
use player_grapple::{GrapplePhase, PlayerGrapple};
#[path = "held_victim.rs"]
mod held_victim;
#[path = "player_hold_actions.rs"]
mod player_hold_actions;
use player_hold_actions::{AfterStrike, HeldStrike, HoldAction, HoldInput};
#[path = "forward_throw.rs"]
mod forward_throw;
use super::player_jump::{self, JumpState, SpecialMotionContacts};
use super::player_life::{LifeEvent, PlayerLives, PlayerRunTerminal};
use super::player_proximity;
pub use super::stage_flow::StageRun;
use super::stage_flow::{StageProgress, StageSection, advance_wave};
use super::stage13_hall::Stage13Hall;
use super::stage13_drop::{DropPhase, Stage13Drop};
use super::telemetry::{Telemetry, record_tick};
use super::vehicle_motion::VehicleMotion;
use super::world_collision::{FixedPoint, WorldCollision};
use fighting_force_pc_core::pc_actor_hud_name::ActorHudNames;
use fighting_force_pc_core::pc_player_pick2_drink::{DrinkFrameEffect, drink_frame_effect, pick2_drink_completion};
#[path = "held_item_actions.rs"]
pub mod held_item_actions;
#[path = "enemy_fire.rs"]
pub mod enemy_fire;
#[path = "projectile_map_contact.rs"]
pub mod projectile_map_contact;
#[path = "missile_runtime.rs"]
pub mod missile_runtime;
#[path = "world_effects.rs"]
pub mod world_effects;
use world_effects::WorldEffects;
#[path = "free_item_motion.rs"]
pub mod free_item_motion;
#[path = "world_items.rs"]
pub mod world_items;
#[path = "save_state.rs"]
pub mod save_state;
#[path = "checkpoint_clips.rs"]
mod checkpoint_clips;
#[path="rail_weapon.rs"]
pub mod rail_weapon;
#[path="issue_reporting.rs"]
pub mod issue_reporting;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use crate::game_audio::SoundCueQueue;
use fighting_force_pc_core::{
    pc_enemy_target::{ActorClaim, PlayerTarget},
    pc_actor_spawn, pc_audio, pc_combat_audio,
    pc_contact, pc_spawn_item,
    pc_player_grapple,
    pc_held_actor_follow::{self, HeldActor, Holder},
    pc_bike_contact::{self, BikeContactCandidate},
};
use fighting_force_pc_core::pc_player_attack_history::PlayerAttackHistory;
use fighting_force_pc_core::pc_breakable_box::{self, Event as BoxEvent, MetalBox};
use fighting_force_pc_core::pc_stage_gate_activation::GateEvent;
use fighting_force_pc_core::pc_score_awards::credited_kill_points;
use fighting_force_pc_core::pc_enemy_weapon::{self, HandWeapon, WeaponAction};
use held_item_actions::{ActionStart, LeftHandStart, begin_left_hand_action, begin_left_hand_use, begin_right_hand_throw, begin_right_hand_use};
use world_items::{EnemyEquipment, ItemLocation, PlayerEquipment, WorldItems};

#[derive(States, Default, Clone, Copy, Debug, Eq, PartialEq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GamePhase {
    #[default]
    Title,
    Playing,
    Paused,
    ///An authored campaign scene owns input/presentation; gameplay is suspended.
    Cinematic,
    Lost,
    Cleared,
}

#[path="paired_life_services.rs"]
pub(crate) mod paired_life_services;

#[path="player_actor.rs"]
pub(crate) mod player_actor;

#[path="player_action_completion.rs"]
pub(crate) mod player_action_completion;
#[path="player_stage_reset.rs"]
pub(crate) mod player_stage_reset;
#[derive(Component)]
#[require(player_action_completion::PlayerActionCompletion)]
#[require(crate::actor_contact_effect::ActorContactEffect,player_action_audio::PlayerActionAudio,crate::player_contact_grace::PlayerContactGrace)]
pub struct Player;
#[derive(Component)]
#[require(npc_hit_feedback::NpcHitFeedback,npc_action_state::PendingNpcReaction)]
#[require(crate::actor_turn_intent::ActorTurnIntent)]
pub struct Enemy;
#[derive(Component)]
struct GuardHit;
#[derive(Component, Clone, Copy)]
pub struct Fighter {
    pub health: i32,
    pub maximum_health: i32,
    pub hit_total: i16,
    /// PC actor +0x8a: object-break units converted to score at stage exit.
    pub bonus_tokens: i16,
    /// PC actor +0x81: last damage source, used when a death awards score.
    pub last_damage_from: Option<u8>,
    pub stats: FighterStats,
    pub facing: Vec2,
    pub stagger: f32,
    pub attack: Option<Attack>,
}
#[derive(Component, Clone, Copy)]
#[component(on_insert=missile_target_lifetime::forget_on_insert,on_despawn=missile_target_lifetime::retain_on_despawn)]
pub struct Body {
    pub position: Vec2,
    pub source_position: super::world_collision::FixedPoint,
    pub separation_radius: f32,
    pub velocity: Vec2,
}
/// Original actor update order. Slot zero is the local player; the PC
/// allocator `0042cab0` gives enemies the lowest free slot from 2 through 7.
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq)]
#[require(ActorContactHistory,crate::actor_elevation::ActorElevation,actor_region_trigger::ActorRegionState,actor_carry_state::ActorCarryState)]
pub struct ActorSlot(pub u8);

/// The PC keeps reciprocal actor-slot links at +0x58 while a rider is on
/// type-51 BIKE. Keep the gameplay relationship as ECS entities and retain
/// source slots only at the PC trace boundary.
#[derive(Component, Clone, Copy)]
pub struct MountedRider {
    pub bike: Entity,
    pub bike_slot: ActorSlot,

}

#[derive(Component, Clone, Copy, Debug)]
#[require(npc_hit_feedback::NpcHitFeedback)]
#[require(crate::actor_turn_intent::ActorTurnIntent,crate::bike_contact_credit::BikeContactCredit)]
pub struct BikeActor {
    pub rider: Entity,
    pub rider_slot: ActorSlot,
    pub motion: BikeKinematics,
}

/// The PC actor name chosen at spawn, independent of its visual model.
#[derive(Component, Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct HudName(pub String);

/// Displayed health is actor state: `00449ad0` moves it toward current HP.
#[derive(Component, Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct HudDisplayedHealth(pub i16);

#[derive(Resource, Clone)]
pub struct ActorNameRegistry(pub ActorHudNames);

/// PC player actor +0x74/+0x76: selected actor slot and remaining HUD ticks.
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetSelection {
    #[serde(deserialize_with = "checkpoint_actor_common::required_option")]
    pub slot: Option<ActorSlot>,
    pub remaining: u8,
}

#[path = "player_target_selection.rs"]
mod player_target_selection;
pub(crate) use player_target_selection::PlayerTargetSelections;

impl TargetSelection {
    pub(crate) fn show(&mut self, slot: ActorSlot) {
        self.slot = Some(slot);
        self.remaining = 0x3c;
    }

    fn tick(&mut self) {
        // 451F11..451F1A uses signed JLE on the source byte.
        if (self.remaining as i8) > 0 { self.remaining -= 1; }
        //Source44E970 expires the HUD timer, retaining remembered actor+74.
        //411530 consumes that identity even when the HUD is hidden.
    }
}

/// Shared output from a source actor-hit callback: its sound requests and
/// the player's selected victim for the original HUD.
#[derive(SystemParam)]
pub struct TargetHitFeedback<'w> {
    pub sounds: ResMut<'w, SoundCueQueue>,
    pub target: ResMut<'w, crate::game::PlayerTargetSelections>,
}

#[derive(Resource, Default, Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActorSlots {
    occupied: [bool; 8],
    // A moving object can outlive its attacker. Older saves predate this data.
    #[serde(default)]
    retired: [Option<RetiredStriker>; 6],
}

/// 00433780 clears the NPC's active word and type after the death animation.
/// 00420D90 can still use that slot for 004391C0 and 00439440 until reuse.
/// Only contact attribution survives. The actor has no entity or target area.
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RetiredStriker {
    stats: FighterStats,
    position: [i32; 2],
    heading: u16,
    bonus_tokens: i16,
    contacts: ActorContactHistory,
    feedback: npc_hit_feedback::NpcHitFeedback,
}

impl RetiredStriker {
    /// Both the scripted 433780 controller and ordinary ECS cleanup can
    /// remove a fighter while an object they set in motion is still active.
    fn capture(
        fighter: &Fighter,
        body: &Body,
        brain: &EnemyBrain,
        contacts: &ActorContactHistory,
        feedback: &npc_hit_feedback::NpcHitFeedback,
    ) -> Self {
        Self {
            stats: fighter.stats,
            position: [body.source_position.x, body.source_position.z],
            heading: brain.heading_index,
            bonus_tokens: fighter.bonus_tokens,
            contacts: *contacts,
            feedback: *feedback,
        }
    }
}

impl ActorSlots {
    fn reset(&mut self) {
        *self = Self::default();
        self.occupied[0] = true;
    }

    fn allocate_enemy(&mut self) -> Option<ActorSlot> {
        let index = (2..8).find(|&index| !self.occupied[index])?;
        self.occupied[index] = true;
        self.retired[index - 2] = None;
        Some(ActorSlot(index as u8))
    }

    fn allocate_pair(&mut self) -> Option<(ActorSlot, ActorSlot)> {
        let rider = self.allocate_enemy()?;
        let Some(bike) = self.allocate_enemy() else {
            self.release(rider);
            return None;
        };
        Some((rider, bike))
    }

    fn retire_striker(&mut self, slot: ActorSlot, striker: RetiredStriker) {
        if (2..8).contains(&slot.0) {
            self.release(slot);
            self.retired[usize::from(slot.0) - 2] = Some(striker);
        }
    }

    fn retired_striker(&mut self, slot: ActorSlot) -> Option<&mut RetiredStriker> {
        let index = usize::from(slot.0);
        if !(2..8).contains(&index) || self.occupied[index] {
            return None;
        }
        self.retired[index - 2].as_mut()
    }

    fn release(&mut self, slot: ActorSlot) {
        if (2..8).contains(&usize::from(slot.0)) {
            self.occupied[usize::from(slot.0)] = false;
        }
    }
}
#[derive(Component, Clone, Copy)]
pub struct PlayerStride {
    pub frame: usize,
    /// Next decoded HAWK.ADT STBY1 frame while the player is standing.
    pub stand_frame: Option<usize>,
    pub running: bool,
    pub moving: bool,
    pub turn_frame: Option<usize>,
    pub jump: Option<JumpState>,
    /// PC actor +0x24, used by ADT event 0x2000 movement.
    pub special_speed: i32,
    pub reaction: Option<HitReaction>,
    /// PC 0044e970 selects STBY1 for one callback when an attack exhausts.
    pub completed_attack: Option<AttackClip>,
    /// Root decoded on the preceding animation update; PC 00438670 moves
    /// with this root before decoding the next frame.
    pub last_root: RootStep,
    /// PC 00441f70's per-player category predictor, read by suit defense.
    pub attack_history: PlayerAttackHistory,
}
#[derive(Component, Clone, Copy)]
pub struct EnemyBrain {
    pub source_type: i16,
    pub kind: EnemyKind,
    /// PC actor +0x50: the spawn callback counts this down before planning.
    pub spawn_grace_remaining: u16,
    pub claim: ClaimMode,
    /// The PC index field addresses either a player or an item by mode.
    pub target: Option<EnemyTarget>,
    /// The selected pickup/follow-up ADT action owns updates until it ends.
    pub pickup: Option<EnemyPickupAction>,
    pub melee_profiles: [usize; 5],
    pub melee_selector: usize,
    pub contact_recovery: [u8; 5],
    pub dizzy_recovery: [u8; 5],
    /// The PC stage spawn selects GENMALE BSBRTH frame zero immediately.
    pub birth_frame: Option<u16>,
    pub birth_turn_frame: u16,
    pub heading_index: u16,
    pub motion: EnemyMotion,
    pub idle_clip: EnemyIdleClip,
    pub motion_frame: usize,
    pub last_root: RootStep,
    pub last_sidestep: Option<EnemyMotion>,
    pub reverse_step_until: u64,
    pub attack_chance: u8,
    pub attack_retry_at: u64,
    /// The finished PC action slot selects its callback route.
    pub attack_completion: Option<EnemyAttackCompletion>,
    pub weapon_phase: Option<enemy_fire::WeaponPhase>,
}

/// A PC stage or vehicle callback selected an ADT action outside navigation.
/// `frame` is the last decoded pose; frame zero is decoded on the spawn tick.
#[derive(Component, Clone, Copy, Debug)]
pub(super) struct EnemyStartupAction {
    pub(super) slot: u16,
    /// Last decoded pose survives selection of a different action.
    pub(super) pose_slot: u16,
    pub(super) frame: usize,
    /// PC actor +0x04, with the clip length representing exhausted (-1).
    pub(super) next_frame: usize,
    /// Actor +0x10 after the last 004488f0 decode or 00437a60 selection.
    pub(super) vertical_root: i32,
}

/// 00438670 moved this actor before its action callback chose a new plan.
#[derive(Component)]
struct StartupMotionApplied;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StartupTick {
    decoded_frame: Option<usize>,
    motion_pass_reached_root: bool,
    reselected: bool,
    requested_slot: Option<u16>,
    call_target_planner: bool,
}

impl EnemyStartupAction {
    fn select(&mut self, slot: u16, clip: &StartupActionClip, stage_index: i32) {
        self.slot = slot;
        self.next_frame = 0;
        self.vertical_root = fighting_force_pc_core::pc_actor_animation::scaled_vertical_root(
            slot, clip.entry_vertical_root, stage_index,
        );
    }

    /// `00438670` decodes before `00433780` chooses either recovery or the
    /// slot handler. The final decoded frame can therefore trigger a same-tick
    /// reselect or planner call while remaining the visible pose.
    fn advance(&mut self, clip: &StartupActionClip, stage_index: i32,
        grace: &mut u16, exe: &[u8]) -> Result<StartupTick, String> {
        self.advance_with_idle(clip, stage_index, grace, exe, 0x45)
    }

    fn advance_with_idle(&mut self, clip: &StartupActionClip, stage_index: i32,
        grace: &mut u16, exe: &[u8], idle_slot: i32) -> Result<StartupTick, String> {
        let clip_len = clip.steps.len();
        if clip_len == 0 { return Err("empty PC startup action".into()); }
        let decoded_frame = (self.next_frame < clip_len).then(|| {
            self.pose_slot = self.slot;
            self.frame = self.next_frame;
            self.next_frame += 1;
            self.frame
        });
        let exhausted = self.next_frame == clip_len;
        if let Some(frame) = decoded_frame {
            let root = clip.vertical_roots[frame];
            self.vertical_root = if exhausted {
                fighting_force_pc_core::pc_actor_animation::scaled_vertical_root(
                    self.slot, root, stage_index,
                )
            } else { root };
        }
        if *grace > 0 {
            let decision = fighting_force_pc_core::pc_enemy_ai::advance(exe,
                fighting_force_pc_core::pc_enemy_ai::RecoveryInput {
                    slot: i32::from(self.slot),
                    frame: if exhausted { -1 } else { self.next_frame as i32 },
                    counter: *grace as i16,
                    y: 0, y_step: 0, x: 0, z: 0, heading: 0,
                    configured_idle_slot: idle_slot,
                })?;
            *grace = decision.counter as u16;
            let reselected = decision.requested_slot == Some(i32::from(self.slot));
            if reselected {
                self.next_frame = 0;
                self.vertical_root = fighting_force_pc_core::pc_actor_animation::scaled_vertical_root(
                    self.slot, clip.entry_vertical_root, stage_index,
                );
            }
            return Ok(StartupTick {
                decoded_frame,
                motion_pass_reached_root: exhausted,
                reselected,
                requested_slot: decision.requested_slot.filter(|slot| *slot != i32::from(self.slot))
                    .map(|slot| u16::try_from(slot).map_err(|_| "startup action slot exceeds u16"))
                    .transpose()?,
                call_target_planner: decision.call_target_planner,
            });
        }
        // 00435b00 handles JUMPOFF; 004359c0 handles GETUPDIZ.
        Ok(StartupTick {
            decoded_frame,
            motion_pass_reached_root: exhausted,
            reselected: false,
            requested_slot: None,
            call_target_planner: exhausted,
        })
    }
}





pub use crate::enemy_pickup::EnemyPickupAction;

/// PC 0042d970 replaces the ordinary standing slot according to the item
/// held in the right hand. Locomotion remains Stand for navigation decisions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EnemyIdleClip {
    Unarmed,
    Gun,
    Bat,
    Sword,
}

impl EnemyIdleClip {
    pub fn from_equipment(
        equipment: &EnemyEquipment,
        items: &WorldItems,
        motion: &MotionProfile,
    ) -> Self {
        let model = equipment
            .right
            .and_then(|slot| items.slots.get(slot))
            .map(|item| item.model_id);
        let candidate = match model {
            Some(499..=503) => Self::Gun,
            Some(0x1dd | 0x1eb | 0x1ed) => Self::Bat,
            Some(0x1ea) => Self::Sword,
            _ => Self::Unarmed,
        };
        if motion.suit_idle_variants.contains_key(candidate.clip()) {
            candidate
        } else {
            Self::Unarmed
        }
    }

    pub fn clip(self) -> &'static str {
        match self {
            Self::Unarmed => "STBY1",
            Self::Gun => "GUNSBY",
            Self::Bat => "BATSBY",
            Self::Sword => "SWDSBY",
        }
    }

    pub fn slot(self) -> i32 {
        match self {
            Self::Unarmed => 0x45,
            Self::Gun => 0x4f,
            Self::Bat => 0x50,
            Self::Sword => 0x51,
        }
    }

    fn steps<'a>(self, motion: &'a MotionProfile) -> &'a Vec<RootStep> {
        if self == Self::Unarmed {
            &motion.suit_stand_steps
        } else {
            motion
                .suit_idle_variants
                .get(self.clip())
                .expect("selected PC idle clip was loaded")
        }
    }
}

impl EnemyBrain {
    pub fn motion_clip(&self) -> &'static str {
        if self.motion == EnemyMotion::Stand {
            self.idle_clip.clip()
        } else {
            self.motion.clip()
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EnemyAttackCompletion {
    GetUpRear,
    CloseCombat,
    Navigation,
}
#[derive(Component, Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VehicleBrain {
    pub age_ticks: u16,
    ///Source actor+D8 returned engine token plusone, transferred at42BD70.
    pub engine_channel_plus_one:i16,
    pub motion: VehicleMotion,
}
#[derive(Clone)]
pub struct VehicleShellState {
    pub following: fighting_force_pc_core::pc_vehicle_shell_init::SceneObject,
    pub pitch_target: i16,
    pub roll_target: i16,
    pub loop_sound_handle: i32,
    pub break_phase: i16,
    pub channel_plus_one: i16,
    pub sound_ticks: i16,
    pub draw_pose: fighting_force_pc_core::pc_vehicle_shell_motion::DrawPose,
}

///Missing43CEB0 wreck fields, independent of the existing scene model and
///counter. A downstream motion consumer is a separate source-backed join.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct CarWreckState{pub vertical_speed:i16}

#[derive(Component, Clone)]
pub struct Prop {
    pub kind: PropKind,
    pub model_id: i32,
    pub source_mpd_offset: usize,
    pub source_position: super::world_collision::FixedPoint,
    pub source_heading: i16,
    pub collision_order: usize,
    pub collision_code: i8,
    pub attack_shape: ContactShape,
    pub car_phase: Option<CarBodyPhase>,
    pub shell: Option<VehicleShellState>,
    /// Alarm sound ID retained for the source object's +0x1e handle.
    /// Source +1E logical loop channel. The historical wire name also covers the lab pipe.
    pub car_alarm_sound: Option<u32>,
    pub car_frame:Option<car_frame_motion::CarFrameState>,
    pub parked_wheels:Option<parked_wheels::ParkedWheelAssembly>,
    pub car_wreck:Option<CarWreckState>,
    pub stage21_motion:Option<stage21_vehicle_owner::Stage21VehicleMotion>,
    pub pimpcar_motion:Option<street_scene_callbacks::PimpcarMotion>,
    pub vehicle_body:Option<vehicle_body_pair::VehicleBodyPair>,
    pub gate_motion: Option<GateMotion>,
    pub jeep_body: Option<JeepBreakState>,
    /// PC object +0x18 for models 0x4e..=0x54; included in quick saves.
    pub traffic_speed: Option<i16>,
    /// Source object Y (+0x08) and display angle (+0x12) for bouncing bodies.
    pub bounce_y_fixed: i32,
    pub bounce_angle: i16,
    pub impact_ticks: i16,
    pub smoke_ticks: i16,
    pub tilt_angle: i16,
    pub roll_angle: i16,
    pub health: i32,
}

/// A stage object created after loading the initial map. The render system
/// resolves its model from the original PC asset catalog.
#[derive(Component, Clone, Copy)]
pub struct WorldObjectVisual {
    pub model_id: i32,
    pub position: Vec3,
    pub heading: i16,
}

impl Prop {
    /// Canonical motion state supplies the simple Y/pitch/roll draw pose.
    pub(crate) fn uses_simple_motion_pose(&self)->bool{
        self.car_wreck.is_some() || self.car_frame.is_some() || self.vehicle_body.is_some() || fighting_force_pc_core::pc_prop_motion::callback_for_model(self.model_id).is_some()
    }

    fn shell_motion_state(&self) -> Option<fighting_force_pc_core::pc_vehicle_shell_motion::ShellMotionState> {
        use fighting_force_pc_core::pc_vehicle_shell_motion::ShellMotionState;
        let shell = self.shell.as_ref()?;
        Some(ShellMotionState { model: self.model_id, position: [self.source_position.x,self.bounce_y_fixed,self.source_position.z],
            heading: self.source_heading,roll_angle: self.tilt_angle,pitch_angle: self.roll_angle,
            pitch_target: shell.pitch_target,roll_target: shell.roll_target,phase: shell.break_phase,
            channel_plus_one: shell.channel_plus_one,sound_timer: shell.sound_ticks,following_heading: shell.following.heading })
    }

    fn apply_shell_motion(&mut self, state: fighting_force_pc_core::pc_vehicle_shell_motion::ShellMotionState) {
        self.source_heading = state.heading; self.bounce_y_fixed = state.position[1];
        self.tilt_angle = state.roll_angle; self.roll_angle = state.pitch_angle;
        let shell = self.shell.as_mut().expect("shell motion belongs to initialized vehicle");
        shell.pitch_target = state.pitch_target; shell.roll_target = state.roll_target;
        shell.break_phase = state.phase; shell.channel_plus_one = state.channel_plus_one;
        shell.sound_ticks = state.sound_timer; shell.following.heading = state.following_heading;
    }

    fn accepts_attack_contact(&self) -> bool {
        (self.collision_code > 2 || self.collision_code == 1) && self.health > 0
    }

    fn active_collision(&self) -> bool {
        self.collision_code > 1
    }

    pub fn contact_jeep(&mut self, contact: JeepContact) -> Result<JeepResponse, String> {
        let state = self.jeep_body.as_mut().ok_or("prop has no PC jeep response state")?;
        crate::jeep_impact::JeepView{model:&mut self.model_id,gate:&mut self.collision_code,
            health:&self.health,state}.contact(contact)
    }


    /// Route the common code-10 body callback for player melee and held hits.
    /// Contact selection and the fourth point word remain with each caller.
    pub fn contact_car(
        &mut self,
        hit_point: [i32; 3],
        point_kind: i32,
        attacker_heading: i16,
        camera_heading: i16,
        stage_state: i32,
        exe: &[u8],
        items: &mut WorldItems,
        effects: &mut WorldEffects,
        combat: &mut CombatDirector,
        sounds: &mut SoundCueQueue,
    ) -> Result<(CarBodyHit, Option<usize>), String> {
        if self.collision_code != 10 {
            return Err(format!("car contact selected code {}", self.collision_code));
        }
        if self.parked_wheels.is_none(){return Err("car contact requires its actual following scene row".into())}
        items.spawn_impact_flash(0x361, hit_point, camera_heading)?;
        effects.body_debris(hit_point, attacker_heading, combat)?;
        if point_kind == 0 {
            sounds.push(0x22, 0xff, 0x1800);
        } else {
            sounds.push(0x17, 0xc0, 0x1800);
        }
        if !matches!(self.model_id, 0x60 | 0x6e)
            && matches!(stage_state, 0 | 7)
            && self.car_alarm_sound.is_none()
        {
            let handle=sounds.play(0x6c,0xff,0x1800);
            self.car_alarm_sound=Some(u32::try_from(handle).map_err(|_|"negative returned car alarm handle")?);
        }
        if !matches!(self.model_id,0x60|0x6e) && matches!(stage_state,0|7){
            self.car_frame.as_mut().ok_or("code10 alarm lacks initialized shared car frame owner")?.sound_timer=300;
        }
        let mut phase = self.car_phase.ok_or("code-10 car has no body phase")?;
        let outcome = apply_car_body_contact(
            &mut self.model_id, &mut phase, &mut self.health,
            self.source_position, self.source_heading, stage_state, exe, items,
        )?;
        self.car_phase = Some(phase);
        if matches!(outcome.0,CarBodyHit::Transition{phase:CarBodyPhase::Open}){
            self.parked_wheels.as_mut().ok_or("parked car following row absent at wheel breakout")?.model=0x37;
        }
        match outcome.0 {
            CarBodyHit::Transition { phase: CarBodyPhase::Dented } => {
                sounds.push(0x73, 0xff, 0x1800);
                let debris = effects.car_dented_transition(
                    exe, self.source_position, self.source_heading, combat,
                )?;
                info!("PC car at MPD {:#x} allocated {debris} transition effects", self.source_mpd_offset);
            }
            CarBodyHit::Transition { phase: CarBodyPhase::Open } => {
                sounds.push(0x74, 0xff, 0x1800);
            }
            _ => {}
        }
        Ok(outcome)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttackKind {
    Backfist,
    Special,
    Punch,
    Kick,
    Grab,
}

#[derive(Clone, Copy, Debug)]
pub enum AttackClip {
    Named(&'static str),
    SourceSlot(u16),
    /// Selected-player held action; shares this attack's only clock and event counter.
    SelectedHold(u16),
}

impl AttackClip {
    pub fn name(self, motion: &MotionProfile) -> &str {
        match self {
            Self::Named(name) => name,
            Self::SelectedHold(slot) => motion.bound_player_action_name(slot)
                .expect("selected hold slot was validated against the loaded player bank"),
            Self::SourceSlot(slot) => motion.suit_action_name(slot)
                .expect("active source attack slot must have a loaded ADT clip"),
        }
    }
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attack {
    /// Source action event counter (+54); reset by accepted attack selection.
    pub event_count: i16,
    pub kind: AttackKind,
    pub clip: AttackClip,
    #[serde(deserialize_with = "checkpoint_actor_common::required_option")]
    pub suit_strike: Option<u16>,
    pub duration: u16,
    pub frame: u16,
}

/// Independent secondary and contextual edges used by the source action selectors.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlayerActionBuffers {
    secondary_until: u64,
    contextual_until: u64,
    #[serde(default)]
    chain_held: bool,
    #[serde(default)]
    interaction: Option<player_commands::Interaction>,
}

#[derive(Default, Clone, Copy)]
pub struct PlayerIntent {
    pub movement: Vec2,
    pub sprint: bool,
    /// Used for physical holds. Only rising edges arm PC button counters.
    pub primary_held: bool,
    pub camera_distance_held: bool,
    pub camera_distance_active: bool,
    pub primary_buffer_expires_at: u64,
    pub(crate) action_buffers: PlayerActionBuffers,
    pub queued_attack: Option<AttackKind>,
    pub queued_jump: bool,
    pub queued_jump_expires_at: u64,
    /// PC 00449580 keeps a new action button active for twelve callbacks.
    pub queued_attack_expires_at: u64,
    pub applied_attack: Option<AttackKind>,
}

pub(crate) use player_input_routing::{PlayerSlot, InputAssignments, InputLegend};

#[derive(Resource, Default)]
pub(crate) struct PlayerIntents([PlayerIntent; 2]);

impl PlayerIntents {
    pub(crate) fn get(&self, slot: PlayerSlot) -> &PlayerIntent {
        &self.0[slot.index()]
    }

    pub(crate) fn get_mut(&mut self, slot: PlayerSlot) -> &mut PlayerIntent {
        &mut self.0[slot.index()]
    }

    pub(crate) fn from_solo(intent: PlayerIntent) -> Self {
        let mut intents = Self::default();
        *intents.get_mut(PlayerSlot::FIRST) = intent;
        intents
    }
}

impl PlayerIntent {
    fn buffer_action_edges(&mut self, grapple: Option<&PlayerGrapple>, expires_at: u64,
        primary: bool, secondary: bool, contextual: bool)
    {
        self.buffer_action_edges_for(PlayerSlot::FIRST,grapple,expires_at,primary,secondary,contextual);
    }

    fn buffer_action_edges_for(&mut self,owner:PlayerSlot,grapple:Option<&PlayerGrapple>,expires_at:u64,
        primary:bool,secondary:bool,contextual:bool)
    {
        if secondary {
            self.action_buffers.secondary_until = expires_at;
        }
        if contextual {
            self.action_buffers.contextual_until = expires_at;
        }
        if primary && grapple.is_some_and(|grapple| grapple.links(ActorSlot(owner.index() as u8)).holding.is_some()) {
            self.primary_buffer_expires_at = expires_at;
        }
    }

    fn linked_primary(&self, tick: u64) -> bool {
        self.queued_attack == Some(AttackKind::Punch) || self.primary_buffer_expires_at > tick
    }

    fn secondary_buffered(&self, tick: u64) -> bool {
        self.queued_attack == Some(AttackKind::Kick) || self.action_buffers.secondary_until > tick
    }

    fn contextual_buffered(&self, tick: u64) -> bool {
        matches!(self.queued_attack, Some(AttackKind::Grab | AttackKind::Backfist))
            || self.action_buffers.contextual_until > tick
    }
}

#[derive(Resource, Default)]
pub struct DevStart {
    pub wave: Option<usize>,
    pub position: Option<Vec2>,
    pub heading: Option<u16>,
    pub arm_gate: bool,
    pub god_mode: bool,
    pub defeat_enemies_at: Option<u64>,
    pub defeat_enemies_from: Option<u64>,
    pub lives: Option<i32>,
    pub defeat_player_at: Option<u64>,
    /// Move an original ground item into Hawk's hand for a bounded replay.
    pub give_item_model: Option<i32>,
    /// Developer probe for the PC +0x7d hand, using the same item pool.
    pub give_item_left: bool,
    /// Override durability/ammunition for controlled equipment scenarios.
    pub give_item_uses: Option<i16>,
    /// Permit a model from the PC item table even when this stage has no ground copy.
    pub spawn_probe_item: bool,
    /// Leave the injected item at Hawk's feet to exercise ordinary PICK1/PICK2.
    pub give_item_on_ground: bool,
    /// Optional world position for a ground-item interaction fixture.
    pub ground_item_position: Option<Vec2>,
    /// Fixed ticks for source-coordinate movement diagnostics.
    pub inspect_motion_ticks: Vec<u64>,
}

/// One-shot integration probe. It enters the ordinary FixedUpdate player path
/// with a source Stage 11 suit pose and checks the paired grab transition.
#[derive(Resource, Default)]
pub struct ArmedGrabProbe {
    expected: Option<(ActorSlot, usize, [i32; 3])>,
    completed: bool,
}

pub struct RemasterGamePlugin;

///Sample physical input first; save sees that sample, load replaces its queues.
///Kept shared with the focused PreUpdate check so production ordering is tested.
fn install_checkpoint_input_order(app:&mut App){
    app.add_systems(PreUpdate,read_input.after(bevy::input::InputSystems))
        .add_systems(PreUpdate,save_state::handle_hotkeys.after(read_input));
}

///Core phase finalization also serves headless gameplay without a terminal UI.
fn install_checkpoint_phase_finalizer(app:&mut App){
    use crate::post_game_host::CheckpointFinalizeSet;
    app.configure_sets(bevy::state::state::StateTransition,
        (CheckpointFinalizeSet::CorePhase,CheckpointFinalizeSet::FinaleProjection,CheckpointFinalizeSet::CampaignProjection,CheckpointFinalizeSet::Receipt)
            .chain().after(bevy::state::state::StateTransitionSystems::EnterSchedules));
    app.add_systems(bevy::state::state::StateTransition,
        crate::post_game_host::finish_checkpoint_restore.in_set(CheckpointFinalizeSet::CorePhase));
}

impl Plugin for RemasterGamePlugin {
    fn build(&self, app: &mut App) {
        install_checkpoint_input_order(app);
        install_checkpoint_phase_finalizer(app);
        //Cold source BSS once at app setup; stage entries only merge writes.
        app.init_resource::<crate::cinematic_render_offsets::RenderOffsets>();
        crate::stage_entry::install_transactions(app);
        app.add_plugins(issue_reporting::IssueReportingPlugin)
            .init_state::<GamePhase>()
            .init_resource::<save_state::QuickSave>()
            .init_resource::<InputLegend>()
            .init_resource::<PlayerIntents>()
            .init_resource::<player_input_routing::SteeringMemory>()
            .init_resource::<rail_weapon::ExtractedRails>()
            .init_resource::<super::modern_controls::ModernControlsSettings>()
            .init_resource::<super::modern_controls::PlayerModernInputMemories>()
            .init_resource::<PlayerGrapple>()
            .init_resource::<enemy_grab::EnemyGrab>()
            .init_resource::<SpecialMotionContacts>()
            .init_resource::<ImpactEffects>()
            .init_resource::<world_effects::WorldEffects>()
            .init_resource::<CorpseDrops>()
            .init_resource::<PlayerPosesBeforeUpdate>()
            .init_resource::<StageRun>()
            .init_resource::<super::campaign_route::CampaignRoute>()
            .init_resource::<DevStart>()
            .init_resource::<ActorSlots>()
            .init_resource::<crate::game::PlayerTargetSelections>()
            .init_resource::<PlayerLives>()
            .init_resource::<PlayerRunTerminal>()
            .init_resource::<WorldItems>()
            .init_resource::<enemy_fire::PendingShots>()
            .init_resource::<enemy_fire::FiringOrigins>()
            .init_resource::<vulkan_bootstrap::SharedStageAudio>()
            .init_resource::<crate::stage72_motion::Stage72MotionHost>()
            .init_resource::<crate::sky_visual::SkyPresentationState>()
            .init_resource::<crate::player_aim::PlayerAim>()
            .add_systems(Update, phase_keys)
            .add_systems(OnEnter(GamePhase::Playing), (reset_target_selection, crate::action_trails::reset, crate::player_aim::reset, crate::stage21_object_host::reset, crate::script_gate_runtime::reset_callback, crate::stage41_host::reset, enemy_grab::reset, crate::stage72_motion::reset, crate::sky_visual::reset_presentation, begin_stage, crate::game_audio::start_stage_ambient, (rail_weapon::reset, crate::scripted_object_runtime::reset, crate::cryo_chamber_host::reset).chain()).chain().run_if(crate::post_game_host::fresh_playing_entry))
            .add_systems(
                FixedUpdate,
                ((
                    apply_script,
                    (super::stage_flow::advance_stage22_presentation,
                        super::campaign_route::update_selection).chain(),
                    (dev_autoplay::drive, issue_reporting::record_control_frame).chain(),
                    player_frame_systems(),
                    stage15_boss::drive_zeng.run_if(not(canonical_actor_pipeline::active)),
                    stage15_boss::drive_vamp.run_if(not(canonical_actor_pipeline::active)),
                ).chain(), (
                    (crate::source_action_playback::advance_early_source_actions.run_if(not(canonical_actor_pipeline::active)),
                    direct_enemies.run_if(not(canonical_actor_pipeline::active))).chain(),
                    vulkan_native_host::advance_native_vulkan.run_if(not(canonical_actor_pipeline::active)),
                    jet_native_schedule::advance_native_jet.run_if(not(canonical_actor_pipeline::active)),
                    enemy_grab::apply_victim_selection.run_if(not(canonical_actor_pipeline::active)),
                    dismount_hit_riders.run_if(not(canonical_actor_pipeline::active)),
                    scripted_ordinary_schedule::advance.run_if(not(canonical_actor_pipeline::active)),
                    stage15_boss::retire_zeng.run_if(not(canonical_actor_pipeline::active)),
                    enemy_fire::resolve_enemy_shots.run_if(not(canonical_actor_pipeline::active)),
                    drive_vehicle.run_if(not(canonical_actor_pipeline::active)),
                    resolve_enemy_attacks.run_if(not(canonical_actor_pipeline::active)),
                    resolve_enemy_swing_sounds.run_if(not(canonical_actor_pipeline::active)),
                    // PC 0042c560 visits the suit in slot 2 before the
                    // bike in slot 4. The suit's hit/reaction RNG therefore
                    // precedes the bike callback's 00435d20 draw.
                    retire_defeated.run_if(not(canonical_actor_pipeline::active)),
                    // 00427bc0 built the BIKE contact pose before 0042c560
                    // advances the bike. The callback uses that old pose
                    // after movement; the contact system reads it first.
                    resolve_bike_contacts.run_if(not(canonical_actor_pipeline::active)),
                    drive_bikes.run_if(not(canonical_actor_pipeline::active)),
                    canonical_actor_pipeline::controllers.run_if(canonical_actor_pipeline::active),
                    (stage13_hall_host::legacy_control.run_if(not(static_frame_pipeline::active)),
                        crate::stage66_crossing::advance.run_if(not(static_frame_pipeline::active)),
                        static_frame_pipeline::control_frame.run_if(static_frame_pipeline::active),
                        stage14_explosion_control::control_frame.run_if(stage14_explosion_control::legacy_active),
                        stage15_opening_control::control_frame.run_if(stage15_opening_control::legacy_active)).chain(),
                    decay_actor_hit_totals.run_if(not(canonical_actor_pipeline::active)),
                    (world_feedback_prefix::advance, move_bodies.run_if(not(canonical_actor_pipeline::active)),
                        canonical_actor_pipeline::late.run_if(canonical_actor_pipeline::active)).chain(),
                    follow_grappled_enemy.run_if(not(canonical_actor_pipeline::active)),
                    crate::stage72_motion::advance_stage72_motion,
                ).chain(), (
                    (static_frame_pipeline::static_frame.run_if(static_frame_pipeline::active), super::stage_flow::advance_aircraft_doors.run_if(not(canonical_actor_pipeline::active)), advance_gate_objects.run_if(not(static_frame_pipeline::active)), crate::stage41_host::advance_carried_clock.run_if(not(static_frame_pipeline::active)).run_if(not(stage14_explosion_control::installed)).run_if(not(stage15_opening_control::installed)), crate::script_gate_runtime::advance_callback.run_if(not(static_frame_pipeline::active)), advance_prop_motion.run_if(not(static_frame_pipeline::active))).chain(),
                    crate::traffic_motion::advance_traffic.run_if(not(static_frame_pipeline::active)),
                    crate::stage21_object_host::advance.run_if(not(static_frame_pipeline::active)),
                    crate::stage41_host::advance.run_if(not(static_frame_pipeline::active)),
                    crate::scripted_object_runtime::advance.run_if(not(static_frame_pipeline::active)),
                    apply_dev_cheats,
                    world_effects::advance_world_effects,
                    missile_runtime::advance_item_pool,
                    //440D40: effects43C0D0 and items43C090 precede camera call at44120F.
                    advance_camera_heading,
                    crate::sky_visual::advance_presentation,
                    super::stage_flow::advance_stage_exit_frame,
                    (advance_wave,static_frame_pipeline::publish_commands.run_if(static_frame_pipeline::active).run_if(super::stage_flow::source_tail_has_not_returned)).chain(),
                    super::stage_flow::advance_stage_start_reset,
                    super::stage_flow::advance_stage_exit,
                    finish_impact_tick,
                    record_tick,
                ).chain())
                    .chain()
                    .run_if(in_state(GamePhase::Playing))
                    .run_if(not(crate::modern_menu::pauses_simulation))
                    .run_if(gameplay_has_not_returned),
            );
    }
}

/// A batched FixedUpdate may have more ticks queued when 00440d40 returns2.
/// Stop the gameplay schedule immediately; NextState changes next frame.
fn gameplay_has_not_returned(run:Res<StageRun>,terminal:Res<PlayerRunTerminal>,dev:Res<DevStart>) -> bool {
    // Native God recovery runs before either player's life callback.
    let god_recovery=dev.god_mode;
    !matches!(run.progress,StageProgress::ClearRequested { .. }) && (!terminal.emitted()||god_recovery)
}

///One shared source448A80/427BC0 prefix, then the explicit session callback.
///The same registered chain is exercised by bounded caller-integration checks.
fn player_frame_systems()->bevy::ecs::schedule::ScheduleConfigs<bevy::ecs::system::ScheduleSystem>{
    ((player_god_mode::advance,player_controller_prefix::advance_host,advance_opening_scene_random).chain(),
        (super::character_pose::sample_simulation_poses,prepare_vehicle_shell_state,cached_actor_geometry::prepare_frame).chain(),
        (capture_player_pose,enemy_fire::cache_firing_origins).chain(),
        (sample_camera_distance,tick_fighters).chain(),player_callback::advance).chain()
}

fn advance_opening_scene_random(
    stage: Res<StageBlueprint>,
    run: Res<StageRun>,
    mut combat: ResMut<CombatDirector>,
) {
    // PC 00440d40 renders before each world update. Four Stage 11 objects
    // call 00409e90, which draws once per object on render frames zero and
    // one. Bevy's GPU scene is decoupled from the fixed simulation, so the
    // source draw order is committed here before combat can use that stream.
    if stage.stage_id.as_str() == "11" && run.started && run.ticks < 2 {
        combat.consume_scene_animation_words(4);
    }
}

/// PC 0043b000 dispatches gate motion by current model after actor contacts,
/// so a newly hit gate moves in the same tick.
fn advance_gate_objects(
    mut props: Query<&mut Prop>,
    mut sounds: ResMut<SoundCueQueue>,
    mut effects: ResMut<WorldEffects>,
    mut combat: ResMut<CombatDirector>,
) {
    for mut prop in &mut props {
        if prop.gate_motion.is_none(){continue}
        if let Err(error)=prop_update_service::gate(&mut prop,&mut sounds,&mut effects,&mut combat){error!("gate single-slot callback: {error}");}
    }
}

/// Source rendering clears the broken body's targets before actor updates.
/// Keep that rule on fixed ticks; GPU frame count must not change gameplay.
fn prepare_vehicle_shell_state(mut props: Query<&mut Prop>, collision: Res<WorldCollision>) {
    use fighting_force_pc_core::pc_vehicle_shell_motion::{draw_for_model,draw_pose};
    for mut prop in &mut props {
        let Some(mut state) = prop.shell_motion_state() else { continue };
        let Some(kind) = draw_for_model(state.model) else { continue };
        let pose = draw_pose(&mut state,kind,|index| {
            fighting_force_pc_core::pc_collision_math::sin(collision.executable(),(index & 0x7ff) as usize).map(|v|v as i16)
        }).expect("original vehicle draw sine table");
        prop.apply_shell_motion(state);
        prop.shell.as_mut().unwrap().draw_pose = pose;
    }
}

/// 0043b000 walks objects in original creation order after stage callbacks.
fn advance_prop_motion(
    camera: Res<CameraHeading>,
    mut props: Query<(Entity, &mut Prop)>,
    mut collision: ResMut<WorldCollision>,
    mut effects: ResMut<WorldEffects>,
    mut combat: ResMut<CombatDirector>,
    mut sounds: ResMut<SoundCueQueue>,
    mut run: ResMut<StageRun>,
) {
    let mut order = props.iter().map(|(entity,p)| (p.collision_order,entity)).collect::<Vec<_>>();
    order.sort_by_key(|row|row.0);
    for (_,entity) in order {
        let (_,mut prop) = props.get_mut(entity).expect("source ordered prop exists");
        //Broken traffic shares40C430 with paired bodies, but its actual
        //speed/jeep owner is advanced by the retained traffic batch.
        if prop.traffic_speed.is_some()&&prop.vehicle_body.is_none()&&matches!(prop.model_id,0x55..=0x58){continue}
        if !prop_update_service::is_motion_callback(prop.model_id).unwrap_or(false){continue}
        if let Err(error)=prop_update_service::motion(&mut prop,&mut collision,&mut effects,&mut combat,&mut sounds,&mut run,camera.pose()){error!("Prop single-slot callback: {error}");}
    }
}

fn apply_dev_cheats(
    dev: Res<DevStart>,
    stage: Res<StageBlueprint>,
    run: Res<StageRun>,
    mut player: Query<&mut Fighter, (With<Player>, Without<Enemy>)>,
    mut enemies: Query<&mut Fighter, With<Enemy>>,
) {
    if dev.god_mode {
        for mut fighter in &mut player { fighter.health = stage.player_health; }
    }
    let tick = run.ticks + 1;
    if dev.defeat_player_at == Some(tick)
        && let Ok(mut fighter) = player.single_mut()
    {
        fighter.health = 0;
        fighter.last_damage_from = None;
        info!("developer command set player health to zero at tick {tick}");
    }
    if dev.defeat_enemies_at != Some(tick)
        && !dev.defeat_enemies_from.is_some_and(|first| tick >= first)
    {
        return;
    }
    let mut count = 0;
    for mut enemy in &mut enemies {
        if enemy.health > 0 {
            enemy.health = 0;
            enemy.last_damage_from = None;
            count += 1;
        }
    }
    if count > 0 {
        info!("developer command defeated {count} enemies at tick {tick}");
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct PlayerLifeParams<'w, 's> {
    commands: Commands<'w, 's>,
    life_owners: (ResMut<'w, PlayerLives>, Res<'w, PlayerRunTerminal>),
    player: Query<'w, 's, (Entity, &'static mut Fighter, Option<&'static mut Visibility>), With<Player>>,
    enemy_grab: ResMut<'w, enemy_grab::EnemyGrab>,
    next: ResMut<'w, NextState<GamePhase>>,
    run: Res<'w, StageRun>,
    dev: Res<'w, DevStart>,
    stage: Res<'w, StageBlueprint>,
    telemetry: ResMut<'w, super::telemetry::Telemetry>,
}
pub(crate) fn advance_player_lives(params:PlayerLifeParams<'_, '_>) {
    let mut actors=params.player.iter().map(|(entity,..)|entity);
    let subject=actors.next().filter(|_|actors.next().is_none());
    drop(actors);
    life_for(subject,crate::game::PlayerSlot::FIRST,params);
}

pub(crate) fn life_for(subject:Option<Entity>, owner:crate::game::PlayerSlot,params:PlayerLifeParams<'_, '_>) {
    let PlayerLifeParams { mut commands, life_owners, mut player, mut enemy_grab, mut next, run, dev, stage, mut telemetry } = params;
    let (mut lives, terminal) = life_owners;
    lives.get_mut(owner).invalidate_callback();
    if terminal.emitted() { return; }
    let Some(subject)=subject else{return};
    let Ok((entity, mut fighter, visibility)) = player.get_mut(subject) else {
        return;
    };
    if dev.god_mode {
        fighter.health = stage.player_health;
        return;
    }
    match lives.get_mut(owner).tick_player_at(&mut fighter.health,enemy_grab.links(ActorSlot(owner.index() as u8)).held_by.is_some(),run.ticks+1) {
        LifeEvent::Respawn => {
            enemy_grab.forget_victim(owner);
            // 44E970 restores the life state, then calls 438950 before
            // continuing the controller. The fixed chain flushes this command
            // before player pickups and input. Separation starts a fresh count.
            commands.queue(move |world: &mut World| {
                if let Err(error) = ordered_movement_host::try_separate_actor_now(world, entity) {
                    error!("spare-life separation: {error}");
                    world.write_message(bevy::app::AppExit::error());
                }
            });
            info!("player respawned at tick {}; lives remaining {}",run.ticks+1,lives.get(owner).remaining);
        },
        LifeEvent::GameOver => {
            info!("player game over at tick {}", run.ticks + 1);
            telemetry.record_event(run.ticks + 1, "game_over", "player lives exhausted");
            next.set(GamePhase::Lost);
        }
        LifeEvent::Dying => {
            //Final-life44E970 does not edit a retained incoming pair or
            //advance its action clock.438670 owns the late decode.
            //44E970's final-life branch does not decode or advance the
            //reaction. The shared late-motion pass owns that one cursor.
            if lives.get(owner).actor_removed() {
                if let Some(mut visibility) = visibility { *visibility = Visibility::Hidden; }
            }
        }
        LifeEvent::None => {}
    }

}


fn phase_keys(
    keys: Res<ButtonInput<KeyCode>>,
    finale: Option<Res<crate::finale_host::FinaleHost>>,
    post_game: Option<Res<crate::post_game_host::PostGameScreen>>,
    menu: Option<Res<crate::modern_menu::MenuState>>,
    phase: Res<State<GamePhase>>,
    mut next: ResMut<NextState<GamePhase>>,
    mut run: ResMut<StageRun>,
    life_owners: (ResMut<PlayerLives>, ResMut<PlayerRunTerminal>),
    mut telemetry: ResMut<super::telemetry::Telemetry>,
) {
    let (mut lives, mut terminal) = life_owners;
    if finale.is_some() || menu.is_some() || post_game.is_some_and(|screen| screen.showing) { return; }
    if keys.just_pressed(KeyCode::Escape) {
        match phase.get() {
            GamePhase::Playing => next.set(GamePhase::Paused),
            GamePhase::Paused => next.set(GamePhase::Playing),
            _ => {}
        }
    }
    if keys.just_pressed(KeyCode::Enter)
        && matches!(
            phase.get(),
            GamePhase::Title | GamePhase::Lost | GamePhase::Cleared
        )
    {
        // Retry is a new attempt, not a campaign handoff. Reset the whole
        // life state, including terminal counters and the emitted latch.
        if matches!(phase.get(), GamePhase::Lost | GamePhase::Cleared)
            || (*phase.get() == GamePhase::Title && lives.get(crate::game::PlayerSlot::FIRST).is_dying()) {
            lives.reset_solo();
            terminal.reset();
            telemetry.record_event(run.ticks, "retry", "new attempt: life state reset");
        }
        run.started = false;
        next.set(GamePhase::Playing);
    }
}

#[derive(SystemParam)]
struct InputContext<'w, 's> {
    phase: Option<Res<'w, State<GamePhase>>>,
    windows: Query<'w,'s, &'static Window, With<bevy::window::PrimaryWindow>>,
    targets: Option<Res<'w,pickup_prompt::InteractionTargets>>,
    feedback: Option<ResMut<'w,control_feedback::Feedback>>,
    steering: Option<ResMut<'w,player_input_routing::SteeringMemory>>,
    memories: Option<ResMut<'w, crate::modern_controls::PlayerModernInputMemories>>,
}

fn read_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut context: InputContext,
    grapple: Option<Res<PlayerGrapple>>,
    gamepads: Query<(Entity, &Gamepad)>,
    controls: Res<super::modern_controls::ModernControlsSettings>,
    menu: Option<Res<crate::modern_menu::MenuState>>,
    mut intents: ResMut<PlayerIntents>,
    assignments: Option<Res<InputAssignments>>,
    mut legend: Option<ResMut<InputLegend>>,
    script: Option<Res<InputScript>>,
    run: Res<StageRun>,
    mut telemetry: ResMut<super::telemetry::Telemetry>,
) {
    if script.is_some() {
        if let Some(memory) = context.steering.as_deref_mut() { memory.clear(); }
        return;
    }
    let assignments=assignments.as_deref().cloned().unwrap_or_default();
    let inactive = context.phase.as_ref().is_some_and(|p| *p.get() != GamePhase::Playing);
    let unfocused = context.windows.iter().any(|w| w.visible && !w.focused);
    if menu.as_ref().is_some_and(|m|m.capture||m.wait_for_release)
        || (controls.enabled && (inactive || unfocused)) {
        if let Some(memory) = context.steering.as_deref_mut() { memory.clear(); }
        if let Some(memories) = context.memories.as_deref_mut() { *memories = default(); }
        for index in 0..assignments.player_count(){
            let intent=intents.get_mut(PlayerSlot::new(index as u8).expect("validated player count"));
            intent.movement=Vec2::ZERO;intent.sprint=false;intent.primary_held=false;intent.camera_distance_held=false;
            clear_held_action_input(intent);
        }
        return;
    }
    use player_input_routing::DeviceSample;
    let mut samples=Vec::new();
    let bindings = menu.as_ref().map(|m| m.settings.bindings).unwrap_or_default();
    if let Some(hints) = legend.as_mut() {
        hints.bindings = bindings;
        if assignments.player_count() == 2 {
            hints.pads = [true; 2];
        } else if gamepads.is_empty() {
            hints.pads = [false; 2];
        }
    }
    if let Some(owner) = assignments.keyboard_owner() {
        if let Some(hints) = legend.as_mut()
            && (assignments.player_count() == 2 || keys.get_just_pressed().next().is_some()) {
            hints.pads[owner.index()] = false;
        }
        samples.push(DeviceSample::mapped_keyboard(owner, &keys, &bindings.keyboard));
    }
    for (entity,pad) in gamepads.iter(){
        let owner=assignments.pad_owner(entity);
        if let Some(owner)=owner{
            let zone=menu.as_ref().map_or(0.18,|m|m.settings.gamepad_dead_zone);
            if let Some(hints) = legend.as_mut()
                && (pad.get_just_pressed().next().is_some() || pad.left_stick().length() > zone) {
                hints.pads[owner.index()] = true;
            }
            samples.push(DeviceSample::mapped_gamepad(owner,pad,zone,&bindings.pads[owner.index()]).on_pad(entity));
        }
        for (&button, kind) in pad.get_just_pressed().map(|b| (b, "gamepad_down"))
            .chain(pad.get_just_released().map(|b| (b, "gamepad_up"))) {
            let detail=format!("{entity:?} {button:?} player={:?}",owner.map(PlayerSlot::index));
            telemetry.record_event(run.ticks+1, kind, &detail);
        }
    }
    let physical = player_input_routing::route_with_steering(
        samples, context.steering.as_deref_mut(), controls.enabled && controls.newest_direction,
        controls.enabled && controls.precision_stick,
    );
    for (&key, kind) in keys.get_just_pressed().map(|k| (k, "key_down"))
        .chain(keys.get_just_released().map(|k| (k, "key_up"))) {
        let name = match key {
            KeyCode::ShiftLeft => "SHIFT_LEFT".into(),
            KeyCode::ShiftRight => "SHIFT_RIGHT".into(),
            KeyCode::Escape => "ESC".into(),
            _ => format!("{key:?}").trim_start_matches("Key").to_uppercase(),
        };
        telemetry.record_event(run.ticks + 1, kind, &name);
    }
    for index in 0..assignments.player_count(){
        let owner=PlayerSlot::new(index as u8).expect("validated player count");
        let intent=intents.get_mut(owner);
        let physical=physical.frame(owner);
        intent.movement=physical.movement;
        let target = context.targets.as_ref().and_then(|t| t.0[index]);
        intent.receive(&controls, owner, grapple.as_deref(), run.ticks + 1, physical.buttons, target);
        if controls.enabled && let Some(feedback) = context.feedback.as_deref_mut() {
            if physical.buttons.interact && target.is_none() {
                feedback.missed_interaction(owner, run.ticks + 1);
            } else if physical.buttons.interact || physical.buttons.grab {
                feedback.clear(owner);
            }
        }
        if physical.buttons.interact && controls.enabled {
            telemetry.record_event(run.ticks+1, "interact_pressed",
                &format!("player={} target={target:?}", index + 1));
        }
    }
}

// Hardware, prompt and hint state belong to the current display frame.
// Restore the snapshotted simulation queue separately on a successful load.
pub(crate) fn clear_device_state(world: &mut World) {
    if let Some(mut memory) = world.get_resource_mut::<player_input_routing::SteeringMemory>() { memory.clear(); }
    if let Some(mut targets) = world.get_resource_mut::<pickup_prompt::InteractionTargets>() { *targets = default(); }
    if let Some(mut hints) = world.get_resource_mut::<control_feedback::Feedback>() { *hints = default(); }
}

fn apply_script(
    script: Option<Res<InputScript>>,
    controls: Option<Res<crate::modern_controls::ModernControlsSettings>>,
    grapple: Option<Res<PlayerGrapple>>,
    run: Res<StageRun>,
    intents: ResMut<PlayerIntents>,
) {
    let mut intent = intents.map_unchanged(|bank| bank.get_mut(PlayerSlot::FIRST));
    let Some(script) = script else {
        return;
    };
    let frame = script.frame(run.ticks + 1);
    intent.movement = frame.movement;
    let buttons = player_input_routing::PhysicalButtons {
        sprint: frame.run,
        // Scripts specify the resulting run state, including after loading.
        run_pressed: frame.run != intent.sprint,
        primary_held: frame.primary_held,
        camera_distance_held: frame.camera_distance,
        jump: frame.jump,
        punch: frame.attack == Some('J'),
        kick: frame.attack == Some('K'),
        grab: frame.attack == Some('L'),
        backfist: frame.attack == Some('I'),
        ..default()
    };
    intent.receive(&controls.as_deref().copied().unwrap_or_default(), PlayerSlot::FIRST,
        grapple.as_deref(), run.ticks + 1, buttons, None);
}

fn reset_target_selection(run: Res<StageRun>, mut target: ResMut<crate::game::PlayerTargetSelections>) {
    if !run.started {
        *target = PlayerTargetSelections::default();
    }
}

fn begin_stage(
    mut commands: Commands,
    stage: Res<StageBlueprint>,
    mut collision: ResMut<WorldCollision>,
    mut camera: ResMut<CameraHeading>,
    dev: Res<DevStart>,
    mut run: ResMut<StageRun>,
    mut slots: ResMut<ActorSlots>,
    mut items: ResMut<WorldItems>,
    mut world_effects: ResMut<world_effects::WorldEffects>,
    mut corpse_drops: ResMut<CorpseDrops>,
    mut combat: ResMut<CombatDirector>,
    input_and_prior_pose: (ResMut<PlayerIntents>, ResMut<PlayerPosesBeforeUpdate>, ResMut<crate::modern_controls::PlayerModernInputMemories>),
    mut grapple: ResMut<PlayerGrapple>,
    life_owners: (ResMut<PlayerLives>, ResMut<PlayerRunTerminal>, Option<ResMut<crate::local_coop::ReadyPlayers>>),
    stage_hosts: (Option<ResMut<super::player_life::CampaignPlayerState>>, Option<ResMut<crate::stage21_object_host::Stage21ObjectHost>>, Option<Res<car_frame_motion::CarFrameProfiles>>,
        Option<ResMut<scene_update_order::SceneUpdateOrder>>,Option<Res<crate::scripted_object_runtime::SequenceObjects>>,Option<Res<crate::cryo_chamber_host::CryoChamberRuntime>>,Option<Res<crate::stage41_host::Stage41Host>>,Res<MotionProfile>,Option<ResMut<crate::telemetry::Telemetry>>),
    existing: Query<Entity, Or<(With<Fighter>, With<BikeActor>, With<Prop>, With<WorldObjectVisual>)>>,
) {
    let (mut lives, mut terminal, pair) = life_owners;
    let (mut continued, mut stage21, car_frames, mut scene_order, sequence_objects, cryo, subway, motion, mut diagnostics) = stage_hosts;
    if run.started {
        return;
    }
    let pair = pair.and_then(|mut ready| ready.0.take());
    if pair.is_none() {
        lives.clear_dormant_for_solo();
        commands.remove_resource::<crate::player_motion::SecondaryPlayerMotion>();
    }
    terminal.reset();
    let player_config=match crate::player_configuration::PlayerConfiguration::from_selection(motion.player_character()) {
        Ok(config)=>config,Err(error)=>{error!("cannot configure selected player: {error}");return;}
    };
    let entry_health=match continued.as_ref() {
        Some(state)=>match crate::player_configuration::PlayerEntryHealth::carried(state.health) {
            Ok(entry)=>entry,Err(error)=>{error!("cannot preserve player entry health: {error}");return;}
        },
        None=>crate::player_configuration::PlayerEntryHealth::FreshGame,
    };
    if let Some(host)=stage21.as_deref(){if let Err(error)=host.validate_prop_profiles(&stage.props){error!("cannot bind Stage21 source Prop owners: {error}");return;}}
    if let Some(order)=scene_order.as_deref_mut(){
        if order.stage()!=&stage.stage_id{error!("scene order belongs to another stage");return;}
        order.reset_for_new_attempt();
        if let Some(host)=subway.as_deref(){if let Err(error)=host.bind_scene_update_owners(order){error!("scene order subway registration: {error}");return;}}
        if let Some(objects)=sequence_objects.as_deref(){
            if let Err(error)=objects.bind_scene_update_owners(order){error!("scene order canonical registration: {error}");return;}
            if let Some(cryo)=cryo.as_deref(){
                if let Err(error)=cryo.bind_scene_update_owners(objects,order){error!("scene order cryo registration: {error}");return;}
            }
        }
    }
    for entity in &existing {
        commands.entity(entity).despawn();
    }
    commands.remove_resource::<player_session::SessionPlayers>();
    //Old actor despawns latch their coordinates. Clear only AFTER those
    //commands; restored started runs returned above and retain saved history.
    commands.queue(|world:&mut World|world.resource_mut::<WorldItems>().clear_retired_guidance_targets());
    //43FE90 fresh-stage cache reset follows old-owner removal, before spawn.
    commands.insert_resource(actor_pose_pool::ActorPosePool::default());
    commands.insert_resource(cached_actor_geometry::ActorFrameGeometry::default());
    collision.reset_dynamic_objects();
    if let Some(host)=stage21.as_deref(){if let Err(error)=host.install_collision_identities(&mut collision){error!("cannot bind Stage21 collision source identities: {error}");return;}}
    corpse_drops.reset(collision.executable())
        .expect("FFORCE.EXE corpse drop table");
    //432680 preserves C5DE58 across fresh layout/attempt initialization.
    let retained_scene_clock=run.scripted_sequence.state.timer;
    *run = StageRun::default();
    run.scripted_sequence.state.timer=retained_scene_clock;
    actor_environment_suffix::queue_reset_for_attempt(&mut commands);
    slots.reset();
    combat.reset_source_controller_clock();
    items.reset(&stage.ground_items);
    world_effects.reset(collision.executable())
        .expect("FFORCE.EXE effect trigonometry tables");
    let (mut intents, mut prior_poses, mut modern_inputs) = input_and_prior_pose;
    *intents = PlayerIntents::default();
    *prior_poses = PlayerPosesBeforeUpdate::from_solo(*prior_poses.get(PlayerSlot::FIRST));
    *modern_inputs = default();
    commands.queue(clear_device_state);
    *grapple = PlayerGrapple::default();
    if let Some(remaining) = dev.lives {
        lives.get_mut(crate::game::PlayerSlot::FIRST).remaining = remaining;
    }
    if let Some(diagnostics)=diagnostics.as_deref_mut(){diagnostics.begin_ordinary_decision_epoch(run.ticks,"fresh_stage_attempt");}
    run.started = true;
    run.wave = dev
        .wave
        .unwrap_or(0)
        .min(stage.waves.len().saturating_sub(1));
    if let Some(wave) = stage.waves.get(run.wave) {
        combat.set_source_claim_limit(wave.claim_limit);
    }
    run.section = if matches!(stage.stage_id.as_str(), "13" | "14" | "15") {
        StageSection::Opening
    } else if stage.stage_id.as_str() == "12" {
        match (run.wave, dev.arm_gate) {
            (5, true) => StageSection::GateArmed,
            (5.., _) => StageSection::GateOpened,
            _ => StageSection::Opening,
        }
    } else if dev.arm_gate {
        StageSection::GateArmed
    } else if run.wave >= 4 {
        StageSection::VehicleComplete
    } else if run.wave >= 3 {
        StageSection::BeyondGate
    } else if run.wave >= 1 {
        StageSection::GateOpened
    } else {
        StageSection::Opening
    };
    // Stage 13 starts with the 00432680 moving-hall lock. Other stages
    // install their opening script event immediately.
    let initial_wave = run.wave;
    run.progress = if stage.stage_id.as_str() == "13" {
        run.hall = Some(Stage13Hall::source_initial());
        StageProgress::WaitingForHall {
            wave_index: initial_wave,
        }
    } else if stage.stage_id.as_str() == "21" && initial_wave >= 2 {
        let host = stage21.as_mut().expect("Stage 21 object host");
        host.stage_state = if initial_wave == 2 { 0 } else { initial_wave as i32 - 1 };
        let super::content::WaveKind::Locked(command) = stage.waves[initial_wave].kind else {
            panic!("Stage 21 developer start must select a locked event");
        };
        host.install_lock(command).expect("Stage 21 developer event command");
        StageProgress::WaitingForGate { wave_index: initial_wave }
    } else if stage.stage_id.as_str() == "12" && dev.arm_gate && initial_wave == 5 {
        StageProgress::WaitingForGate {
            wave_index: initial_wave,
        }
    } else {
        // 00440d40 first runs 0042cce0 after the actor/world pass. Read the
        // opening event on fixed tick one, then begin its spawn delay on the
        // following tick. Installing Spawning during setup ran the first
        // event one callback early for both Stage 11 and Stage 21.
        StageProgress::WaitingForEnemies
    };
    if stage.stage_id.as_str() != "13"
        && !matches!(run.progress, StageProgress::WaitingForEnemies)
    {
        run.wave += 1;
    }
    let player_start = dev
        .position
        .or_else(|| {
            if matches!(stage.stage_id.as_str(), "12" | "13" | "14" | "15") {
                return None;
            }
            dev.wave
                .and_then(|wave| stage.waves.get(wave))
                // Sequence actor coordinates are relative to the moving
                // sequence origin, not valid player positions in the world.
                .filter(|wave| !matches!(wave.kind, super::content::WaveKind::Sequence(_)))
                .and_then(|wave| wave.spawns.first())
                .map(|spawn| spawn.enemy.position + Vec2::new(0.0, -2.0))
        })
        .unwrap_or(stage.player_start);
    // PC 00440d40 takes the stage's initial camera state into the first
    // actor update, then invokes the stage camera callback afterward.
    camera.reset(stage.starting_camera_heading, player_start);
    if let Some(pair) = pair {
        camera.apply_player_start(pair.camera);
        let entitled = continued.as_deref_mut().is_some_and(|state| std::mem::take(&mut state.entry_weapon_reward));
        pair.publish(&mut commands, entitled, collision.executable(), &mut combat, &mut items);
    } else {
        let initial_heading = dev.heading.unwrap_or(stage.player_initial_heading);
        let mut equipment = PlayerEquipment::default();
        if let Some(carry) = continued.as_deref_mut() {
            crate::entry_weapon_reward::apply(carry.entry_weapon_reward, carry.health > 0,
                super::world_collision::FixedPoint::from_world(player_start), collision.executable(),
                &mut combat, &mut items, &mut equipment).expect("validated source entry reward table");
            carry.entry_weapon_reward = false;
        }
        //An explicit developer equipment override replaces the reward, but never
        //changes the source reward's RNG draw. Ordinary entries have no override.
        if dev.give_item_model.is_some() {
            for slot in [equipment.left.take(), equipment.right.take()].into_iter().flatten() {
                items.slots[slot].location = ItemLocation::Removed;
            }
            equipment.right_model = None;
        }
        if let Some(model) = dev.give_item_model {
            if let Some((slot, item)) = items.slots.iter_mut().enumerate()
                .find(|(_, item)| item.model_id == model && item.location == ItemLocation::Ground)
            {
                item.location = ItemLocation::Held;
                if dev.give_item_left { equipment.left = Some(slot); }
                else { equipment.right = Some(slot); equipment.right_model = Some(model); }
                info!("developer start equipped source item {model:#x} slot {slot} left={}", dev.give_item_left);
            } else if model == 0x1fa || dev.spawn_probe_item {
                // The PC Stage 11 car breakup drops a four-use bazooka. A model
                // probe may seed any source-table item without stage setup.
                if let Some(slot) = items.spawn_dev_held_item(
                    model, i16::from(fighting_force_pc_core::pc_stage_initial_state::item_default_use_count(model as i16)),
                    super::world_collision::FixedPoint::from_world(player_start),
                    initial_heading as i16,
                ) {
                    if dev.give_item_left { equipment.left = Some(slot); }
                    else { equipment.right = Some(slot); equipment.right_model = Some(model); }
                    info!("developer start equipped model {model:#x} slot {slot} left={}", dev.give_item_left);
                } else {
                    error!("developer item start could not allocate model {model:#x}");
                }
            } else {
                error!("developer item start needs source ground model {model:#x}");
            }
        }
        if let Some(uses) = dev.give_item_uses {
            for slot in [equipment.right, equipment.left].into_iter().flatten() {
                items.slots[slot].use_count = uses;
            }
        }
        if dev.give_item_on_ground {
            for slot in [equipment.right.take(), equipment.left.take()].into_iter().flatten() {
                let item = &mut items.slots[slot];
                item.location = ItemLocation::Ground;
                item.position = FixedPoint::from_world(dev.ground_item_position.unwrap_or(player_start));
                item.y_fixed = 0;
                item.free_motion = None;
                info!("developer ground item slot{slot} model={:#x} position={:?}",item.model_id,item.position);
            }
            equipment.right_model = None;
        }
        let player_entity=commands.spawn(player_actor::PlayerActorBundle::solo(
            player_config,entry_health,continued.as_ref().map_or(0,|state|state.bonus_tokens),
            continued.as_ref().map_or(0,|state|state.contact_grace),
            player_start,initial_heading,equipment,
        )).id();
        commands.insert_resource(player_session::SessionPlayers::solo(player_entity));
    }
    for prop in &stage.props {
        if prop.kind == PropKind::Gate && dev.wave.unwrap_or(0) >= 1 && !dev.arm_gate {
            continue;
        }
        let mut body=Prop {
            kind: prop.kind,
            model_id: prop.model_id,
            source_mpd_offset: prop.source_mpd_offset,
            source_position: prop.source_position,
            source_heading: prop.source_heading,
            collision_order: prop.collision_order,
            collision_code: prop.collision_code,
            attack_shape: prop.attack_shape.clone(),
            car_phase: (prop.collision_code == 10).then(|| CarBodyPhase::from_source_model(prop.model_id)),
            shell: if prop.model_id == 0x2d0 {
                use fighting_force_pc_core::pc_vehicle_shell_init::{SceneObject, expand_shell};
                let mut body = SceneObject { model: prop.model_id,
                    position: [prop.source_position.x,0,prop.source_position.z], heading: prop.source_heading };
                let mut following = SceneObject { model: 0, position: [0;3], heading: 0 };
                expand_shell(body.model,body.position[0],body.position[2],&mut body,&mut following);
                Some(VehicleShellState { following, pitch_target: 0, roll_target: 0, loop_sound_handle: 0,
                    break_phase: 0, channel_plus_one: 0, sound_ticks: 0,
                    draw_pose: fighting_force_pc_core::pc_vehicle_shell_motion::DrawPose { model: prop.model_id,
                        translation_y: 0x280000,heading: body.heading,pitch_angle: 0,roll_angle: 0 } })
            } else { None },
            car_alarm_sound: None,car_frame:None,parked_wheels:None, car_wreck:None, pimpcar_motion:None,stage21_motion:None,vehicle_body:None,
            // Callback ownership comes from the initialized PC registry, not
            // the attackable-prop label (SECDOOR1 is not a Gate PropKind).
            gate_motion: prop_update_service::is_gate_callback(prop.model_id)
                .expect("initialized static callback registry")
                .then(|| {
                    let mut motion=GateMotion::at(prop.source_position);
                    let source_slot=(0..collision.source_collision_count())
                        .find(|&record|collision.object_order_for_record(record)==Some(prop.collision_order))
                        .and_then(|record|collision.linked_scene_slot(record));
                    if let Some(row)=source_slot.and_then(|slot|sequence_objects.as_deref().and_then(|objects|objects.ordered_row(slot))){
                        motion.hit_timer=row.initializer.at_16;
                        motion.base_x=row.initializer.at_1c;
                        motion.base_z=row.initializer.at_1a;
                        motion.angle=row.orientation.pitch as i16;
                        motion.extra_timer=row.initializer.at_1a;
                    }
                    motion
                }),
            jeep_body: (prop.collision_code == 13).then_some(JeepBreakState {
                object_field_16: 0,
                object_field_20: 0,
            }),
            traffic_speed: (0x4e..=0x54).contains(&prop.model_id).then_some(0),
            bounce_y_fixed: 0,
            bounce_angle: 0,
            impact_ticks: 0,
            smoke_ticks: 0,
            tilt_angle: 0,
            roll_angle: 0,
            health: prop.health,
        };
        if car_frame_motion::callback_kind(body.model_id).expect("source car update metadata").is_some() && body.shell.is_none(){
            car_frames.as_ref().expect("initialized car frame profiles absent").seed(&mut body).expect("exact initialized car frame identity");
        }
        let entity=commands.spawn_empty().id();
        if let Some(host)=stage21.as_deref_mut(){host.bind_prop(&mut body,entity).expect("validated Stage21 source Prop transfer");}
        commands.entity(entity).insert(body);
        if let Some(order)=scene_order.as_deref_mut(){
            let source_slot=(0..collision.source_collision_count()).find(|&record|collision.object_order_for_record(record)==Some(prop.collision_order))
                .and_then(|record|collision.linked_scene_slot(record));
            if let Some(source_slot)=source_slot{
                if let Err(error)=order.slot(source_slot).and_then(|slot|order.bind_prop(slot,entity)){error!("scene order Prop registration: {error}");}
            }else{error!("scene order Prop has no exact source slot (collision order{})",prop.collision_order);}
        }
    }
    if let(Some(host),Some(order))=(stage21.as_deref(),scene_order.as_deref_mut()){if let Err(error)=host.bind_scene_update_owners(order){error!("cannot bind Stage21 source scene order: {error}");}}
    static_scene_rows::queue_claim_after_props(&mut commands);
    stage13_hall_host::queue_install(&mut commands);
    commands.queue(|world:&mut World|{if let Err(error)=street_scene_callbacks::install(world){error!("cannot initialize source street callbacks: {error}");}});
    stage14_explosion_control::queue_install(&mut commands);
    stage15_opening_control::queue_install(&mut commands);
    commands.queue(|world:&mut World|stage22_demolition_control::install(world).expect("actual Stage22 scene/emitter owners"));
    commands.queue(|world:&mut World|stage12_gate_cleanup::install(world).expect("actual Stage12 post-static cleanup owners"));
    static_frame_pipeline::queue_install(&mut commands);
    info!(
        "stage started at {:?}; {} waves; active wave {}; {} attackable objects",
        player_start,
        stage.waves.len(),
        initial_wave + 1,
        stage.props.len(),
    );
}

#[path="player_session.rs"]
pub(crate) mod player_session;


fn advance_camera_heading(
    mut camera: ResMut<CameraHeading>,
    mut combat:ResMut<CombatDirector>,
    intents: Res<PlayerIntents>,
    mut run: ResMut<StageRun>,
    stage: Res<StageBlueprint>,
    mut items: ResMut<WorldItems>,
    mut collision: ResMut<WorldCollision>,
    mut sounds: ResMut<SoundCueQueue>,
    mut exit: MessageWriter<AppExit>,
    stage21: Option<Res<crate::stage21_object_host::Stage21ObjectHost>>,
    script_gate: Option<Res<crate::script_gate_runtime::ScriptGateRuntime>>,
    stage41: Option<Res<crate::stage41_host::Stage41Host>>,
    player: crate::camera_heading::CameraPlayerRows,
    player_context:(Option<Res<player_session::SessionPlayers>>,Res<PlayerLives>),
    camera_actors: camera_subjects::Rows,
    props:Query<&Prop>,
) {
    let intent = intents.get(PlayerSlot::FIRST);
    let(session,lives)=player_context;
    //Normal Solo startup/restore installs its exact actor ID. Legacy headless
    //fixtures retain the single-player fallback, never inferred pair admission.
    let legacy;
    let entities=if let Some(session)=session.as_deref(){session.entities()}else{
        let Ok((entity,..))=player.single()else{return};
        legacy=[entity];&legacy
    };
    let players=match crate::camera_heading::CameraPlayers::project_query(&player,&lives,entities){
        Ok(players)=>players,
        Err(error)=>{error!("source camera player roster: {error}");exit.write(AppExit::error());return},
    };
    {
        camera.distance_input = intent.camera_distance_active;
        debug!("camera distance at tick {}: held={} active={}", run.ticks + 1, intent.camera_distance_held, intent.camera_distance_active);
        if let Some(address) = run.pending_source_callback() {
            error!("stage source callback {address:#010x} is untranslated; ending diagnostic");
            exit.write(AppExit::error());
            return;
        }
        let subjects=match camera_subjects::collect(&camera_actors){
            Ok(subjects)=>subjects,
            Err(error)=>{error!("source camera roster: {error}");exit.write(AppExit::error());return},
        };
        let item_views = std::array::from_fn(|slot| {
            items.slots.get(slot).map_or_else(
                fighting_force_pc_core::pc_hover_bike_camera::CameraItem::default,
                |item| fighting_force_pc_core::pc_hover_bike_camera::CameraItem {
                    model: if item.location == ItemLocation::Removed {-1} else {item.model_id},
                    position:[item.position.x,item.position.z],
                })
        });
        let stage21_frame=stage21.as_deref().map(|host|{
            let prop=host.camera_prop_owner().map(|entity|props.get(entity).map_err(|_|"camera Stage21 Prop reference is missing")).transpose()?;
            host.camera_input(prop)
        }).transpose();
        if stage.stage_id.campaign_index()==Some(4){stage15_opening_control::camera_audio(run.ticks.wrapping_add(1),&mut combat,&mut sounds);}
        let result=stage21_frame.and_then(|frame|camera.advance_with_player_input(players,subjects,&mut run,frame,script_gate.as_deref(),stage41.as_deref(),Some(&item_views)));
        if result.is_ok() && stage.stage_id.as_str()=="63" {
            let ambient=camera.stage63_ambient(run.ticks as u32).expect("source ambient sine table");
            sounds.set_volume(ambient.sound_id,ambient.volume);
            sounds.set_frequency(ambient.sound_id,ambient.frequency);
        }
        if matches!(result,Ok(true)) {
            if let Err(error)=complete_floor_boundary(&mut run,&mut items,&mut collision) {
                error!("camera floor-control boundary failed: {error}");
                exit.write(AppExit::error());
                return;
            }
            info!("Stage63 camera boundary opened retained floor and retired south-side items");
        }
        if let Err(error)=result {
            error!("stage camera failed: {error}");
            if matches!(stage.stage_id.as_str(), "15" | "41" | "42" | "51" | "61" | "62" | "63" | "65") {
                // End the diagnostic on a source camera failure instead of
                // running with stale camera state.
                exit.write(AppExit::error());
            }
        }
    }
}


///00408410 boundary writes after target smoothing and the source crossing test.
pub(super) fn complete_floor_boundary(run:&mut StageRun,items:&mut WorldItems,collision:&mut WorldCollision)
    ->Result<(),String> {
    collision.set_floor_control(3)?;
    run.scripted_sequence.state.script_locked=false;
    run.scripted_sequence.state.stage_phase+=1;
    for item in &mut items.slots {
        if item.location != ItemLocation::Removed && item.position.z < -0x11d0_0000 {
            item.model_id=-1;
            item.location=ItemLocation::Removed;
        }
    }
    Ok(())
}

fn tick_fighters(
    time: Res<Time<Fixed>>,
    mut fighters: Query<(
        &mut Fighter,
        Option<&mut EnemyBrain>,
        Option<&mut PlayerStride>,
    )>,
) {
    let dt = time.delta_secs();
    for (mut fighter, brain, stride) in &mut fighters {
        let mut brain = brain;
        let mut stride = stride;
        if let Some(brain) = &mut brain {
            brain.attack_completion = None;
        }
        fighter.stagger = (fighter.stagger - dt).max(0.0);
        if let Some(attack) = &mut fighter.attack {
            attack.frame += 1;
            if attack.frame >= attack.duration {
                // Ordinary callbacks 00435b00/00434220 resume navigation.
                // Keep the existing slot 0x1d rule for other actor tables;
                // their separate completion rules still need auditing.
                let navigation = attack.suit_strike.is_some_and(|slot| {
                    brain.as_ref().is_some_and(|brain| {
                        fighting_force_pc_core::pc_enemy_action_table::ordinary_navigation_completion(
                            brain.source_type, slot,
                        )
                    })
                });
                let kick_get_up = attack.suit_strike == Some(0x1c)
                    && brain.as_ref().is_some_and(|brain| {
                        !matches!(brain.source_type, 0x1c | 0x20 | 0x30 | 0x32)
                            && u16::try_from(brain.source_type).ok()
                                .and_then(|kind| fighting_force_pc_core::pc_animation_bank_registry::actor_table(kind).ok())
                                .is_some_and(|table| table.low_kick_requires_get_up())
                    });
                let completion = if kick_get_up {
                    EnemyAttackCompletion::GetUpRear
                } else if navigation || attack.suit_strike == Some(0x1d) {
                    EnemyAttackCompletion::Navigation
                } else {
                    EnemyAttackCompletion::CloseCombat
                };
                let completed = attack.clip;
                fighter.attack = None;
                if let Some(stride) = &mut stride {
                    stride.completed_attack = Some(completed);
                    if matches!(completed,AttackClip::Named("JUMPS1")){stride.jump=None;}
                }
                if let Some(brain) = &mut brain {
                    brain.attack_completion = Some(completion);
                }
            }
        }
    }
}

/// 00449580 decrements the one-tick latch, then004495d0 refreshes held0x200.
fn sample_camera_distance(intents: ResMut<PlayerIntents>, lives: Res<PlayerLives>) {
    let mut intent = intents.map_unchanged(|bank| bank.get_mut(PlayerSlot::FIRST));
    if !lives.get(crate::game::PlayerSlot::FIRST).is_dying() { intent.camera_distance_active = intent.camera_distance_held; }
}

/// PC 0043b000 decrements positive actor +0x4a after enemy callbacks and
/// before the actor-motion pass. The hit total controls fall selection.
fn decay_actor_hit_totals(mut fighters: Query<&mut Fighter>,mut bikes:Query<&mut bike_integrity::BikeIntegrity,With<BikeActor>>) {
    for mut fighter in &mut fighters {
        if fighter.hit_total > 0 {
            fighter.hit_total -= 1;
        }
    }
    for mut integrity in &mut bikes{integrity.decay_hit_total();}
}

fn finish_impact_tick(mut effects: ResMut<ImpactEffects>) {
    effects.finish_tick();
}

fn clear_held_action_input(intent: &mut PlayerIntent) {
    intent.action_buffers = PlayerActionBuffers::default();
    intent.camera_distance_active = false;
    intent.queued_attack = None;
    intent.queued_attack_expires_at = 0;
    intent.queued_jump = false;
    intent.queued_jump_expires_at = 0;
    intent.primary_buffer_expires_at = 0;
}

fn start_held_strike(phase: HeldStrike, motion: &MotionProfile, fighter: &mut Fighter,
    body: &mut Body, stride: &mut PlayerStride, heading: u16, math: &MotionMath, dt: f32,contacts:&mut ActorContactHistory) {
    let clip = &motion.held_strikes[phase.clip()];
    contacts.clear();
    stride.completed_attack = None;
    stride.stand_frame = None;
    stride.moving = false;
    fighter.attack = Some(Attack { event_count: 0, kind: AttackKind::Grab,
        clip: AttackClip::Named(phase.clip()), suit_strike: None,
        duration: clip.steps.len() as u16, frame: 0, });
    body.velocity = math.displacement(RootStep {
        lateral: stride.last_root.lateral, forward: clip.entry.forward,
    }, heading) / dt;
    stride.last_root = clip.steps[0];
}

fn player_contact_joint(motion: &MotionProfile, attack: Attack, selected_joint: Option<u8>) -> Option<u8> {
    // Contact eligibility comes from the authored clip. Pairing actions have
    // no ordinary contacts; HEAD1 does, despite sharing the interaction kind.
    let clip_index = match attack.kind {
        AttackKind::Punch => match attack.clip.name(motion) {
            "PUNCH2" => 1,
            "PUNCH3" => 2,
            _ => 0,
        },
        AttackKind::Kick if attack.clip.name(motion) == "KICK2" => 5,
        AttackKind::Kick => 3,
        AttackKind::Grab => 4,
        AttackKind::Special | AttackKind::Backfist => 0,
    };
    let contacts = match attack.clip.name(motion) {
        "360SPIN" => &motion.special_attack.contacts,
        "HEAD1" => &motion.head_contacts,
        "SLAP1A"|"SLAP1B"|"SLAP1C"|"SLAP1D"|"SLAP1E"|"PUNCH4"|"PUNCH5"|"KNEE2"|"AGRAB2"|"APUNCH4A"|"APUNCH4B"|"APUNCH4C"|"APUNCH4D"|"GRAB2"|"GRAB2A"|"THROW2"=>&motion.bound_player_motion(attack.clip.name(motion))?.contacts,
        "THROW1" => &motion.held_strikes["THROW1"].contacts,
        "KNEE1" | "PUNCH4A" | "PUNCH4B" | "PUNCH4C" | "PUNCH4D" => &motion.held_strikes[attack.clip.name(motion)].contacts,
        "BFIST1" | "BFIST2" => &motion.backfist_attacks[attack.clip.name(motion)].contacts,
        "KICK3" => &motion.low_kick_contacts,
        "KICK4" => &motion.jump_kick_contacts,
        "JUMPS1" => &motion.bound_player_motion("JUMPS1")?.contacts,
        "JUMPS2" | "SLIDE1" => &motion.running_attacks[attack.clip.name(motion)].contacts,
        _ => &motion.player_contacts[clip_index],
    };
    contacts
        .iter()
        .find(|(frame, joint)| *frame == attack.frame && selected_joint.is_none_or(|selected| selected == *joint))
        .map(|(_, joint)| *joint)
}

#[derive(SystemParam)]
struct PlayerEventInputs<'w, 's> {
    controls: Option<Res<'w,crate::modern_controls::ModernControlsSettings>>,
    feedback: Option<ResMut<'w,control_feedback::Feedback>>,
    rails: ResMut<'w, rail_weapon::ExtractedRails>,
    screens:kick_screen::SceneInputs<'w>,
    frame_geometry:Option<Res<'w,cached_actor_geometry::ActorFrameGeometry>>,
    props: ParamSet<'w,'s,(Query<'w,'s,&'static Prop>,Query<'w,'s,&'static mut Prop>)>,
    stage:Res<'w,StageBlueprint>,
    sequence:Option<ResMut<'w,crate::scripted_object_runtime::SequenceObjects>>,
    trails: ResMut<'w, crate::action_trails::ActionTrails>,
    sounds: ResMut<'w, SoundCueQueue>,
    telemetry: ResMut<'w, Telemetry>,
    assets: Res<'w, CharacterAssets>,
    poses: Res<'w, PlayerPosesBeforeUpdate>,
    effects: ResMut<'w, WorldEffects>,
    enemy_grab: ResMut<'w, enemy_grab::EnemyGrab>,
}

#[derive(SystemParam)]
struct GrappleEnemyInputs<'w, 's> {
    commands: Commands<'w,'s>,
    target:ResMut<'w, crate::game::PlayerTargetSelections>,
    slots:Res<'w,ActorSlots>,
    identity_only:Query<'w,'s,(&'static ActorSlot,&'static EnemyBrain),(With<Enemy>,Without<Player>,Without<Fighter>)>,
    bike_identity:Query<'w,'s,(&'static ActorSlot,&'static ScriptedActorPlayback),(With<BikeActor>,Without<Enemy>,Without<Player>)>,
    entities: Query<'w,'s,(Entity,&'static ActorSlot),With<Enemy>>,
    mounted: Query<'w,'s,&'static MountedRider,With<Enemy>>,
    dedicated_actions: DedicatedNpcActions<'w,'s>,
    dedicated_planning: DedicatedNpcPlanning<'w,'s>,
    histories:Query<'w,'s,&'static mut ActorContactHistory,(With<Enemy>,Without<Player>)>,
    carry:Query<'w,'s,&'static mut actor_carry_state::ActorCarryState,(With<Enemy>,Without<Player>)>,
    reactions: Query<'w, 's, (&'static ActorSlot, &'static EnemyReaction), With<Enemy>>,
    jump_actions:Query<'w,'s,(Option<&'static EnemyStartupAction>,Option<&'static mut npc_action_state::PendingNpcReaction>),With<Enemy>>,
    slam_bikes:Query<'w,'s,&'static mut BikeActor,(With<BikeActor>,Without<Enemy>,Without<Player>)>,
    equipment: Query<'w, 's, (&'static ActorSlot, &'static mut EnemyEquipment, Option<&'static SimulationPose>), With<Enemy>>,
    characters: Query<'w, 's, (&'static ActorSlot, &'static CharacterId), With<Enemy>>,
    nearby: Query<
        'w,
        's,
        (&'static ActorSlot, &'static mut Body, &'static mut Fighter, &'static mut EnemyBrain,
         Option<&'static Stage13Drop>,Option<&'static crate::actor_elevation::ActorElevation>,Option<&'static EnemyReaction>),
        (With<Enemy>, Without<Player>,With<Fighter>),
    >,
}

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct ArmedGrabPrepareParams<'w, 's> {
    probe: Option<ResMut<'w, ArmedGrabProbe>>,
    run: Res<'w, StageRun>,
    camera: Res<'w, CameraHeading>,
    assets: Res<'w, CharacterAssets>,
    intents: ResMut<'w, PlayerIntents>,
    items: ResMut<'w, WorldItems>,
    player: Query<'w, 's, (Entity,&'static mut Fighter, &'static mut Body, &'static mut PlayerStride, &'static mut PlayerHeading), (With<Player>, Without<Enemy>)>,
    enemies: Query<'w, 's, (
        &'static ActorSlot, &'static CharacterId, &'static mut Fighter, &'static mut Body, &'static mut EnemyBrain,
        &'static mut EnemyEquipment, &'static mut SimulationPose,
    ), (With<Enemy>, Without<Player>, Without<EnemyReaction>)>,
}
pub(crate) fn prepare_armed_grab_probe(params:ArmedGrabPrepareParams<'_, '_>) {
    let mut actors=params.player.iter().map(|(entity,..)|entity);
    let subject=actors.next().filter(|_|actors.next().is_none());
    drop(actors);
    prepare_armed_for(subject,crate::game::PlayerSlot::FIRST,params);
}

pub(crate) fn prepare_armed_for(subject:Option<Entity>, owner:crate::game::PlayerSlot,params:ArmedGrabPrepareParams<'_, '_>) {
    let ArmedGrabPrepareParams { probe, run, camera, assets, intents, mut items, mut player, mut enemies } = params;
    let mut intent = intents.map_unchanged(|bank| bank.get_mut(owner));
    let Some(mut probe) = probe else { return };
    if probe.expected.is_some() || probe.completed { return }
    let Some(subject)=subject else{return};
    let Ok((_entity,mut hawk, mut hawk_body, mut stride, mut heading)) = player.get_mut(subject) else { return };
    let Some((slot, character, mut target, mut target_body, mut brain, mut equipment, mut visual)) =
        enemies.iter_mut().find(|(_, _, fighter, _, brain, _, _)| {
            fighter.health > 0 && brain.source_type != 0x32
        }) else { return };
    brain.birth_frame = None;
    brain.weapon_phase = None;
    brain.motion = EnemyMotion::Walk;
    brain.motion_frame = 0;
    target.attack = None;
    visual.clip = brain.motion_clip().to_owned();
    visual.frame = 0;
    let point = assets.enemy_held_release_points(
        *character, &visual.clip, visual.frame, target_body.position,
        brain.heading_index, camera.pose(),
    ).expect("Stage 11 armed grab pose")[0];
    let item_slot = items.spawn_actor_held_item(
        0x1f3, 5, target_body.source_position,
    ).expect("Stage 11 armed grab item slot");
    equipment.right = Some(item_slot);
    equipment.left = None;
    let hawk_position = target_body.position + Vec2::new(0.0, -0.5);
    hawk_body.position = hawk_position;
    hawk_body.source_position = FixedPoint::from_world(hawk_position);
    let from = hawk_body.source_position;
    let to = target_body.source_position;
    heading.index = enemy_steering::bearing_source(
        (from.x >> 16, from.z >> 16), (to.x >> 16, to.z >> 16),
    ) / 32;
    hawk.facing = enemy_steering::facing(heading.index);
    hawk.attack = None;
    stride.moving = true;
    stride.running = false;
    stride.turn_frame = None;
    stride.jump = None;
    stride.reaction = None;
    intent.movement = Vec2::ZERO;
    intent.queued_jump = false;
    intent.queued_attack = Some(AttackKind::Grab);
    intent.queued_attack_expires_at = run.ticks + 20;
    probe.expected = Some((*slot, item_slot, point));
    info!("armed-grab probe prepared enemy slot {} item slot {}", slot.0, item_slot);

}


#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct ArmedGrabCheckParams<'w> {
    probe: Option<ResMut<'w, ArmedGrabProbe>>,
    grapple: Res<'w, PlayerGrapple>,
    items: Res<'w, WorldItems>,
    exit: MessageWriter<'w, AppExit>,
}
pub(crate) fn check_armed_grab_probe(params:ArmedGrabCheckParams<'_>) {
    check_armed_for(params);
}

pub(crate) fn check_armed_for(params:ArmedGrabCheckParams<'_>) {
    let ArmedGrabCheckParams { probe, grapple, items, mut exit } = params;
    let Some(mut probe) = probe else { return };
    let Some((slot, item_slot, point)) = probe.expected.take() else { return };
    assert_eq!(grapple.active_for(crate::game::PlayerSlot::FIRST).map(|pair| pair.slot), Some(slot), "armed enemy grab did not start");
    let item = &items.slots[item_slot];
    assert_eq!(item.location, ItemLocation::Dropped, "armed enemy retained its item");
    assert_eq!(item.position, FixedPoint { x: point[0], z: point[2] });
    assert_eq!(item.y_fixed, point[1]);
    probe.completed = true;
    println!("armed-grab probe passed: target slot {}, item slot {} dropped at posed hand", slot.0, item_slot);
    exit.write(AppExit::Success);

}


#[path="player_callback.rs"]
mod player_callback;
#[path="paired_life_interval.rs"]
mod paired_life_interval;

#[path = "player_controller.rs"]
mod player_controller;
#[path = "player_attack_requests.rs"]
mod player_attack_requests;
#[path = "player_frame_events.rs"]
mod player_frame_events;
#[path="kick_screen.rs"]
mod kick_screen;

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct PlayerControllerParams<'w, 's> {
    intents: ResMut<'w, PlayerIntents>,
    lives_and_geometry: (ResMut<'w, PlayerLives>,ResMut<'w, PlayerRunTerminal>,Res<'w, cached_actor_geometry::ActorFrameGeometry>),
    dev: Res<'w, DevStart>,
    run: ResMut<'w, StageRun>,
    motion: (Res<'w, MotionProfile>,Option<Res<'w,crate::player_motion::SecondaryPlayerMotion>>),
    damage: Res<'w, DamageRules>,
    motion_math: Res<'w, MotionMath>,
    collision: ResMut<'w, WorldCollision>,
    jump_motion: PlayerEventInputs<'w, 's>,
    items: ResMut<'w, WorldItems>,
    combat: ResMut<'w, CombatDirector>,
    aim_and_grapple: (
        ResMut<'w, PlayerGrapple>,
        ResMut<'w, crate::player_aim::PlayerAim>,
        Query<'w, 's, (&'static ActorSlot,&'static Body,&'static bike_integrity::BikeIntegrity,&'static crate::actor_elevation::ActorElevation),
            (With<BikeActor>,Without<Enemy>,Without<Player>)>,
    ),
    camera: Res<'w, CameraHeading>,
    time: Res<'w, Time<Fixed>>,
    grapple_enemies: GrappleEnemyInputs<'w, 's>,
    player: Query<'w, 's,
        (
            Entity,
            &'static ActorSlot,
            &'static mut Fighter,
            &'static mut Body,
            &'static mut PlayerStride,
            &'static mut PlayerHeading,
            &'static mut PlayerEquipment,
            Option<&'static SimulationPose>,
            &'static mut ActorContactHistory,
            &'static CharacterId,
            &'static mut crate::actor_contact_effect::ActorContactEffect,
            &'static crate::actor_elevation::ActorElevation,
            &'static mut actor_carry_state::ActorCarryState,
            &'static mut player_action_audio::PlayerActionAudio,
            &'static mut player_action_completion::PlayerActionCompletion,
        ),
        (With<Player>,Without<Enemy>),
    >,
}
pub(crate) fn direct_player(mut phases:ParamSet<(
    player_action_audio::ActionAudioPrefixParams<'_, '_>,
    PlayerControllerParams<'_, '_>,
)>) {
    //Isolated controller fixtures include entry audio. The production
    //callback executes that phase before electrical/life and calls only
    //controller_for below, so it cannot stop the same loop twice.
    player_action_audio::advance(phases.p0());
    let params=phases.p1();
    let mut actors=params.player.iter().map(|(entity,..)|entity);
    let subject=actors.next().filter(|_|actors.next().is_none());
    drop(actors);
    controller_for(subject,params);
}

enum ControllerInvocation {Standalone,Prepare,Prefix,AfterPrefix(player_controller::PreparedPrefix),Resume(player_controller::PreparedPlayer)}
enum ControllerOutput {None,Prefix(player_controller::PreparedPrefix),Prepared(player_controller::PreparedPlayer),Resumed{dead_fall_completed:bool}}
pub(crate) fn controller_for(subject:Option<Entity>,params:PlayerControllerParams<'_,'_>) {
    let _=invoke_controller(subject,params,ControllerInvocation::Standalone);
}
fn prepare_controller_for(subject:Option<Entity>,params:PlayerControllerParams<'_,'_>)->Option<player_controller::PreparedPlayer> {
    match invoke_controller(subject,params,ControllerInvocation::Prepare){ControllerOutput::Prepared(p)=>Some(p),_=>None}
}
fn prefix_controller_for(subject:Option<Entity>,params:PlayerControllerParams<'_,'_>)->Option<player_controller::PreparedPrefix> {
    match invoke_controller(subject,params,ControllerInvocation::Prefix){ControllerOutput::Prefix(p)=>Some(p),_=>None}
}
fn prepare_after_prefix_for(subject:Option<Entity>,params:PlayerControllerParams<'_,'_>,prefix:player_controller::PreparedPrefix)->Option<player_controller::PreparedPlayer> {
    match invoke_controller(subject,params,ControllerInvocation::AfterPrefix(prefix)){ControllerOutput::Prepared(p)=>Some(p),_=>None}
}
fn resume_controller_for(subject:Option<Entity>,params:PlayerControllerParams<'_,'_>,prepared:player_controller::PreparedPlayer) {
    let _=invoke_controller(subject,params,ControllerInvocation::Resume(prepared));
}
fn invoke_controller(subject:Option<Entity>,params:PlayerControllerParams<'_,'_>,mode:ControllerInvocation)->ControllerOutput{
    match invoke_admitted_controller(subject,None,params,mode){Ok(out)=>out,Err(error)=>{error!("player controller: {error}");ControllerOutput::None}}
}
fn prefix_controller_for_owner(subject:Entity,owner:PlayerSlot,params:PlayerControllerParams<'_,'_>)->Result<Option<player_controller::PreparedPrefix>,String>{
    Ok(match invoke_admitted_controller(Some(subject),Some(owner),params,ControllerInvocation::Prefix)?{ControllerOutput::Prefix(p)=>Some(p),_=>None})
}
fn prepare_after_prefix_for_owner(subject:Entity,owner:PlayerSlot,params:PlayerControllerParams<'_,'_>,prefix:player_controller::PreparedPrefix)->Result<Option<player_controller::PreparedPlayer>,String>{
    Ok(match invoke_admitted_controller(Some(subject),Some(owner),params,ControllerInvocation::AfterPrefix(prefix))?{ControllerOutput::Prepared(p)=>Some(p),_=>None})
}
fn resume_controller_for_owner(subject:Entity,owner:PlayerSlot,params:PlayerControllerParams<'_,'_>,prepared:player_controller::PreparedPlayer)->Result<bool,String>{
    Ok(match invoke_admitted_controller(Some(subject),Some(owner),params,ControllerInvocation::Resume(prepared))?{ControllerOutput::Resumed{dead_fall_completed}=>dead_fall_completed,_=>false})
}
fn invoke_admitted_controller(subject:Option<Entity>,admitted:Option<PlayerSlot>,params:PlayerControllerParams<'_,'_>,mode:ControllerInvocation)->Result<ControllerOutput,String> {
    let PlayerControllerParams { intents, lives_and_geometry, dev, mut run, motion, damage, motion_math, mut collision, mut jump_motion, mut items, mut combat, aim_and_grapple, camera, time, mut grapple_enemies, mut player } = params;
    let (mut lives, mut terminal, frame_geometry) = lives_and_geometry;
    let (mut grapple, mut shared_aim, bike_aim_candidates) = aim_and_grapple;
    let Some(subject) = subject else { return Ok(ControllerOutput::None); };
    // A second owner only exists in the admitted paired schedule. The live
    // position includes changes already committed by the preceding owner.
    let living_partner = admitted.and_then(|_| player.iter().find_map(|(entity, slot, fighter, body, ..)| {
        let owner = PlayerSlot::new(slot.0).ok()?;
        (entity != subject && fighter.health > 0 && !lives.get(owner).actor_removed())
            .then_some(body.source_position)
    }));
    let Ok((entity, slot, mut fighter, mut body, mut stride, mut heading,
        mut equipment, visual, mut contacts, character, mut electrical,
        elevation, mut carry_state, mut action_audio, mut completion)) = player.get_mut(subject) else {
        if admitted.is_some(){return Err("admitted controller player components vanished".into())}
        return Ok(ControllerOutput::None);
    };
    let Ok(owner) = PlayerSlot::new(slot.0) else {
        if admitted.is_some(){return Err("admitted controller actor outside player slots".into())}
        error!("player controller actor outside player slots: {:?}", slot);
        return Ok(ControllerOutput::None);
    };
    //Only the explicit paired dispatcher admits a second selected owner.
    //Normal adapters retain FIRST; actual slot/owner must agree before writes.
    if admitted.is_some_and(|expected|expected!=owner){return Err("admitted controller owner/actor mismatch".into())}
    if admitted.is_none()&&owner!=PlayerSlot::FIRST{return Err("Solo player controller requires actor slot zero".into())}
    let (primary_motion,secondary_motion)=motion;
    let motion=match crate::player_motion::motion_for_player(&primary_motion,secondary_motion.as_deref(),
        &jump_motion.stage.stage_id,owner,*slot,*character) {
        Ok(profile)=>profile,
        Err(error)=>{if admitted.is_some(){return Err(format!("admitted controller motion owner: {error:?}"))}error!("player controller motion owner: {error:?}");return Ok(ControllerOutput::None);}
    };
    let mut dead_fall_completed=false;
    let prior_pose = *jump_motion.poses.get(owner);
    let mut intent = intents.map_unchanged(|bank| bank.get_mut(owner));
    let identity = player_controller::PlayerControllerIdentity {
        owner, actor: *slot, entity, character: *character,
        living_partner: living_partner.filter(|_| fighter.health > 0),
    };
    let actor=player_controller::PlayerControllerActor {
            fighter: &mut fighter, body: &mut body, stride: &mut stride,
            heading: &mut heading, equipment: &mut equipment, visual,
            contacts: &mut contacts, electrical: &mut electrical, elevation,
            carry_state: &mut carry_state, completion:&mut completion, action_audio: &mut action_audio,
        };
    let services=player_controller::PlayerControllerServices {
            dev: &dev, run: &mut run, motion: &motion, damage: &damage,
            motion_math: &motion_math, collision: &mut collision,
            jump_motion: &mut jump_motion, items: &mut items, combat: &mut combat,
            grapple: &mut grapple, shared_aim: &mut shared_aim,
            bike_aim_candidates: &bike_aim_candidates, camera: &camera,
            delta_secs: time.delta_secs(), grapple_enemies: &mut grapple_enemies,
            lives: &mut lives, terminal: &mut terminal, cooperative:admitted.is_some(),dead_fall_completed:&mut dead_fall_completed,frame_geometry: &frame_geometry,
        };
    Ok(match mode {
        ControllerInvocation::Standalone=>{player_controller::advance_actor(identity,actor,&mut intent,prior_pose,services);ControllerOutput::None},
        ControllerInvocation::Prepare=>player_controller::prepare_actor(identity,actor,&mut intent,prior_pose,services).map_or(ControllerOutput::None,ControllerOutput::Prepared),
        ControllerInvocation::Prefix=>player_controller::prepare_prefix(identity,actor,&mut intent,prior_pose,services).map_or(ControllerOutput::None,ControllerOutput::Prefix),
        ControllerInvocation::AfterPrefix(prefix)=>player_controller::prepare_after_prefix(identity,actor,&mut intent,prior_pose,services,prefix).map_or(ControllerOutput::None,ControllerOutput::Prepared),
        ControllerInvocation::Resume(prepared)=>{player_controller::resume_actor(identity,actor,&mut intent,prior_pose,services,prepared);ControllerOutput::Resumed{dead_fall_completed}},
    })
}

fn decay_player_special_speed(mut player: Query<&mut PlayerStride, With<Player>>) {
    if let Ok(mut stride) = player.single_mut() {
        player_jump::decay_speed(&mut stride.special_speed);
    }
}

fn finish_grapple_release(mut grapple: ResMut<PlayerGrapple>, run: Res<StageRun>) {
    grapple.finish_release_for(crate::game::PlayerSlot::FIRST, run.ticks + 1);
}

struct GuardInputs<'a> {
    opponent: &'a Body,
    opponent_fighter: &'a Fighter,
    opponent_attack_enabled: bool,
    opponent_heading: &'a PlayerHeading,
    primary: bool,
    has_target: bool,
    event_flags: u16,
    tick: u64,
}

/// The PC checks this chance in the suit callback, even while HIT1A is
/// playing. The animation pass follows the callback later in the tick.
fn consider_guard(
    entity: Entity,
    body: &Body,
    brain: &mut EnemyBrain,
    motion: &MotionProfile,
    combat: &mut CombatDirector,
    input: GuardInputs<'_>,
    contacts:&mut ActorContactHistory,
) -> bool {
    let target_category = input
        .opponent_fighter
        .attack
        .map(|attack| motion.enemy_target_category(attack.clip.name(&motion)))
        .unwrap_or(0);
    if !input.has_target
        || !enemy_defense::permits_chance(brain.motion, input.event_flags)
        || !enemy_defense::can_guard(GuardContext {
            enemy: body.position,
            enemy_heading: brain.heading_index,
            target: input.opponent.position,
            target_heading: input.opponent_heading.index,
            target_guardable_attack: input.opponent_attack_enabled
                && matches!(target_category, 1 | 3 | 4),
            eligible_tick: brain.attack_retry_at,
            tick: input.tick,
        })
    {
        return false;
    }
    let word = combat.attack_chance_word();
    if !enemy_defense::chance_passes(brain.attack_chance, word) {
        brain.attack_retry_at = input.tick + enemy_defense::retry_delay(brain.attack_chance);
        info!(
            "enemy {:?} guard declined at tick {}: rng={word} chance={} retry_at={}",
            entity, input.tick, brain.attack_chance, brain.attack_retry_at
        );
        return false;
    }
    if brain.motion == EnemyMotion::BlockHold {
        if brain.motion_frame >= motion.suit_block_hold.len() {
            contacts.clear();
            brain.motion_frame = 0;
            brain.last_root.forward = motion.suit_block_hold_entry.forward;
        }
        info!(
            "enemy {:?} holds guard at tick {} rng={word}",
            entity, input.tick
        );
        return false;
    }
    let variant_word = (input.primary && matches!(target_category, 1 | 4))
        .then(|| combat.attack_variant_word());
    let selected = enemy_defense::successful_motion(input.primary, variant_word, target_category);
    // A same-slot request restarts ATTACK3: the PC callback still reports
    // slot 0xe8 at frame 5949, but its decoded frame returns from 17 to 1.
    contacts.clear();
    brain.motion = selected;
    brain.motion_frame = 0;
    brain.last_root.forward = match brain.motion {
        EnemyMotion::CounterAttack => motion.suit_counter_attack_entry.forward,
        EnemyMotion::CounterGrab => motion.suit_counter_grab_entry.forward,
        EnemyMotion::CounterKick => motion.suit_counter_kick_entry.forward,
        _ => motion.suit_block_in_entry.forward,
    };
    // The native callback tick is one ahead of the PC frame clock used by
    // 00435270 to set the temporary claim-budget expiry.
    combat.attack_started(input.tick.saturating_sub(1));
    info!(
        "enemy {:?} starts {} at tick {} rng={word} variant={variant_word:?} chance={}",
        entity,
        brain.motion.clip(),
        input.tick,
        brain.attack_chance
    );
    true
}

fn begin_enemy_weapon(
    tick: u64,
    facing_error: i16,
    combo: &mut ComboState,
    brain: &mut EnemyBrain,
    equipment: &mut EnemyEquipment,
    items: &mut WorldItems,
    motion: &MotionProfile,
    shooter: Entity,
    source_slot: u8,
    source_position: FixedPoint,
    rocket_target_position: Option<[i32;2]>,
    shot: &mut EnemyShotEffectInputs,
) -> bool {
    let held = |slot: Option<usize>| slot.and_then(|slot| items.slots.get(slot))
        .filter(|item| item.location == ItemLocation::Held)
        .map(|item| HandWeapon { model: item.model_id, uses: item.use_count });
    let decision = pc_enemy_weapon::choose(
        tick as i32, combo.ready_at as i32, facing_error,
        held(equipment.right), held(equipment.left),
    );
    if !matches!(decision.action,WeaponAction::RocketLaunch|WeaponAction::LeftHandLaunch) {
        combo.ready_at = decision.cooldown_until as u64;
    }
    match decision.action {
        WeaponAction::LeftHandLaunch=> {
            let clip=motion.enemy_weapon_shot(0xc1);
            let Some(&hand)=shot.origins.0.get(&shooter) else {
                error!("enemy slot {source_slot} heavy gun has no cached hand pose");return false;
            };
            //0040e1c0 prefers any occupied right hand for the ray model,
            //although00434040 consumes ammunition from the left BIGGUN.
            let Some(model)=equipment.right.or(equipment.left).and_then(|slot|items.slots.get(slot)).map(|i|i.model_id) else {return false;};
            let Some(item)=equipment.left.and_then(|slot|items.slots.get_mut(slot)) else {return false;};
            item.use_count=decision.left.expect("selected left heavy gun").uses;
            combo.ready_at=decision.cooldown_until as u64;
            brain.weapon_phase=Some(enemy_fire::WeaponPhase::Immediate{slot:0xc1,frame:0});
            if let Some(clip)=clip {brain.last_root=clip.entry;}
            shot.shots.0.push(enemy_fire::ShotRequest{shooter,slot:source_slot,model,
                delivery:enemy_fire::ShotDelivery::Heavy{origin:[source_position.x,hand[1],source_position.z],heading:brain.heading_index<<5}});
            true
        }
        WeaponAction::RocketLaunch => {
            let clip=motion.enemy_weapon_shot(0xc3);
            let Some(&hand)=shot.origins.0.get(&shooter) else {
                error!("enemy slot {source_slot} launcher has no cached pre-update hand pose");
                return false;
            };
            let Some(item)=equipment.right.and_then(|slot|items.slots.get_mut(slot)) else {return false;};
            let weapon=decision.right.expect("selected right launcher");
            combo.ready_at=decision.cooldown_until as u64;
            item.use_count=weapon.uses;
            brain.weapon_phase=Some(enemy_fire::WeaponPhase::Immediate{slot:0xc3,frame:0});
            if let Some(clip)=clip {brain.last_root=clip.entry;}
            let target=shot.aim.target_actor();
            let missile=fighting_force_pc_core::pc_missile_spawn::launch(
                weapon.model,hand,brain.heading_index as i16,i16::from(source_slot),
                target.is_some(),target.map_or(-1,i16::from));
            let allocated=match items.spawn_missile_targeted(missile,rocket_target_position){
                Ok(slot)=>slot,Err(error)=>{error!("enemy rocket launch: {error}");return false}
            };
            if allocated.is_some(){shot.sounds.push(0x15,0xff,0x1800);}
            info!("enemy slot {source_slot} rocket tick={tick} item={allocated:?} muzzle={hand:?} target={} uses={} cooldown={}",missile.target_actor,weapon.uses,decision.cooldown_until);
            true
        }
        WeaponAction::PistolWindup
            if motion.suit_gun_in.is_some() && motion.suit_shoot.is_some() => {
            let Some(item) = equipment.right.and_then(|slot| items.slots.get_mut(slot)) else { return false; };
            item.use_count = decision.right.expect("selected right-hand pistol").uses;
            brain.weapon_phase = Some(enemy_fire::WeaponPhase::GunIn { frame: 0 });
            brain.last_root = motion.suit_gun_in_entry.unwrap_or(RootStep::ZERO);
            true
        }
        WeaponAction::Exhausted if motion.suit_throw_empty.is_some() && motion.suit_throw_followup.is_some() => {
            brain.weapon_phase = Some(enemy_fire::WeaponPhase::ThrowWindup { style:enemy_fire::ItemThrowStyle::Light, frame: 0 });
            brain.last_root = motion.suit_throw_empty_entry.unwrap_or(RootStep::ZERO);
            true
        }
        _ => false,
    }
}

#[derive(SystemParam)]
struct EnemyShotEffectInputs<'w, 's> {
    assets: Res<'w, CharacterAssets>,
    camera: Res<'w, CameraHeading>,
    effects: ResMut<'w, WorldEffects>,
    shots: ResMut<'w, enemy_fire::PendingShots>,
    target_catalog: Res<'w, EnemyTargetCatalog>,
    enemy_grab: ResMut<'w, enemy_grab::EnemyGrab>,
    sounds: ResMut<'w, SoundCueQueue>,
    startup_actions: Query<'w, 's, &'static mut EnemyStartupAction>,
    contact_poses:Query<'w,'s,&'static SimulationPose>,
    stage: Res<'w, StageBlueprint>,
    origins: Res<'w,enemy_fire::FiringOrigins>,
    aim: Res<'w,crate::player_aim::PlayerAim>,
    other_target_bodies:missile_target_lifetime::OtherActorBodies<'w,'s>,
}

/// PC 0042aa50 reads the right held item first, then the left, and uses its
/// executable class word to filter the stage's MVS choices.
fn enemy_melee_item_mask(
    equipment: &EnemyEquipment,
    items: &WorldItems,
    executable: &[u8],
) -> Result<Option<u32>, String> {
    let Some(slot) = equipment.right.or(equipment.left) else {
        return Ok(None);
    };
    let item = items.slots.get(slot).ok_or("enemy held item outside world pool")?;
    let model = u16::try_from(item.model_id)
        .map_err(|_| "enemy held model outside PC permission table")?;
    pc_spawn_item::item_permission_mask(executable, model).map(Some)
}

fn direct_enemies(
    mut commands: Commands,
    collision: Res<WorldCollision>,
    run: Res<StageRun>,
    mut grapple: ResMut<PlayerGrapple>,
    motion: Res<MotionProfile>,
    motion_math: Res<MotionMath>,
    damage: Res<DamageRules>,
    mut combat: ResMut<CombatDirector>,
    mut items: ResMut<WorldItems>,
    mut shot_effects: EnemyShotEffectInputs,
    time: Res<Time<Fixed>>,
    player: Query<
        (Entity, &ActorSlot, &Body, &Fighter, &PlayerHeading, &PlayerStride, &PlayerEquipment, &CharacterId),
        (With<Player>, Without<Enemy>),
    >,
    props: Query<&Prop>,
    deaths: Query<&EnemyDeath, With<Enemy>>,
    characters: Query<&CharacterId, With<Enemy>>,
    mut enemies: ParamSet<(
        Query<
            (Entity, &ActorSlot, &Fighter, &Body, &EnemyBrain, &EnemyEquipment),
            (With<Enemy>, Without<Player>),
        >,
        Query<
            (
                Entity,
                &mut Fighter,
                &mut Body,
                &mut EnemyBrain,
                &mut ComboState,
                &mut EnemyEquipment,
                Option<&mut EnemyReaction>,
                Option<&GuardHit>,
                Option<&mut Stage13Drop>,
                &mut ActorContactHistory,
            ),
            (With<Enemy>, Without<Player>, Without<VehicleBrain>, Without<MountedRider>, Without<crate::source_action_playback::SourceActionPlayback>,Without<ScriptedActorPlayback>),
        >,
        Query<(&ActorSlot,&mut EnemyBrain),(With<Enemy>,Without<Player>)>,
    )>,
) {
    let Ok((player_entity, player_slot, player, player_fighter, player_heading, player_stride, player_equipment, player_character)) =
        player.single()
    else {
        return;
    };
    let player_action = shot_effects.enemy_grab.pair_for_victim(crate::game::PlayerSlot::FIRST).copied().and_then(|pair| pair.victim_action)
        .map(|action| Ok(i32::from(action.slot)))
        .unwrap_or_else(|| player_held_victim_action_for(*player_character,player_fighter, player_stride,
            player_equipment, &grapple, &shot_effects.assets, &items));
    let melee_target_action=shot_effects.enemy_grab.pair_for_victim(crate::game::PlayerSlot::FIRST).copied().and_then(|pair|pair.victim_action)
        .map(|action|Ok(i32::from(action.slot)))
        .unwrap_or_else(||player_action_slot(player_fighter,player_stride,player_equipment,&grapple,
            |name|shot_effects.assets.melee_target_action_slot(name),&items,&shot_effects.assets.player_idle_bindings(*player_character)));
    let target_allows_melee=match melee_target_action {
        Ok(slot)=>fighting_force_pc_core::pc_melee_sequence::target_action_allows_melee(slot),
        Err(error)=>{warn!("enemy melee target action at tick {}: {error}",run.ticks);false},
    };
    let active = match collision.active_shapes(
        run.exit_barrier_open(),
        run.section == StageSection::GateOpened,
        props
            .iter()
            .map(|prop| (prop.collision_order, prop.collision_code)),
    ) {
        Ok(active) => active,
        Err(error) => {
            error!("enemy collision state failed: {error}");
            return;
        }
    };
    struct RegisteredEnemy {
        slot: u8,
        entity: Entity,
        health: i32,
        position: Vec2,
        kind: EnemyKind,
        target: Option<EnemyTarget>,
    }
    let mut actors: Vec<_> = enemies
        .p0()
        .iter()
        .filter(|(_,slot,_,_,_,_)|(2..8).contains(&slot.0))
        .map(|(entity, slot, fighter, body, brain, _)| RegisteredEnemy {
            slot: slot.0,
            entity,
            health: fighter.health,
            position: body.position,
            kind: brain.kind,
            target: brain.target,
        })
        .collect();
    actors.sort_by_key(|actor| actor.slot);
    // PC 0042c560 expires a temporary quota before its claim rebalance and
    // actor callbacks. A prior attack or hit callback keeps its claim until
    // that suit's target planner actually runs again.
    // PC 0042c560 compares the expiry against its already advanced frame
    // clock. StageRun is still at the preceding tick in this fixed system.
    combat.finish_enemy_tick(run.ticks + 1);
    let mut claimants: Vec<_> = enemies
        .p0()
        .iter()
        .filter(|(_,slot,_,_,_,_)|(2..8).contains(&slot.0))
        .map(|(_, slot, fighter, body, brain, _)| Claimant {
            slot: slot.0,
            target: match brain.target { Some(EnemyTarget::Player(index)) => Some(index), _ => None },
            combat_eligible: fighter.health > 0,
            x_source: body.source_position.x >> 16,
            mode: brain.claim,
        })
        .collect();
    claimants.sort_by_key(|claimant| claimant.slot);
    enemy_claims::rebalance(&mut claimants, player.source_position.x >> 16);
    //42C420 writes every allocated claimant BEFORE any typed controller;
    //membership in the generic AI update query does not own claim visibility.
    for(slot,mut brain)in &mut enemies.p2(){
        if let Some(claim)=claimants.iter().find(|c|c.slot==slot.0){brain.claim=claim.mode;}
    }
    let mut source_claims = [ActorClaim {
        character_type: -1, health: 0, target_mode: 0, target_index: -1, held_item: -1,
    }; 6];
    for (_, slot, fighter, _, brain, equipment) in enemies.p0().iter() {
        if let Some(claim) = slot.0.checked_sub(2).and_then(|slot| source_claims.get_mut(slot as usize)) {
            let mode = claimants.iter().find(|candidate| candidate.slot == slot.0)
                .map_or(brain.claim, |candidate| candidate.mode);
            *claim = ActorClaim {
                character_type: brain.source_type,
                health: fighter.health as i16,
                target_mode: if matches!(brain.target, Some(EnemyTarget::Item(_))) { 4 } else { match mode {
                    ClaimMode::Unassigned => 0,
                    ClaimMode::Primary => 1,
                    ClaimMode::Secondary => 2,
                } },
                target_index: match brain.target {
                    Some(EnemyTarget::Player(index)) => i32::from(index),
                    Some(EnemyTarget::Item(index)) => index as i32,
                    None => -1,
                },
                held_item: equipment.right.map_or(-1, |slot| slot as i8),
            };
        }
    }
    let recovering_actors = actors
        .iter()
        // 0042c560 adds one for each registered actor whose +0x77 death
        // counter is active. Zero HP alone is not the predicate: a contact
        // can take an actor to zero before 00438ef0 enters death.
        .filter(|actor| deaths.get(actor.entity).is_ok())
        .count();
    let profile_pulse = combat.begin_enemy_tick(run.ticks, recovering_actors);
    for RegisteredEnemy { slot, entity, .. } in actors {
        let rocket_target_position=shot_effects.aim.target_actor().and_then(|target|{
            if target==0{Some([player.source_position.x,player.source_position.z])}
            else{enemies.p0().iter().find(|(_,slot,..)|slot.0==target)
                .map(|(_,_,_,body,..)|[body.source_position.x,body.source_position.z])
                .or_else(||shot_effects.other_target_bodies.iter().find(|(slot,_)|slot.0==target)
                    .map(|(_,body)|[body.source_position.x,body.source_position.z]))}
        });
        //42A320 reads live slots at this actor's turn. Earlier callbacks may
        //clear a target, change health, or move a dedicated/scripted neighbor.
        let positions:Vec<_>=enemies.p0().iter()
            .filter(|(_,slot,fighter,_,brain,_)|(2..8).contains(&slot.0)&&fighter.health>0&&matches!(brain.target,Some(EnemyTarget::Player(_))))
            .map(|(entity,_,_,body,_,_)|(entity,body.position)).collect();
        let mut ordered_enemies=enemies.p1();
        let Ok((_, mut fighter, mut body, mut brain, mut combo, mut equipment, reaction, guard_hit, drop,mut contacts)) =
            ordered_enemies.get_mut(entity)
        else {
            continue;
        };
        let Ok(character) = characters.get(entity) else {
            error!("enemy {:?} has no character animation binding", entity);
            continue;
        };
        // PC 00418f00 installs 00418d80, not 00433780, for Stage 15 Zeng.
        // The dedicated callback owns navigation until his timed departure.
        if ((*character == CharacterId::Zeng && shot_effects.stage.stage_id.campaign_index()
                .is_some_and(zeng_controller::owns_departure))
            || (*character == CharacterId::Vamp && run.ticks + 1 < 0x294))
            && fighter.health > 0 && reaction.is_none()
        {
            continue;
        }
        let motion = motion.for_enemy(*character);
        //433780 consumes the source event snapshot BEFORE its controller
        //branches. Later controller-local decode/projection is not a rearm.
        if let Ok(pose)=shot_effects.contact_poses.get(entity) {
            if motion.suit_event(&pose.clip,pose.frame)&0x800!=0 {contacts.clear();}
        }
        let selected_idle = EnemyIdleClip::from_equipment(&equipment, &items, motion);
        if brain.motion == EnemyMotion::Stand && brain.idle_clip != selected_idle {
            contacts.clear();
            brain.motion_frame = 0;
            brain.last_root = RootStep::ZERO;
        }
        brain.idle_clip = selected_idle;
        // 0042c420 writes claim modes on registered actor records before
        // callbacks, including a defeated suit awaiting retirement.
        if let Some(claimant) = claimants.iter().find(|claimant| claimant.slot == slot) {
            brain.claim = claimant.mode;
        }
        match enemy_grab::advance_holder_for_player(&mut shot_effects.enemy_grab, ActorSlot(slot),
            run.ticks + 1, &shot_effects.assets, &motion_math, time.delta_secs(),
            &mut combat, &mut body, &mut fighter, &mut brain,
            &mut shot_effects.sounds, reaction.is_some() || guard_hit.is_some(), player_fighter.health > 0,
        &mut contacts,*player_character) {
            Ok(true) => continue,
            Ok(false) => {},
            Err(error) => { error!("enemy grab holder callback: {error}"); continue; }
        }
        if let Some(recovery_at) = grapple.take_neutral_release(ActorSlot(slot)) {
            // 00433e50: unlinked GRAB-1 selects configured idle now.
            // +0xb0 remains an independent combat/recovery deadline.
            combo.ready_at = recovery_at;
            fighter.attack = None;
            body.velocity = Vec2::ZERO;
            brain.motion = EnemyMotion::Stand;
            contacts.clear();
            brain.motion_frame = 0;
            brain.last_root = brain.idle_clip.steps(motion)[0];
            info!("enemy slot {slot} returns to idle after neutral release at tick {}; recovery_at={recovery_at}", run.ticks + 1);
            continue;
        }
        if grapple.controls_enemy(ActorSlot(slot)) {
            if !grapple.releases_to_world_motion(ActorSlot(slot)) {
                body.velocity = Vec2::ZERO;
            } else if fighter.health > 0 {
                combat.strong_fall_callback();
            }
            let mut escaping = false;
            if let Some(pair) = grapple.active_for_mut(crate::game::PlayerSlot::FIRST).filter(|pair|pair.slot.0==slot&&pair.attachment.victim_is_held()) {
                let step = held_victim::advance(held_victim::Input {
                    linked: true,
                    before_recovery_deadline: run.ticks + 1 < combo.ready_at,
                    remaining: pair.escape_remaining,
                    action: if pair.escaping { held_victim::VictimAction::Other } else { held_victim::VictimAction::Held },
                    exhausted: pair.escaping && fighter.attack.is_none(),
                });
                pair.escape_remaining = step.remaining;
                match step.select {
                    Some(held_victim::Selection::Escape) => {
                        let action = held_victim::escape_slot(brain.source_type);
                        let Some(strike) = motion.suit_strikes.get(&action) else {
                            error!("held victim escape {action:#x} has no loaded source action");
                            continue;
                        };
                        contacts.clear();
                        pair.escaping = true;
                        pair.skip_follow_tick = Some(run.ticks + 1);
                        fighter.attack = Some(Attack { event_count: 0, kind: AttackKind::Punch,
                            clip: AttackClip::SourceSlot(action), suit_strike: Some(action),
                            duration: strike.steps.len() as u16, frame: 0, });
                        brain.last_root = strike.entry;
                        info!("held enemy slot {slot} selects FREE1 action={action:#x} at tick {}", run.ticks + 1);
                    }
                    Some(held_victim::Selection::Held) => {
                        contacts.clear();
                        pair.escaping = false;
                        pair.selected_tick = run.ticks + 1;
                    }
                    _ => {}
                }
                escaping = pair.escaping;
                if escaping && let Some(attack) = fighter.attack
                    && let Some(strike) = attack.suit_strike.and_then(|slot| motion.suit_strikes.get(&slot)) {
                    brain.last_root = strike.steps[usize::from(attack.frame)];
                }
            }
            if !escaping { fighter.attack = None; }
            if grapple.active_for(crate::game::PlayerSlot::FIRST).is_some_and(|pair| pair.slot.0 == slot
                && matches!(pair.phase, GrapplePhase::RearRelease { .. })) {
                brain.motion = EnemyMotion::Stand;
                brain.motion_frame = 0;
                brain.last_root = brain.idle_clip.steps(motion)[0];
            }
            continue;
        }
        if let Some(mut drop) = drop {
            if reaction.is_some() || guard_hit.is_some() || fighter.health <= 0 {
                // PC contacts can interrupt SMLLAND after the actor reaches Y=0.
                commands.entity(entity).remove::<Stage13Drop>();
            } else {
                body.velocity = Vec2::ZERO;
                if drop.advance() {
                    info!("Stage 13 SMLLAND completed for actor slot {slot} at tick {}", run.ticks);
                    commands.entity(entity).remove::<Stage13Drop>();
                    brain.motion = EnemyMotion::Stand;
                    contacts.clear();
            brain.motion_frame = 1;
                    brain.last_root = brain.idle_clip.steps(motion)[0];
                } else if matches!(drop.phase, DropPhase::Landing { frame: 0 }) {
                    if let Some(sound) = fighting_force_pc_core::pc_actor_arrival_audio::landing(
                        shot_effects.stage.stage_id.campaign_index().expect("campaign stage")) {
                        shot_effects.sounds.push_request(sound);
                    }
                    info!("source SMLDROP landed for actor slot {slot} at tick {}", run.ticks);
                }
                continue;
            }
        }
        if profile_pulse && brain.melee_selector < 4 {
            brain.melee_selector += 1;
            combo.cursor = 0;
            info!(
                "enemy {:?} melee profile selector={} at tick {}",
                entity, brain.melee_selector, run.ticks
            );
        }
        if reaction.is_some() || guard_hit.is_some() || fighter.health <= 0 {
            brain.weapon_phase = None;
            brain.pickup = None;
            commands.entity(entity).remove::<EnemyStartupAction>();
        }
        if fighter.health <= 0 {
            // 00439a60 can select FALL1 during this actor's contact callback,
            // after its movement pass. The first fall root is consumed by
            // 00438670 on the following tick, not the selection tick.
            body.velocity = Vec2::ZERO;
            let mut corpse_event = false;
            if let Some(mut reaction) = reaction {
                if reaction.entered_tick == run.ticks {
                    let entry = motion.enemy_reaction_entry(reaction.clip).unwrap_or(RootStep::ZERO);
                    let root = RootStep {
                        lateral: brain.last_root.lateral,
                        forward: entry.forward,
                    };
                    body.velocity =
                        motion_math.displacement(root, brain.heading_index) / time.delta_secs();
                    brain.last_root = motion.enemy_reaction_steps(reaction.clip)
                        .and_then(|steps| steps.first()).copied().unwrap_or(RootStep::ZERO);
                    continue;
                }
                let steps = motion.enemy_reaction_steps(reaction.clip).unwrap_or(&[]);
                // 00433780 dispatches the current ADT frame's event before
                // 00438670 advances the pose. Advancing first moves FALL1's
                // frame-12 sound one world pass early and changes traffic RNG.
                if let Some(frame)=reaction.progress.animated_frame(){
                    corpse_event = motion.enemy_reaction_event_once(reaction.clip,frame.saturating_sub(1)) & 0x1000 != 0;
                    if frame < steps.len(){let step=steps[frame-1];body.velocity=motion_math.displacement(step,brain.heading_index)/time.delta_secs();
                        brain.last_root=steps[frame];reaction.progress.advance_animated().expect("bound corpse reaction clock");}
                }
            }
            if deaths.get(entity).is_ok() {
                // PC 00433780 dispatches FALL1's 0x1000 event before its
                // ordinary actor callback. 00410510 then calls 00408e30,
                // even when the corpse has no attack owner. The ADT pose
                // keeps advancing after death; the corpse lifetime counter
                // must not restart its event sequence.
                if corpse_event {
                    let word = combat.shared_random_word();
                    let kind = brain.source_type;
                    if let Some(sound) = pc_combat_audio::actor_reaction_sound(kind, word) {
                        shot_effects.sounds.push(sound.id as i32, sound.volume as i32, sound.pitch as i32);
                        info!(
                            "enemy {:?} FALL1 reaction at tick {}: rng={word} {sound:?}",
                            entity, run.ticks
                        );
                    }
                }
            }
            continue;
        }
        //00437a60 can select a null ADT pointer. 0043b000 marks it
        //completed, while004488f0 retains the last pose/root. The next
        //00434d50 callback still turns and re-enters the ordinary planner.
        if let Some(enemy_fire::WeaponPhase::Immediate{slot:action,..})=brain.weapon_phase
            && motion.enemy_weapon_shot(action).is_none() {
            if brain.claim==ClaimMode::Primary && brain.target==Some(EnemyTarget::Player(0)) {
                brain.heading_index=enemy_steering::turn_toward(brain.heading_index,body.position,player.position);
                fighter.facing=enemy_steering::facing(brain.heading_index);
            }
            brain.weapon_phase=None;brain.motion=EnemyMotion::Stand;
            brain.motion_frame=brain.idle_clip.steps(motion).len();
        }
        if let Some(phase) = brain.weapon_phase {
            if matches!(phase, enemy_fire::WeaponPhase::Shoot { .. } | enemy_fire::WeaponPhase::Immediate { .. })
                && brain.claim == ClaimMode::Primary
                && brain.target == Some(EnemyTarget::Player(0))
            {
                // PC 00434d50 keeps a mode-one gunner aimed at its target
                // throughout SHOOT1/SHOOT2/SHOOT3, including clip-end callbacks.
                brain.heading_index = enemy_steering::turn_toward(
                    brain.heading_index, body.position, player.position,
                );
                fighter.facing = enemy_steering::facing(brain.heading_index);
            }
            let (steps, frame) = match phase {
                enemy_fire::WeaponPhase::GunIn { frame } =>
                    (motion.suit_gun_in.as_deref(), frame),
                enemy_fire::WeaponPhase::Shoot { frame } =>
                    (motion.suit_shoot.as_deref(), frame),
                enemy_fire::WeaponPhase::ThrowWindup { style, frame } =>
                    (motion.suit_strikes.get(&style.windup_slot()).map(|clip|clip.steps.as_slice()), frame),
                enemy_fire::WeaponPhase::ThrowFollowup { style, frame } =>
                    (motion.suit_strikes.get(&style.followup_slot()).map(|clip|clip.steps.as_slice()), frame),
                enemy_fire::WeaponPhase::Immediate { slot, frame } =>
                    (motion.enemy_weapon_shot(slot).map(|clip|clip.steps.as_slice()),frame),
            };
            let Some(steps) = steps else {
                error!("enemy slot {slot} weapon clip missing");
                brain.weapon_phase = None;
                continue;
            };
            if let enemy_fire::WeaponPhase::Shoot { frame } = phase {
                // 00433780 dispatches 00411750 on SHOOT1's 0x1000 ADT
                // event, before advancing the suit pose or planner. This
                // writes the shared action-effect ring and consumes three
                // words from the stage RNG stream.
                if motion.suit_event_once("SHOOT1", frame) & 0x1000 != 0 {
                    let kind = i32::from(brain.source_type);
                    match shot_effects.assets.enemy_attack_point_fixed(
                        *character, "SHOOT1", frame, 2, body.position,
                        brain.heading_index, shot_effects.camera.pose(),
                    ) {
                        Ok(point) => {
                            if let Err(error) = shot_effects.effects.shot_action_effect(
                                kind, brain.heading_index, point, &mut combat,
                            ) {
                                error!("enemy slot {slot} SHOOT1 effect: {error}");
                            }
                        }
                        Err(error) => error!("enemy slot {slot} SHOOT1 joint: {error}"),
                    }
                }
            }
            if frame + 1 < steps.len() {
                body.velocity = motion_math.displacement(brain.last_root, brain.heading_index)
                    / time.delta_secs();
                brain.last_root = steps[frame + 1];
                brain.weapon_phase = Some(match phase {
                    enemy_fire::WeaponPhase::Immediate {slot,..}=>enemy_fire::WeaponPhase::Immediate{slot,frame:frame+1},
                    enemy_fire::WeaponPhase::GunIn { .. } =>
                        enemy_fire::WeaponPhase::GunIn { frame: frame + 1 },
                    enemy_fire::WeaponPhase::Shoot { .. } =>
                        enemy_fire::WeaponPhase::Shoot { frame: frame + 1 },
                    enemy_fire::WeaponPhase::ThrowWindup { style, .. } =>
                        enemy_fire::WeaponPhase::ThrowWindup { style, frame: frame + 1 },
                    enemy_fire::WeaponPhase::ThrowFollowup { style, .. } =>
                        enemy_fire::WeaponPhase::ThrowFollowup { style, frame: frame + 1 },
                });
                continue;
            }
            if matches!(phase, enemy_fire::WeaponPhase::GunIn { .. }) {
                let Some(model) = equipment.right.and_then(|index| items.slots.get(index))
                    .map(|item| item.model_id) else {
                    error!("enemy slot {slot} GUNIN ended without right-hand item");
                    brain.weapon_phase = None;
                    continue;
                };
                brain.weapon_phase = Some(enemy_fire::WeaponPhase::Shoot { frame: 0 });
                // 00434580 selects SHOOT1 before the current 00438670 pose
                // pass. That pass consumes the selection root immediately;
                // the decoded frame-zero root belongs to the next callback.
                let entry = motion.suit_shoot_entry.unwrap_or(RootStep::ZERO);
                body.velocity = motion_math.displacement(entry, brain.heading_index)
                    / time.delta_secs();
                brain.last_root = motion.suit_shoot.as_ref().expect("SHOOT1 clip loaded")[0];
                combo.ready_at = pc_enemy_weapon::complete_pistol_windup(run.ticks as i32, true)
                    .expect("completed GUNIN") as u64;
                shot_effects.shots.0.push(enemy_fire::ShotRequest { shooter: entity, slot, model, delivery:enemy_fire::ShotDelivery::Pistol });
                info!("enemy slot {slot} fires model {model} at tick {}", run.ticks + 1);
                continue;
            }
            if matches!(phase, enemy_fire::WeaponPhase::ThrowWindup { .. }) {
                //004358b0 selects the follow-up while the old right link
                //still exists, then releases from the cached windup pose.
                let followup_style=enemy_fire::ItemThrowStyle::for_right_item(
                    equipment.right.and_then(|index|items.slots.get(index)).map(|item|item.model_id),
                    motion.has_enemy_slot(0xa2));
                match shot_effects.assets.enemy_held_release_points(
                    *character, phase.clip_and_frame().0, steps.len().saturating_sub(1),
                    body.position, brain.heading_index, shot_effects.camera.pose(),
                ) {
                    Ok([right, left]) => {
                        if equipment.right.is_some() {
                            match equipment.throw_right_hand(&mut items, right, brain.heading_index as i16, slot) {
                                Ok(item) => info!("enemy slot {slot} threw spent right item slot {item} at tick {}", run.ticks + 1),
                                Err(error) => error!("enemy slot {slot} right throw: {error}"),
                            }
                        }
                        if equipment.left.is_some() {
                            match equipment.throw_left_hand(&mut items, left, brain.heading_index as i16, slot) {
                                Ok(item) => info!("enemy slot {slot} threw spent left item slot {item} at tick {}", run.ticks + 1),
                                Err(error) => error!("enemy slot {slot} left throw: {error}"),
                            }
                        }
                    }
                    Err(error) => error!("enemy slot {slot} spent weapon pose: {error}"),
                }
                let Some(followup)=motion.suit_strikes.get(&followup_style.followup_slot()) else {
                    error!("enemy slot {slot} throw follow-up missing");brain.weapon_phase=None;continue;
                };
                brain.weapon_phase = Some(enemy_fire::WeaponPhase::ThrowFollowup { style:followup_style, frame: 0 });
                let entry=RootStep {lateral:brain.last_root.lateral,forward:followup.entry.forward};
                body.velocity = motion_math.displacement(entry, brain.heading_index) / time.delta_secs();
                brain.last_root = followup.steps[0];
                continue;
            }
            if matches!(phase,enemy_fire::WeaponPhase::ThrowFollowup{..}) {
                brain.attack_completion=Some(EnemyAttackCompletion::CloseCombat);
            }
            brain.weapon_phase = None;
            brain.motion = EnemyMotion::Stand;
            brain.motion_frame = brain.idle_clip.steps(motion).len();
        }
        let mut resumed_from_pickup = false;
        if let Some(mut action) = brain.pickup {
            if action.event(motion)&0x4000!=0 {
                let word=combat.step_sound_word();let sound=pc_combat_audio::enemy_step_sound(brain.source_type,word);
                shot_effects.sounds.push(sound.id as i32,sound.volume as i32,sound.pitch as i32);
                info!("enemy slot {slot} pickup footstep tick={} rng={word}",run.ticks+1);
            }
            let target_item=(brain.target==Some(EnemyTarget::Item(action.item_slot))).then_some(action.item_slot);
            match action.advance(motion,brain.last_root,target_item,&mut equipment,&mut items,||combat.shared_random_word()) {
                Ok(crate::enemy_pickup::PickupStep::Continue{applied_root,next_root,phase_changed})=>{
                    body.velocity=applied_root.map_or(Vec2::ZERO,|root|motion_math.displacement(root,brain.heading_index)/time.delta_secs());
                    if let Some(root)=next_root {brain.last_root=root;}
                    if phase_changed {
                        info!("enemy slot {slot} pickup phase={:?} source={:#x} item={} right={:?} left={:?} tick={} null_clip={}",
                            action.phase,action.source_slot(),action.item_slot,equipment.right,equipment.left,run.ticks+1,!action.has_pose(motion));
                    }
                    brain.pickup=Some(action);
                    if let Some(claim)=slot.checked_sub(2).and_then(|s|source_claims.get_mut(s as usize)) {
                        claim.held_item=equipment.right.map_or(-1,|index|index as i8);
                    }
                    continue;
                }
                Ok(crate::enemy_pickup::PickupStep::ResumePlanning)=>{},
                Err(error)=>error!("enemy slot {slot} pickup callback: {error}"),
            }
            brain.pickup=None;brain.motion=EnemyMotion::Stand;
            brain.motion_frame=brain.idle_clip.steps(motion).len();body.velocity=Vec2::ZERO;
            resumed_from_pickup=true;
        }
        if guard_hit.is_some() {
            commands.entity(entity).remove::<GuardHit>();
            brain.motion = EnemyMotion::BlockHit;
            contacts.clear();
            brain.motion_frame = 1;
            brain.last_root = RootStep {
                lateral: brain.last_root.lateral,
                forward: motion.suit_block_hit_entry.forward,
            };
            body.velocity =
                motion_math.displacement(brain.last_root, brain.heading_index) / time.delta_secs();
            brain.last_root = motion.suit_block_hit[0];
            continue;
        }
        if brain.attack_completion == Some(EnemyAttackCompletion::GetUpRear)
            && reaction.is_none()
        {
            // 00435060 selects 0x95 through 0042d970; decode its entry
            // while retaining the previous pose's lateral root.
            let clip = EnemyReactionClip::GetUpRear;
            let steps = motion.enemy_reaction_steps(clip)
                .expect("source low-kick bank must bind get-up action 0x95");
            let entry = motion.enemy_reaction_entry(clip).unwrap_or(RootStep::ZERO);
            body.velocity = motion_math.displacement(RootStep {
                lateral: brain.last_root.lateral,
                forward: entry.forward,
            }, brain.heading_index) / time.delta_secs();
            brain.last_root = steps[0];
            contacts.clear();
            commands.entity(entity).insert(EnemyReaction::new(clip, entity, run.ticks,motion.enemy_reaction_steps(clip).is_some()));
            continue;
        }
        let primary = brain.claim == ClaimMode::Primary && brain.target == Some(EnemyTarget::Player(0));
        // GENMALE slots 0x86..0x88 have no bound ADT clip. The PC holds
        // the selected null action through its exhausted frame, then
        // 00433780 dispatches 00434870 -> 00434220 on the next callback.
        // A permanent hold strands the suit outside gameplay.
        let reaction = match reaction {
            Some(reaction) if reaction.progress==crate::reaction_progress::ReactionProgress::NullSelected => {
                body.velocity = Vec2::ZERO;
                continue;
            }
            Some(reaction) if reaction.progress==crate::reaction_progress::ReactionProgress::NullExhausted => {
                commands.entity(entity).remove::<EnemyReaction>();
                brain.motion = EnemyMotion::Stand;
                brain.motion_frame = brain.idle_clip.steps(motion).len();
                None
            }
            other => other,
        };
        if let Some(mut reaction) = reaction {
            let reaction_frame=reaction.progress.animated_frame().expect("null reaction handled before animated controller");
            if matches!(reaction.clip, EnemyReactionClip::GroundRear | EnemyReactionClip::GroundFront) {
                body.velocity = Vec2::ZERO;
                if enemy_reaction::recovery_due(run.ticks,combo.ready_at) {
                    // 00434c80 selects 0x95 or 0x97 by RNG for a rear fall;
                    // a front fall selects 0x96 without a draw.
                    let next = if reaction.clip == EnemyReactionClip::GroundFront {
                        EnemyReactionClip::GetUpFront
                    } else {
                        let word = combat.shared_random_word();
                        info!("enemy slot {slot} rear get-up choice at tick {}: rng={word}", run.ticks);
                        if word & 2 == 0 {
                            EnemyReactionClip::GetUpRear
                        } else {
                            EnemyReactionClip::GetUpRearAlternate
                        }
                    };
                    brain.last_root = motion.enemy_reaction_steps(next)
                        .and_then(|steps| steps.first()).copied().unwrap_or(RootStep::ZERO);
                    reaction.select(next, run.ticks,motion.enemy_reaction_steps(next).is_some());
                    contacts.clear();
                }
                continue;
            }
            let had_target = brain.target.is_some();
            if matches!(
                reaction.clip,
                EnemyReactionClip::FallRear | EnemyReactionClip::FallFront | EnemyReactionClip::MountedHit
            ) {
                combat.strong_fall_callback();
                // PC 00434990 clears actor +0xa8 while a strong fall is
                // active. This frees its primary target claim before the
                // next suit in slot order runs its planner.
                brain.claim = ClaimMode::Unassigned;
                brain.target = None;
                if let Some(claimant) = claimants.iter_mut().find(|claimant| claimant.slot == slot)
                {
                    claimant.mode = ClaimMode::Unassigned;
                    claimant.target = None;
                }
                if let Some(claim) = slot.checked_sub(2).and_then(|index| source_claims.get_mut(index as usize)) {
                    claim.target_mode = 0;
                    claim.target_index = -1;
                }
            }
            // FALL1 ADT frame 12 carries event 0x1800. PC 00433780 calls
            // 00410510 before 00438670 advances the pose. That callback
            // applies FALL1's strength twice, with one sound RNG draw
            // between the two 0043c380 damage calls.
            if reaction.clip == EnemyReactionClip::FallRear
                && motion.suit_event_once("FALL1", reaction_frame.saturating_sub(1)) & 0x1000 != 0
                && reaction.owner == Some(player_entity)
            {
                for hit in 0..2 {
                    match damage.fall_impact(
                        player_slot.0,
                        slot,
                        player_fighter.stats,
                        fighter.stats,
                        fighter.health,
                        fighter.hit_total,
                    ) {
                        Ok(outcome) => {
                            fighter.health = i32::from(outcome.health);
                            fighter.last_damage_from = Some(0);
                            fighter.hit_total = outcome.hit_total;
                            info!(
                                "enemy {:?} FALL1 event hit {} at tick {}: hp={} total={}",
                                entity,
                                hit + 1,
                                run.ticks,
                                fighter.health,
                                fighter.hit_total
                            );
                        }
                        Err(error) => error!("cannot apply PC FALL1 event: {error}"),
                    }
                    if hit == 0 {
                        let word = combat.shared_random_word();
                        let kind = brain.source_type;
                        if let Some(sound) = pc_combat_audio::actor_reaction_sound(kind, word) {
                        shot_effects.sounds.push(sound.id as i32, sound.volume as i32, sound.pitch as i32);
                            info!(
                                "enemy {:?} FALL1 event sound at tick {}: {sound:?}",
                                entity, run.ticks
                            );
                        }
                    }
                }
            }
            let guard_started = (reaction.clip.is_light_hit()
                || matches!(reaction.clip, EnemyReactionClip::FallRear | EnemyReactionClip::FallFront))
                && brain.kind.uses_suit_rules()
                && fighter.attack.is_none()
                && consider_guard(
                    entity,
                    &body,
                    &mut brain,
                    &motion,
                    &mut combat,
                    GuardInputs {
                        opponent: player,
                        opponent_fighter: player_fighter,
                        opponent_attack_enabled: player_stride.attack_history.enabled,
                        opponent_heading: player_heading,
                        primary,
                        // 00434990 clears +0xa8 after the entry callback.
                        // The selection frame can still test its old target.
                        has_target: had_target
                            && (!matches!(
                                reaction.clip,
                                EnemyReactionClip::FallRear | EnemyReactionClip::FallFront
                            ) || reaction.entered_tick == run.ticks),
                        event_flags: motion.enemy_reaction_event(
                            reaction.clip, reaction_frame.saturating_sub(1)),
                        // 00435270 reads the stage clock after the host
                        // advances it: source frame N has clock N + 1.
                        tick: run.ticks + 2,
                    },
                &mut contacts);
            if guard_started {
                commands.entity(entity).remove::<EnemyReaction>();
            } else {
                if reaction.entered_tick == run.ticks {
                    // PC 00435270 may draw for FALL1 on its selection frame
                    // before 00438670 applies the new clip's entry root.
                    let entry = motion.enemy_reaction_entry(reaction.clip).unwrap_or(RootStep::ZERO);
                    let root = RootStep {
                        lateral: brain.last_root.lateral,
                        forward: entry.forward,
                    };
                    body.velocity =
                        motion_math.displacement(root, brain.heading_index) / time.delta_secs();
                    brain.last_root = motion.enemy_reaction_steps(reaction.clip)
                        .and_then(|steps| steps.first()).copied().unwrap_or(RootStep::ZERO);
                    continue;
                }
                let steps = motion.enemy_reaction_steps(reaction.clip).unwrap_or(&[]);
                if reaction_frame < steps.len() {
                    let step = steps[reaction_frame - 1];
                    body.velocity =
                        motion_math.displacement(step, brain.heading_index) / time.delta_secs();
                    brain.last_root = steps[reaction_frame];
                    reaction.progress.advance_animated().expect("bound ordinary reaction clock");
                    continue;
                }
                if reaction.clip == EnemyReactionClip::MountedHit && fighter.health > 0 {
                    //00434990: an exhausted119 first writes the profile-byte2
                    //deadline; the next callback selectsFC and clears height.
                    if reaction.recovery_at.is_none() {
                        reaction.recovery_at = enemy_reaction::recovery_deadline(
                            enemy_reaction::callback_clock(run.ticks), fighter.health, fighter.maximum_health,
                            brain.dizzy_recovery[brain.melee_selector]);
                        body.velocity = Vec2::ZERO;
                        continue;
                    }
                }
                if matches!(reaction.clip,EnemyReactionClip::FallRear|EnemyReactionClip::FallFront)
                    && fighter.health>0 && combo.ready_at<enemy_reaction::callback_clock(run.ticks){
                    //434990 reads the SAME+B0 written by39DC0/other callers.
                    //An expired deadline at fall exhaustion is renewed from
                    //missing health; this callback retains the finished fall.
                    combo.ready_at=enemy_reaction::recovery_deadline(
                        enemy_reaction::callback_clock(run.ticks),fighter.health,
                        fighter.maximum_health,brain.dizzy_recovery[brain.melee_selector])
                        .expect("living generic fall requires positive source maximum health");
                    body.velocity=Vec2::ZERO;
                    continue;
                }
                let next = match reaction.clip {
                    EnemyReactionClip::FallRear | EnemyReactionClip::MountedHit
                        if fighter.health > 0 => Some(EnemyReactionClip::GroundRear),
                    EnemyReactionClip::FallFront if fighter.health > 0 => Some(EnemyReactionClip::GroundFront),
                    EnemyReactionClip::DizzyHitFront | EnemyReactionClip::DizzyHitBack => {
                        reaction.recovery_at = enemy_reaction::recovery_deadline(
                            enemy_reaction::callback_clock(run.ticks),
                            fighter.health,
                            fighter.maximum_health,
                            brain.dizzy_recovery[brain.melee_selector],
                        );
                        Some(EnemyReactionClip::Dizzy)
                    }
                    EnemyReactionClip::Dizzy => Some(EnemyReactionClip::DizzyFall),
                    EnemyReactionClip::DizzyFall => Some(EnemyReactionClip::DizzyStand),
                    EnemyReactionClip::DizzyStand => {
                        if !enemy_reaction::recovery_due(run.ticks,reaction.recovery_at.unwrap_or(0)) {
                            Some(EnemyReactionClip::DizzyStand)
                        } else {
                            fighter.health = (fighter.health + 0x20).min(fighter.maximum_health);
                            Some(EnemyReactionClip::DizzyGetUp)
                        }
                    }
                    _ => None,
                };
                if let Some(next) = next {
                    if matches!(reaction.clip, EnemyReactionClip::DizzyHitFront | EnemyReactionClip::DizzyHitBack)
                        && next == EnemyReactionClip::Dizzy
                    {
                        // 004359c0 clears +0xa8 on entry to DIZZY while
                        // preserving mode 1. Other suits may then claim Hawk.
                        brain.target = None;
                        if let Some(claimant) = claimants.iter_mut().find(|claimant| claimant.slot == slot) {
                            claimant.target = None;
                        }
                        if let Some(claim) = slot.checked_sub(2).and_then(|index| source_claims.get_mut(index as usize)) {
                            claim.target_index = -1;
                        }
                    }
                    if matches!(next, EnemyReactionClip::GroundRear | EnemyReactionClip::GroundFront) {
                        body.velocity = Vec2::ZERO;
                        brain.last_root = RootStep::ZERO;
                        reaction.select(next, run.ticks,motion.enemy_reaction_steps(next).is_some());
                    contacts.clear();
                        continue;
                    }
                    let entry = motion.enemy_reaction_entry(next).unwrap_or(RootStep::ZERO);
                    let root = RootStep {
                        lateral: brain.last_root.lateral,
                        forward: entry.forward,
                    };
                    body.velocity =
                        motion_math.displacement(root, brain.heading_index) / time.delta_secs();
                    brain.last_root = motion.enemy_reaction_steps(next)
                        .and_then(|steps| steps.first()).copied().unwrap_or(RootStep::ZERO);
                    reaction.select(next, run.ticks,motion.enemy_reaction_steps(next).is_some());
                    contacts.clear();
                    continue;
                }
                commands.entity(entity).remove::<EnemyReaction>();
                // 00434870 sends a living suit with more than 0x20
                // accumulated damage into STEPB when HIT1A/HIT2A ends.
                // Its selected first frame does not move the actor; the
                // decoded root drives the next fixed tick.
                if reaction.clip.is_light_hit()
                    && fighter.health > 0
                    && fighter.hit_total > 0x20
                {
                    // 00434870 also clears actor +0xa8. Release the player
                    // claim before the next dispatcher rebalance; otherwise
                    // a different suit cannot briefly take the open claim.
                    brain.claim = ClaimMode::Unassigned;
                    brain.target = None;
                    if let Some(claimant) = claimants.iter_mut().find(|claimant| claimant.slot == slot)
                    {
                        claimant.mode = ClaimMode::Unassigned;
                        claimant.target = None;
                    }
                    if let Some(claim) = slot.checked_sub(2).and_then(|index| source_claims.get_mut(index as usize)) {
                        claim.target_mode = 0;
                        claim.target_index = -1;
                    }
                    brain.motion = EnemyMotion::StepBack;
                    contacts.clear();
            brain.motion_frame = 1;
                    brain.last_root = motion.suit_step_back[0];
                    combo.ready_at = run.ticks + 30;
                    body.velocity = Vec2::ZERO;
                    continue;
                }
                brain.motion = EnemyMotion::Stand;
                brain.motion_frame = brain.idle_clip.steps(motion).len();
            }
        }
        if fighter.stagger > 0.0 {
            body.velocity = Vec2::ZERO;
            continue;
        }
        let startup = shot_effects.startup_actions.get(entity).ok().copied();
        let (active_clip, mut decoded_frame) = if let Some(action) = startup {
            let Some(clip) = motion.startup_action(action.slot) else {
                error!("enemy slot {slot} lost startup action {:#x}", action.slot);
                commands.entity(entity).remove::<EnemyStartupAction>();
                body.velocity = Vec2::ZERO;
                continue;
            };
            (clip.name.as_str(), action.frame)
        } else if let Some(frame) = brain.birth_frame {
            ("BSBRTH", frame as usize)
        } else if let Some(attack) = fighter.attack {
            (attack.clip.name(motion), attack.frame.saturating_sub(1) as usize)
        } else {
            (brain.motion_clip(), brain.motion_frame.saturating_sub(1))
        };
        if let Some(action) = startup {
            let clip = motion.startup_action(action.slot).expect("checked startup clip");
            let previous_root = brain.last_root;
            let idle_slot = brain.idle_clip.slot();
            let decision = match shot_effects.startup_actions.get_mut(entity) {
                Ok(mut current) => current.advance_with_idle(clip,
                    shot_effects.stage.stage_id.campaign_index().unwrap_or(0) as i32,
                    &mut brain.spawn_grace_remaining, collision.executable(), idle_slot),
                Err(error) => Err(format!("startup action entity lookup: {error}")),
            };
            let decision = match decision {
                Ok(decision) => decision,
                Err(error) => {
                    error!("enemy slot {slot} startup action: {error}");
                    body.velocity = Vec2::ZERO;
                    continue;
                }
            };
            if let Some(frame) = decision.decoded_frame {
                brain.last_root = clip.steps[frame];
                decoded_frame = frame;
            }
            if decision.reselected {
                contacts.clear();
                brain.last_root.forward = clip.entry.forward;
            }
            if decision.motion_pass_reached_root {
                let step = FixedPoint::from_world(
                    motion_math.displacement(previous_root, brain.heading_index),
                );
                let proposed = FixedPoint {
                    x: body.source_position.x.wrapping_add(step.x),
                    z: body.source_position.z.wrapping_add(step.z),
                };
                match collision.resolve_fixed(body.source_position, proposed, &active) {
                    Ok(resolved) => {
                        body.source_position = resolved;
                        body.position = resolved.world();
                        commands.entity(entity).insert(StartupMotionApplied);
                    }
                    Err(error) => {
                        error!("enemy slot {slot} startup collision: {error}");
                        body.velocity = Vec2::ZERO;
                        continue;
                    }
                }
            }
            if let Some(next_slot) = decision.requested_slot {
                contacts.clear();
                let next = motion.startup_action(next_slot)
                    .unwrap_or_else(|| panic!("startup action {:#x} requested unbound {next_slot:#x}", action.slot));
                let mut current = shot_effects.startup_actions.get_mut(entity).expect("startup retained");
                current.select(next_slot, next,
                    shot_effects.stage.stage_id.campaign_index().unwrap_or(0) as i32);
                brain.last_root.forward = next.entry.forward;
                info!("enemy slot {slot} startup selection {:#x}->{next_slot:#x} grace={} tick={}",
                    action.slot, brain.spawn_grace_remaining, run.ticks + 1);
            }
            if !decision.call_target_planner {
                if brain.spawn_grace_remaining == 0
                    && clip.events.get(decoded_frame).copied().unwrap_or(0) & 0x4000 != 0
                {
                    let word = combat.step_sound_word();
                    let sound = pc_combat_audio::enemy_step_sound(brain.source_type, word);
                    shot_effects.sounds.push(sound.id as i32, sound.volume as i32, sound.pitch as i32);
                }
                body.velocity = Vec2::ZERO;
                continue;
            }
            commands.entity(entity).remove::<EnemyStartupAction>();
            brain.motion_frame = brain.idle_clip.steps(motion).len();
        } else if brain.spawn_grace_remaining > 0 {
            // 00433780 runs 00433ea0 while actor +0x50 is positive. It
            // returns before ordinary planning only while the decremented
            // counter remains positive. When it reaches zero, 00433ea0
            // calls 00434220 on this same callback.
            brain.spawn_grace_remaining -= 1;
            if brain.spawn_grace_remaining > 0 && brain.birth_frame.is_none() {
                let (steps, entry) = match brain.motion {
                    EnemyMotion::Run => (&motion.suit_run_steps, motion.suit_run_entry),
                    EnemyMotion::Walk => (&motion.suit_walk_steps, motion.suit_walk_entry),
                    EnemyMotion::Stand => (brain.idle_clip.steps(motion), RootStep::ZERO),
                    _ => {
                        error!("source spawn grace entered unsupported {:?} clip", brain.motion);
                        body.velocity = Vec2::ZERO;
                        continue;
                    }
                };
                if brain.motion_frame >= steps.len() {
                    contacts.clear();
                    brain.motion_frame = 0;
                    brain.last_root.forward = entry.forward;
                }
                body.velocity = if brain.motion == EnemyMotion::Stand {
                    Vec2::ZERO
                } else {
                    motion_math.displacement(brain.last_root, brain.heading_index)
                        / time.delta_secs()
                };
                brain.last_root = steps[brain.motion_frame];
                brain.motion_frame += 1;
                continue;
            }
        }
        let event = if resumed_from_pickup {
            0
        } else if brain.birth_frame.is_some() {
            motion.suit_event_once(active_clip, decoded_frame)
        } else {
            motion.suit_event(active_clip, decoded_frame)
        };
        if event & 0x4000 != 0 {
            let word = combat.step_sound_word();
            let sound=pc_combat_audio::enemy_step_sound(brain.source_type,word);
            shot_effects.sounds.push(sound.id as i32,sound.volume as i32,sound.pitch as i32);
            info!(
                "enemy {:?} footstep at tick {}: rng={word}",
                entity, run.ticks
            );
        }
        if let Some(frame) = brain.birth_frame {
            body.velocity = Vec2::ZERO;
            if Some(frame.saturating_add(1)) == motion.suit_birth_frames {
                // Frame zero is selected on the spawn callback. After the
                // final displayed BSBRTH frame, the source's exhausted
                // callback selects RUN now; movement starts next update.
                brain.heading_index = enemy_steering::turn_toward(
                    brain.heading_index, body.position, player.position,
                );
                brain.birth_frame = None;
                brain.motion = EnemyMotion::Run;
                brain.last_root = motion.suit_run_steps[0];
                contacts.clear();
            brain.motion_frame = 1;
                fighter.facing = enemy_steering::facing(brain.heading_index);
                continue;
            }
            // Frame zero was decoded on the spawn tick. The PC chooses RUN
            // on the callback after BSBRTH's exhausted frame.
            let next_frame = frame + 1;
            if next_frame == brain.birth_turn_frame {
                brain.heading_index = enemy_steering::turn_toward(
                    brain.heading_index,
                    body.position,
                    player.position,
                );
            }
            brain.birth_frame = Some(next_frame);
            fighter.facing = enemy_steering::facing(brain.heading_index);
            continue;
        }
        // An exhausted STEPB reaches 0042a320 on this same callback. The
        // ordinary planner can select WALK while retaining its last root.
        let mut returned_from_response = false;
        if brain.kind.uses_suit_rules() && fighter.attack.is_none() && !resumed_from_pickup {
            // 00435270 rejects BLOCKIN1; BLOCKSB1 and BLOCKOT1 can still
            // test the target and consume a chance draw on this callback.
            let has_target = matches!(brain.target, Some(EnemyTarget::Player(_)));
            consider_guard(
                entity,
                &body,
                &mut brain,
                &motion,
                &mut combat,
                GuardInputs {
                    opponent: player,
                    opponent_fighter: player_fighter,
                    opponent_attack_enabled: player_stride.attack_history.enabled,
                    opponent_heading: player_heading,
                    primary,
                    has_target,
                    event_flags: motion.suit_event(active_clip, decoded_frame),
                    tick: run.ticks + 2,
                },
            &mut contacts);
            if brain.motion.is_guard_response() {
                let steps = match brain.motion {
                    EnemyMotion::BlockIn => &motion.suit_block_in,
                    EnemyMotion::BlockHit => &motion.suit_block_hit,
                    EnemyMotion::BlockHold => &motion.suit_block_hold,
                    EnemyMotion::BlockOut => &motion.suit_block_out,
                    EnemyMotion::CounterAttack => &motion.suit_counter_attack,
                    EnemyMotion::CounterGrab => &motion.suit_counter_grab,
                    EnemyMotion::CounterKick => &motion.suit_counter_kick,
                    _ => unreachable!(),
                };
                if brain.motion_frame >= steps.len() {
                    if let Some(next) = enemy_defense::next_clip(brain.motion) {
                        brain.motion = next;
                        contacts.clear();
                        brain.motion_frame = 0;
                        let next_entry = match next {
                            EnemyMotion::BlockHold => motion.suit_block_hold_entry,
                            EnemyMotion::BlockOut => motion.suit_block_out_entry,
                            EnemyMotion::CounterAttack | EnemyMotion::CounterGrab | EnemyMotion::CounterKick => unreachable!(),
                            _ => unreachable!(),
                        };
                        brain.last_root.forward = next_entry.forward;
                    } else {
                        // An ended ATTACK1/ATTACK2/ATTACK3 calls close combat directly via
                        // 00435060 -> 00434040. BLOCKOT1 instead returns
                        // through the ordinary movement planner.
                        returned_from_response = matches!(
                            brain.motion,
                            EnemyMotion::CounterAttack | EnemyMotion::CounterGrab | EnemyMotion::CounterKick
                        );
                        brain.motion = EnemyMotion::Stand;
                        brain.motion_frame = brain.idle_clip.steps(motion).len();
                    }
                }
                if brain.motion.is_guard_response() {
                    let steps = match brain.motion {
                        EnemyMotion::BlockIn => &motion.suit_block_in,
                        EnemyMotion::BlockHit => &motion.suit_block_hit,
                        EnemyMotion::BlockHold => &motion.suit_block_hold,
                        EnemyMotion::BlockOut => &motion.suit_block_out,
                        EnemyMotion::CounterAttack => &motion.suit_counter_attack,
                        EnemyMotion::CounterGrab => &motion.suit_counter_grab,
                        EnemyMotion::CounterKick => &motion.suit_counter_kick,
                        _ => unreachable!(),
                    };
                    body.velocity = motion_math.displacement(brain.last_root, brain.heading_index)
                        / time.delta_secs();
                    brain.last_root = steps[brain.motion_frame];
                    brain.motion_frame += 1;
                    fighter.facing = enemy_steering::facing(brain.heading_index);
                    continue;
                }
            }
        }
        if let Some(attack) = fighter.attack {
            // Active PC punch callbacks leave facing fixed. The ADT root
            // still advances before the next actor movement pass.
            if let Some(strike) = attack
                .suit_strike
                .and_then(|slot| motion.suit_strikes.get(&slot))
            {
                body.velocity = motion_math.displacement(brain.last_root, brain.heading_index)
                    / time.delta_secs();
                brain.last_root = strike.steps[attack.frame as usize];
            } else {
                body.velocity = Vec2::ZERO;
            }
            continue;
        }
        if brain.attack_completion == Some(EnemyAttackCompletion::CloseCombat)
            || returned_from_response
        {
            // 00435060 sends a completed strike or ATTACK1 to 00434040.
            // KICK3 slot 0x1d resumes 0042a320 navigation on its
            // completion callback and can select WALK without a stand tick.
            // 0042a320 does not run on this callback, so the actor turns
            // once and decodes STBY1 without taking a movement step.
            let facing_error =
                enemy_steering::facing_error(brain.heading_index, body.position, player.position);
            brain.heading_index =
                enemy_steering::turn_toward(brain.heading_index, body.position, player.position);
            fighter.facing = enemy_steering::facing(brain.heading_index);
            if !(-0x1000..=0x1000).contains(&facing_error) {
                combo.ready_at = run.ticks + 5;
            }
            // 00435060 returns from ATTACK1 to close combat while 00437a60
            // still carries the preceding pose's lateral root. STBY1 only
            // replaces that root when no strike is selected.
            let entry_lateral = brain.last_root.lateral;
            brain.motion = EnemyMotion::Stand;
            contacts.clear();
            brain.motion_frame = 1;
            brain.last_root = brain.idle_clip.steps(motion)[0];
            body.velocity = Vec2::ZERO;
            if begin_enemy_weapon(
                run.ticks, facing_error, &mut combo, &mut brain, &mut equipment,
                &mut items, &motion, entity, slot, body.source_position, rocket_target_position, &mut shot_effects,
            ) {
                contacts.clear();
                body.velocity = if brain.weapon_phase.is_some_and(|phase|!phase.has_motion(motion)) {
                    Vec2::ZERO
                } else {motion_math.displacement(brain.last_root,brain.heading_index)/time.delta_secs()};
                continue;
            }
            let item_mask = match enemy_melee_item_mask(&equipment, &items, collision.executable()) {
                Ok(mask) => mask,
                Err(error) => {
                    warn!("enemy melee equipment: {error}");
                    continue;
                }
            };
            match combat.choose_with_grab(
                brain.melee_profiles[brain.melee_selector],
                &mut combo,
                run.ticks,
                target_allows_melee && grapple.links(ActorSlot(0)).holding.is_none()
                    && !shot_effects.enemy_grab.pair_for_victim(crate::game::PlayerSlot::FIRST).copied().is_some_and(|pair|pair.attachment.victim_is_held()),
                item_mask,
                || {
                    let candidate = enemy_grab::candidate(&shot_effects.enemy_grab,
                        &body, brain.heading_index, player, player_heading.index,
                        player_fighter.health, *player_action.as_ref().map_err(Clone::clone)?, &grapple);
                    let started = shot_effects.enemy_grab.try_begin_for_player(crate::game::PlayerSlot::FIRST, candidate, ActorSlot(slot),
                        *character, brain.source_type, run.ticks + 1, &shot_effects.assets,*player_character)?;
                    if started {
                        let sound = pc_combat_audio::actor_grab_voice(brain.source_type);
                        shot_effects.sounds.push(sound.id as i32,sound.volume as i32,sound.pitch as i32);
                    }
                    Ok(started)
                },
            ) {
                Ok(Some(action)) => {
                    if action == MeleeAction::Grab {
                        // A continuation word can request GRAB1 without
                        // the random-choice geometry callback (0042aa50).
                        let action = shot_effects.enemy_grab.holder_or_unpaired(crate::game::PlayerSlot::FIRST, ActorSlot(slot), *character, brain.source_type, run.ticks + 1).expect("validated enemy holder lifecycle");
                        if let Err(error) = enemy_grab::select_holder_action(action,
                            &shot_effects.assets, *character, &mut body, &mut brain,
                            &mut fighter, &motion_math, time.delta_secs(),&mut contacts) {
                            error!("enemy grab entry root: {error}");
                        }
                        continue;
                    }
                    if action.strike_slot().is_some() {
                        brain.last_root.lateral = entry_lateral;
                    }
                    apply_enemy_melee_action(
                        action,
                        entity,
                        &mut fighter,
                        &mut body,
                        &mut brain,
                        &equipment, &items,
                        &motion,
                        &motion_math,
                        run.ticks,
                        time.delta_secs(),
                    &mut contacts);
                }
                Ok(None) => {}
                Err(error) => warn!("enemy melee choice: {error}"),
            }
            continue;
        }
        let selected = if brain.kind.uses_suit_rules() {
            match shot_effects.target_catalog.choose(
                collision.executable(), brain.source_type, brain.melee_selector,
                slot, [body.source_position.x, body.source_position.z],
                brain.heading_index, [equipment.left, equipment.right],
                &[PlayerTarget {
                    character_type: 0,
                    health: player_fighter.health as i16,
                    x_fixed_16_16: player.source_position.x,
                    z_fixed_16_16: player.source_position.z,
                }],
                &source_claims, &items,
            ) {
                Ok(selected) => selected,
                Err(error) => {
                    error!("enemy target scorer for actor {slot}: {error}");
                    body.velocity = Vec2::ZERO;
                    continue;
                }
            }
        } else {
            Some(EnemyTarget::Player(0))
        };
        if shot_effects.target_catalog.trace_every_tick {
            info!("PC enemy target scorer actor {slot} tick {}: {selected:?}", run.ticks + 1);
        }
        let (primary, target_position, item_slot) = match selected {
            Some(EnemyTarget::Player(0)) => {
                let claim = enemy_claims::assign(slot, 0, combat.claim_capacity(), &claimants);
                brain.claim = claim;
                brain.target = Some(EnemyTarget::Player(0));
                (claim == ClaimMode::Primary, player.position, None)
            }
            Some(EnemyTarget::Item(item_slot)) => {
                let Some(item) = items.slots.get(item_slot) else {
                    error!("enemy target item {item_slot} is outside the pool");
                    body.velocity = Vec2::ZERO;
                    continue;
                };
                brain.claim = ClaimMode::Unassigned;
                brain.target = Some(EnemyTarget::Item(item_slot));
                (false, item.position.world(), Some(item_slot))
            }
            None => {
                brain.claim = ClaimMode::Unassigned;
                brain.target = None;
                if let Some(claimant) = claimants.iter_mut().find(|claimant| claimant.slot == slot) {
                    claimant.mode = ClaimMode::Unassigned;
                    claimant.target = None;
                }
                if let Some(claim) = slot.checked_sub(2).and_then(|index| source_claims.get_mut(index as usize)) {
                    claim.target_mode = 0;
                    claim.target_index = -1;
                }
                body.velocity = Vec2::ZERO;
                // 00434220 retains an active configured idle clip when
                // scoring finds no target. Decode its next pose rather than
                // resetting frame zero on every callback.
                let steps=brain.idle_clip.steps(motion);
                let frame=next_unassigned_idle_frame(brain.motion,brain.motion_frame,steps.len());
                brain.motion=EnemyMotion::Stand;
                brain.last_root=steps[frame];
                brain.motion_frame=frame+1;
                continue;
            }
            Some(EnemyTarget::Player(other)) => {
                error!("enemy target player {other} is not present in this session");
                body.velocity = Vec2::ZERO;
                continue;
            }
        };
        if let Some(claimant) = claimants.iter_mut().find(|claimant| claimant.slot == slot) {
            claimant.mode = brain.claim;
            claimant.target = match brain.target { Some(EnemyTarget::Player(index)) => Some(index), _ => None };
        }
        if let Some(claim) = slot.checked_sub(2).and_then(|slot| source_claims.get_mut(slot as usize)) {
            claim.target_mode = if item_slot.is_some() { 4 } else if primary { 1 } else { 2 };
            claim.target_index = item_slot.map_or(0, |index| index as i32);
        }
        let active_route_step = (brain.motion.is_step()
            && brain.motion_frame < motion.suit_step_left.len())
            || (brain.motion == EnemyMotion::StepBack
                && brain.motion_frame < motion.suit_step_back.len());
        let steering = if brain.kind.uses_suit_rules() && active_route_step {
            brain.heading_index =
                enemy_steering::turn_toward(brain.heading_index, body.position, target_position);
            Steering {
                heading: brain.heading_index,
                aim: target_position,
                obstacle_hit: false,
            }
        } else if brain.kind.uses_suit_rules() {
            let steering = enemy_navigation::heading_around_obstacles(
                brain.heading_index,
                body.position,
                target_position,
                |heading| collision.probe_ahead(body.position, heading, &active),
            );
            match steering {
                Ok(steering) => {
                    brain.heading_index = steering.heading;
                    steering
                }
                Err(error) => {
                    error!("enemy obstacle probe failed: {error}");
                    body.velocity = Vec2::ZERO;
                    continue;
                }
            }
        } else {
            brain.heading_index =
                enemy_steering::turn_toward(brain.heading_index, body.position, player.position);
            Steering {
                heading: brain.heading_index,
                aim: player.position,
                obstacle_hit: false,
            }
        };
        fighter.facing = enemy_steering::facing(brain.heading_index);
        let active_sidestep =
            brain.motion.is_step() && brain.motion_frame < motion.suit_step_left.len();
        // 00434040 can select a melee clip before 00438670 decodes this
        // frame's pose. Keep the previous pose root for that selection.
        let root_before_motion = brain.last_root;
        body.velocity = match brain.kind {
            EnemyKind::Street | EnemyKind::Boss => {
                if !brain.motion.is_step() || brain.motion_frame >= motion.suit_step_left.len() {
                    let clip_complete = brain.attack_completion
                        == Some(EnemyAttackCompletion::Navigation)
                        || match brain.motion {
                        EnemyMotion::Run => brain.motion_frame >= motion.suit_run_steps.len(),
                        EnemyMotion::Walk => brain.motion_frame >= motion.suit_walk_steps.len(),
                        EnemyMotion::StepLeft => brain.motion_frame >= motion.suit_step_left.len(),
                        EnemyMotion::StepRight => {
                            brain.motion_frame >= motion.suit_step_right.len()
                        }
                        EnemyMotion::StepBack => brain.motion_frame >= motion.suit_step_back.len(),
                        EnemyMotion::Stand => brain.motion_frame >= brain.idle_clip.steps(motion).len(),
                        EnemyMotion::BlockIn
                        | EnemyMotion::BlockHit
                        | EnemyMotion::BlockHold
                        | EnemyMotion::BlockOut
                        | EnemyMotion::CounterAttack | EnemyMotion::CounterGrab | EnemyMotion::CounterKick => unreachable!(),
                    };
                    let mut chosen = if let Some(item_slot) = item_slot {
                        let distance = enemy_steering::approximate_distance(
                            body.position, target_position,
                        );
                        match enemy_navigation::choose_item_pursuit(
                            distance, brain.motion, clip_complete,
                            run.ticks >= combo.ready_at,
                        ) {
                            enemy_navigation::ItemPursuit::Continue => brain.motion,
                            enemy_navigation::ItemPursuit::Backstep => EnemyMotion::StepBack,
                            enemy_navigation::ItemPursuit::Run => EnemyMotion::Run,
                            enemy_navigation::ItemPursuit::Arrived => {
                                let model = items.slots[item_slot].model_id;
                                let action=EnemyPickupAction::begin(model,item_slot);
                                if let crate::enemy_pickup::PickupStep::Continue{applied_root,next_root,..}=action.entry(motion,brain.last_root) {
                                    body.velocity=applied_root.map_or(Vec2::ZERO,|root|motion_math.displacement(root,brain.heading_index)/time.delta_secs());
                                    if let Some(root)=next_root {brain.last_root=root;}
                                }
                                brain.pickup=Some(action);
                                info!("enemy slot {slot} starts pickup phase={:?} source={:#x} item={item_slot} tick={} null_clip={}",
                                    action.phase,action.source_slot(),run.ticks+1,!action.has_pose(motion));
                                continue;
                            }
                        }
                    } else {
                        let neighbors: Vec<_> = positions
                            .iter()
                            .filter(|(other, _)| *other != entity)
                            .map(|(_, position)| Neighbor { position: *position })
                            .collect();
                        match enemy_navigation::choose_motion(
                            MotionContext {
                                from: body.position,
                                target: target_position,
                                steering,
                                primary,
                                current: brain.motion,
                                clip_complete,
                                backstep_ready: run.ticks >= combo.ready_at,
                                neighbors: &neighbors,
                            },
                            |side, heading| collision.sidestep_blocked(
                                body.position, heading, side, &active,
                            ),
                        ) {
                            Ok(chosen) => chosen,
                            Err(error) => {
                                error!("enemy sidestep probe failed: {error}");
                                body.velocity = Vec2::ZERO;
                                continue;
                            }
                        }
                    };
                    if brain.last_sidestep.is_some_and(|previous| {
                        previous.is_step()
                            && chosen.is_step()
                            && previous != chosen
                            && run.ticks < brain.reverse_step_until
                    }) {
                        // PC 0042d970 maps an early opposite sidestep to
                        // the suit's configured standing animation.
                        chosen = EnemyMotion::Stand;
                    }
                    if chosen != brain.motion || clip_complete {
                        brain.motion = chosen;
                        contacts.clear();
                        brain.motion_frame = 0;
                        if chosen.is_step() {
                            brain.last_sidestep = Some(chosen);
                            brain.reverse_step_until = run.ticks + 0x78;
                            brain.last_root.forward = match chosen {
                                EnemyMotion::StepLeft => motion.suit_step_left_entry.forward,
                                EnemyMotion::StepRight => motion.suit_step_right_entry.forward,
                                _ => unreachable!(),
                            };
                        } else if chosen == EnemyMotion::StepBack {
                            brain.last_root.forward = motion.suit_step_back_entry.forward;
                        } else if chosen == EnemyMotion::Stand {
                            brain.last_root = RootStep::ZERO;
                        }
                    }
                }
                let steps = match brain.motion {
                    EnemyMotion::Stand => Some(brain.idle_clip.steps(motion)),
                    EnemyMotion::Run => Some(&motion.suit_run_steps),
                    EnemyMotion::Walk => Some(&motion.suit_walk_steps),
                    EnemyMotion::StepLeft => Some(&motion.suit_step_left),
                    EnemyMotion::StepRight => Some(&motion.suit_step_right),
                    EnemyMotion::StepBack => Some(&motion.suit_step_back),
                    EnemyMotion::BlockIn
                    | EnemyMotion::BlockHit
                    | EnemyMotion::BlockHold
                    | EnemyMotion::BlockOut
                    | EnemyMotion::CounterAttack | EnemyMotion::CounterGrab | EnemyMotion::CounterKick => {
                        unreachable!()
                    }
                };
                if let Some(steps) = steps {
                    // STBY1 still decodes its root each tick. The PC
                    // does not advance a standing suit, but the final
                    // root drives its first RUN/WALK entry tick.
                    let velocity = if brain.motion == EnemyMotion::Stand {
                        Vec2::ZERO
                    } else {
                        motion_math.displacement(brain.last_root, brain.heading_index)
                            / time.delta_secs()
                    };
                    brain.last_root = steps[brain.motion_frame % steps.len()];
                    brain.motion_frame += 1;
                    velocity
                } else {
                    brain.motion_frame += 1;
                    Vec2::ZERO
                }
            }
            EnemyKind::Vehicle => Vec2::ZERO,
        };
        if primary
            && enemy_navigation::may_choose_melee(
                active_sidestep,
                brain.motion,
                enemy_steering::approximate_distance(body.position, player.position),
            )
            && fighter.attack.is_none()
        {
            let weapon_error = enemy_steering::facing_error(
                brain.heading_index, body.position, player.position,
            );
            // The primary, unarmed suit faces its target once more after
            // navigation yields the tick to close combat. This is a separate
            // turn in PC 00434220, after 0042a320 and before 00434040.
            if !returned_from_response {
                let facing_error = enemy_steering::facing_error(
                    brain.heading_index,
                    body.position,
                    player.position,
                );
                brain.heading_index = enemy_steering::turn_toward(
                    brain.heading_index,
                    body.position,
                    player.position,
                );
                fighter.facing = enemy_steering::facing(brain.heading_index);
                // PC 00434040 keeps turning, but its 0042aa50 melee choice
                // waits five ticks when the pre-turn error exceeds 0x1000.
                if !(-0x1000..=0x1000).contains(&facing_error) {
                    combo.ready_at = run.ticks + 5;
                }
            }
            if begin_enemy_weapon(
                run.ticks, weapon_error, &mut combo, &mut brain, &mut equipment,
                &mut items, &motion, entity, slot, body.source_position, rocket_target_position, &mut shot_effects,
            ) {
                contacts.clear();
                body.velocity = if brain.weapon_phase.is_some_and(|phase|!phase.has_motion(motion)) {
                    Vec2::ZERO
                } else {motion_math.displacement(brain.last_root,brain.heading_index)/time.delta_secs()};
                continue;
            }
            let item_mask = match enemy_melee_item_mask(&equipment, &items, collision.executable()) {
                Ok(mask) => mask,
                Err(error) => {
                    warn!("enemy melee equipment: {error}");
                    continue;
                }
            };
            match combat.choose_with_grab(
                brain.melee_profiles[brain.melee_selector],
                &mut combo,
                run.ticks,
                target_allows_melee && grapple.links(ActorSlot(0)).holding.is_none()
                    && !shot_effects.enemy_grab.pair_for_victim(crate::game::PlayerSlot::FIRST).copied().is_some_and(|pair|pair.attachment.victim_is_held()),
                item_mask,
                || {
                    let candidate = enemy_grab::candidate(&shot_effects.enemy_grab,
                        &body, brain.heading_index, player, player_heading.index,
                        player_fighter.health, *player_action.as_ref().map_err(Clone::clone)?, &grapple);
                    let started = shot_effects.enemy_grab.try_begin_for_player(crate::game::PlayerSlot::FIRST, candidate, ActorSlot(slot),
                        *character, brain.source_type, run.ticks + 1, &shot_effects.assets,*player_character)?;
                    if started {
                        let sound = pc_combat_audio::actor_grab_voice(brain.source_type);
                        shot_effects.sounds.push(sound.id as i32,sound.volume as i32,sound.pitch as i32);
                    }
                    Ok(started)
                },
            ) {
                Ok(Some(action)) => {
                    if action == MeleeAction::Grab {
                        // A continuation word can request GRAB1 without
                        // the random-choice geometry callback (0042aa50).
                        let action = shot_effects.enemy_grab.holder_or_unpaired(crate::game::PlayerSlot::FIRST, ActorSlot(slot), *character, brain.source_type, run.ticks + 1).expect("validated enemy holder lifecycle");
                        if let Err(error) = enemy_grab::select_holder_action(action,
                            &shot_effects.assets, *character, &mut body, &mut brain,
                            &mut fighter, &motion_math, time.delta_secs(),&mut contacts) {
                            error!("enemy grab entry root: {error}");
                        }
                        continue;
                    }
                    if action.strike_slot().is_some() {
                        brain.last_root.lateral = root_before_motion.lateral;
                    }
                    apply_enemy_melee_action(
                        action,
                        entity,
                        &mut fighter,
                        &mut body,
                        &mut brain,
                        &equipment, &items,
                        &motion,
                        &motion_math,
                        run.ticks,
                        time.delta_secs(),
                    &mut contacts);
                }
                Ok(None) => {}
                Err(error) => warn!("enemy melee choice: {error}"),
            }
        }
    }
}

/// Source00434220's no-target idle selection followed by the animation pass.
fn next_unassigned_idle_frame(motion: EnemyMotion, next_frame: usize, frame_count: usize) -> usize {
    if motion==EnemyMotion::Stand && next_frame<frame_count {next_frame} else {0}
}

#[allow(clippy::too_many_arguments)]
fn apply_enemy_melee_action(
    action: MeleeAction,
    entity: Entity,
    fighter: &mut Fighter,
    body: &mut Body,
    brain: &mut EnemyBrain,
    equipment: &EnemyEquipment,
    items: &WorldItems,
    motion: &MotionProfile,
    motion_math: &MotionMath,
    tick: u64,
    dt: f32,
    contacts:&mut ActorContactHistory,
) {
    if let Some(mut slot) = action.strike_slot() {
        let throw_style=matches!(slot,0x9f|0xa1).then(||if slot==0xa1 {
            enemy_fire::ItemThrowStyle::Heavy
        } else {enemy_fire::ItemThrowStyle::for_right_item(
            equipment.right.and_then(|index|items.slots.get(index)).map(|item|item.model_id),
            motion.has_enemy_slot(0xa1))});
        if let Some(style)=throw_style {slot=style.windup_slot();}
        let Some(strike) = motion.suit_strikes.get(&slot) else {
            warn!("enemy melee slot {slot:#x} has no loaded GENMALE clip");
            return;
        };
        contacts.clear();
        if let Some(style)=throw_style {
            brain.weapon_phase=Some(enemy_fire::WeaponPhase::ThrowWindup{style,frame:0});
            fighter.attack=None;
        } else {fighter.attack = Some(Attack { event_count: 0,
            kind: if strike.clip.starts_with("KICK") {
                AttackKind::Kick
            } else {
                AttackKind::Punch
            },
            clip: AttackClip::SourceSlot(slot),
            suit_strike: Some(slot),
            duration: strike.steps.len() as u16,
            frame: 0,
        });}
        // 00437a60 preloads the selected clip's root before 00438670
        // moves the actor; the preceding lateral root is retained.
        let entry = RootStep {
            lateral: brain.last_root.lateral,
            forward: strike.entry.forward,
        };
        body.velocity = motion_math.displacement(entry, brain.heading_index) / dt;
        brain.last_root = strike.steps[0];
        info!("enemy {:?} starts {} at tick {}", entity, strike.clip, tick);
        return;
    }
    match action {
        MeleeAction::Rest => {
            // PC 0042aa50's idle_request leaves an active STBY1 clip alone.
            // Restarting it changes the decoded root used by the next WALK.
            if brain.motion == EnemyMotion::Stand
                && brain.motion_frame < brain.idle_clip.steps(motion).len()
            {
                return;
            }
            contacts.clear();
            brain.motion = EnemyMotion::Stand;
            brain.motion_frame = 0;
            brain.last_root = RootStep::ZERO;
            body.velocity = Vec2::ZERO;
        }
        MeleeAction::Grab => unreachable!("paired grabs are applied by their host"),
        MeleeAction::Unhandled(slot) => {
            warn!("enemy melee action {slot:#x} has no native rule yet");
        }
        MeleeAction::Strike(_) => unreachable!(),
    }
}

/// 0043a6a0 clears both +0x58 links when a mounted biker takes a hit.
/// The rider remains an ordinary enemy; its next 00436490 callback can
/// delegate to the shared suit AI after the mount component is removed.
fn dismount_hit_riders(
    mut commands:Commands,run:Res<StageRun>,art:Res<CharacterAssets>,mut telemetry:ResMut<Telemetry>,
    mut riders:Query<(Entity,&ActorSlot,&MountedRider,&Fighter,&mut ScriptedActorPlayback,&mut ActorContactHistory),With<Enemy>>,
    mut bikes:Query<&mut BikeActor,Without<Enemy>>,
){
    for(entity,rider_slot,mounted,fighter,mut animation,mut contacts)in &mut riders{
        if fighter.health>0&&fighter.hit_total<=0&&animation.action()!=0x119{continue}
        if let Ok(mut bike)=bikes.get_mut(mounted.bike){bike.motion.unlink();}
        //43A6A0 clears both58 links before requesting119. The existing
        //scripted clock survives; a rejected live119 is still the sole owner.
        match animation.select_source_action(&art,&mut contacts,0x119){Ok(_)=>{},Err(error)=>{error!("rider dismount selection: {error}");continue}}
        commands.entity(entity).remove::<MountedRider>();
        telemetry.record_event(run.ticks,"bike_dismount",&format!("cause=hit rider_slot={} bike_slot={} health={} hit_total={}",rider_slot.0,mounted.bike_slot.0,fighter.health,fighter.hit_total));
    }
}

/// Actor 51's update is separate from the rider's suit callback. This moves
/// the bike first, then seats the rider at bike joint 1 as in 00435cc0.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct BikeControllerInputs<'w,'s>{
    commands:Commands<'w,'s>,player:Query<'w,'s,(&'static ActorSlot,&'static Body,&'static Fighter),(With<Player>,Without<Enemy>,Without<BikeActor>)>,
    collision:Res<'w,WorldCollision>,run:Res<'w,StageRun>,props:Query<'w,'s,&'static Prop>,
    motion_math:Res<'w,MotionMath>,art:Res<'w,CharacterAssets>,camera:Res<'w,CameraHeading>,
    sounds:ResMut<'w,SoundCueQueue>,telemetry:ResMut<'w,Telemetry>,slots:ResMut<'w,ActorSlots>,combat:ResMut<'w,CombatDirector>,
    bikes:Query<'w,'s,(Entity,&'static ActorSlot,&'static mut BikeActor,&'static mut Body,&'static mut ScriptedActorPlayback,&'static mut ActorContactHistory,Option<&'static mut bike_audio::BikeAudioState>),(With<BikeActor>,Without<Enemy>,Without<Player>)>,
    riders:Query<'w,'s,(&'static MountedRider,&'static mut Body,&'static mut EnemyBrain,&'static mut Fighter,&'static mut ScriptedActorPlayback,&'static mut ActorContactHistory,&'static mut crate::actor_elevation::ActorElevation),(With<Enemy>,Without<Player>,Without<BikeActor>)>,
}
fn drive_bikes(inputs:BikeControllerInputs){
    if let Err(error)=drive_bikes_selected(inputs,None,None){error!("bike controller: {error}");}
}
pub(super) fn drive_bike_slot(In((slot,seat)):In<(u8,[i32;3])>,inputs:BikeControllerInputs)->Result<(),String>{
    if !(2..8).contains(&slot){return Err("bike controller slot outside2..7".into())}
    drive_bikes_selected(inputs,Some(slot),Some(seat))
}
fn drive_bikes_selected(inputs:BikeControllerInputs,only_slot:Option<u8>,cached_seat:Option<[i32;3]>)->Result<(),String>{
    let BikeControllerInputs{mut commands,player,collision,run,props,motion_math,art,camera,mut sounds,mut telemetry,mut slots,mut combat,mut bikes,mut riders}=inputs;
    let active=match collision.active_shapes(run.exit_barrier_open(),run.section==StageSection::GateOpened,
        props.iter().map(|prop|(prop.collision_order,prop.collision_code))){Ok(active)=>active,Err(error)=>return Err(format!("bike collision state: {error}"))};
    for(entity,slot,mut bike,mut body,mut animation,mut contacts,audio)in &mut bikes{
        if only_slot.is_some_and(|expected|slot.0!=expected){continue}
        if riders.get_mut(bike.rider).is_err(){bike.motion.unlink();}
        //27BC0 prepares this skeletal joint before435CC0 changes position or
        //heading. Cache angles are real decoded state, including fresh zeros.
        let seat=if let Some(point)=cached_seat{Ok(point)}else{art.bike_cached_rider_point_with_offset(animation.skeleton_angles(),animation.roots(),animation.local_forward_offset(),
            [body.source_position.x,0,body.source_position.z],bike.motion.heading(),camera.pose())};
        let mut audio=audio.ok_or("bike allocation audio owner absent")?;
        let old_speed=bike.motion.speed();let old_action=animation.action();
        let engine_pitch_word=combat.shared_random_word();
        let moved = bike.motion.moved_position(body.source_position, &motion_math);
        let target = bike_actor_contact::target(moved, player.iter()
            .map(|(slot, body, fighter)| (slot.0, body.source_position, fighter.health)))?;
        let tick=bike.motion.advance_source_action(body.source_position,animation.action(),&motion_math,target,animation.finished());
        body.source_position=tick.position;body.position=tick.position.world();
        let listener=camera.pose();
        audio.update(art.executable(),&mut sounds,fighting_force_pc_core::pc_vehicle_audio::ListenerPose{
            x:listener.offset[0],z:listener.offset[2],heading:listener.yaw as u16},body.source_position,old_speed,engine_pitch_word)?;
        if tick.destroy{
            if only_slot.is_none(){commands.queue(move|world:&mut World|{if let Err(error)=bike_controller_tail::destroy_unlinked(world,entity){error!("bike destruction: {error}");}});}
            continue
        }
        if let Some(selected)=tick.selected_action{
            animation.select(&art,&mut contacts,selected)?;
            if old_action==0x116&&selected==0x115{
                sounds.stop(audio.turn_channel_plus_one.wrapping_sub(1));audio.turn_channel_plus_one=0;
                sounds.push(0x8f,0x9f,0x1700);
            }else if old_action==0x115&&selected==0x116{
                let first=combat.shared_random_word();sounds.push(0xe7,0x5f,0x1580+(first&255)as i32);
                let second=combat.shared_random_word();sounds.push(0xe7,0x7f,0x1700+(second&255)as i32);
            }
        }
        if let Ok((mounted,mut rider_body,mut rider_brain,mut rider_fighter,mut rider_animation,mut rider_contacts,mut elevation))=riders.get_mut(bike.rider){
            if let Some(action)=tick.rider_action{
                let slot=match action{RiderAction::LeanIntoTurn=>0x118,RiderAction::RecoverFromTurn=>0x117};
                rider_animation.select(&art,&mut rider_contacts,slot)?;
            }
            match seat{
                Ok(point)=>{
                    let proposed=FixedPoint{x:point[0],z:point[2]};
                    match collision.resolve_fixed(rider_body.source_position,proposed,&active){
                        Ok(resolved)if resolved==proposed=>{
                            rider_body.source_position=proposed;rider_body.position=proposed.world();rider_body.velocity=Vec2::ZERO;
                            elevation.set_source_fixed(0x00680000);
                        }
                        Ok(_)=>{
                            bike.motion.unlink();
                            match rider_animation.select_source_action(&art,&mut rider_contacts,0x119){
                                Ok(true)=>{commands.entity(bike.rider).remove::<MountedRider>();rider_fighter.attack=None;rider_body.velocity=Vec2::ZERO;}
                                Ok(false)=>{},Err(error)=>return Err(format!("blocked-seat rider119: {error}")),
                            }
                            telemetry.record_event(run.ticks,"bike_dismount",&format!("cause=map_collision rider_slot={} bike_slot={}",bike.rider_slot.0,slot.0));
                        }
                        Err(error)=>return Err(format!("bike rider collision: {error}")),
                    }
                    rider_brain.heading_index=tick.heading;rider_fighter.facing=enemy_steering::facing(tick.heading);
                }
                Err(error)=>return Err(format!("bike cached rider point: {error}")),
            }
            let _=mounted;
        }
    }
    Ok(())
}

#[path = "bike_actor_contact.rs"]
mod bike_actor_contact;
use bike_actor_contact::resolve_bike_contacts;

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct VehicleControllerInputs<'w,'s>{
    commands:Commands<'w,'s>,sounds:ResMut<'w,SoundCueQueue>,stage:Res<'w,StageBlueprint>,run:ResMut<'w,StageRun>,
    motion:Res<'w,MotionProfile>,motion_math:Res<'w,MotionMath>,collision:ResMut<'w,WorldCollision>,
    slots:ResMut<'w,ActorSlots>,items:ResMut<'w,WorldItems>,actor_names:ResMut<'w,ActorNameRegistry>,
    scene_order:Option<ResMut<'w,scene_update_order::SceneUpdateOrder>>,
    players:Query<'w,'s,(&'static ActorSlot,&'static Body,&'static Fighter),(With<Player>,Without<Enemy>)>,
    vehicles:Query<'w,'s,(Entity,&'static ActorSlot,&'static mut VehicleBrain,&'static mut Body,&'static mut EnemyBrain,&'static mut Fighter),With<Enemy>>,
}
fn drive_vehicle(inputs:VehicleControllerInputs){drive_vehicle_selected(inputs,None)}
pub(super) fn drive_vehicle_slot(In(slot):In<u8>,inputs:VehicleControllerInputs)->Result<(),String>{
    if !(2..8).contains(&slot){return Err("vehicle controller slot outside2..7".into())}
    drive_vehicle_selected(inputs,Some(slot));Ok(())
}
fn drive_vehicle_selected(inputs:VehicleControllerInputs,only_slot:Option<u8>){
    let VehicleControllerInputs{mut commands,mut sounds,stage,mut run,motion,motion_math,mut collision,
        mut slots,mut items,mut actor_names,mut scene_order,players,mut vehicles}=inputs;
    for (entity, slot, mut vehicle, mut body, mut brain, mut fighter) in &mut vehicles {
        if only_slot.is_some_and(|expected|slot.0!=expected){continue}
        if vehicle.age_ticks==0 && vehicle.motion.phase==crate::vehicle_motion::VehiclePhase::Driving {
            vehicle.engine_channel_plus_one=(sounds.play(0x85,0,0x1900)+1)as i16;
        }
        vehicle.age_ticks += 1;
        let tick = vehicle.motion.advance(&motion_math);
        body.position = tick.position;
        body.source_position = super::world_collision::FixedPoint::from_world(tick.position);
        brain.heading_index = vehicle.motion.heading;
        fighter.facing = enemy_steering::facing(brain.heading_index);
        if let Some(counter) = tick.release_counter {
            if let Some(release) = stage
                .vehicle
                .releases
                .iter()
                .find(|release| release.stopped_counter == counter)
            {
                let (position, heading) = vehicle.motion.child_pose(
                    &motion_math,
                    release.local_fixed,
                    release.heading_offset,
                );
                let child = release.spawn(position, heading);
                let source_position = super::world_collision::FixedPoint::from_world(position);
                let target = players.iter().filter(|(_, _, fighter)| fighter.health > 0)
                    .map(|(slot, body, _)| (
                        fighting_force_pc_core::pc_collision_math::approximate_distance(
                            source_position.x, source_position.z,
                            body.source_position.x, body.source_position.z,
                        ), slot.0,
                    )).min().map(|(_, slot)| EnemyTarget::Player(slot));
                let claim = release.initial_claim;
                if let Some(_child_entity) = spawn_arriving_enemy(&mut commands, &child,
                    source_position, target, claim, scripted_movement_owner::ArrivalEntry::VehiclePassenger, &motion, &mut slots, &mut items, &mut actor_names) {
                    info!("vehicle passenger initial claim={claim:?} target={target:?}");
                    info!(
                        "vehicle released {:?} at age {} ({:.5},{:.5}) heading {}",
                        release.character, vehicle.age_ticks, position.x, position.y, heading
                    );
                } else {
                    warn!("vehicle suit release failed: all six actor slots are occupied");
                }
            }
        }
        if tick.handoff {
            let fixed = vehicle.motion.fixed_position();
            let remains = stage.vehicle.remains;
            let collision_order = collision.add_oriented_object(
                fixed,
                remains.half_extent,
                vehicle.motion.heading,
                remains.collision_code,
            );
            collision.add_inactive_object_record();
            let (sine, cosine) = motion_math.sine_cosine(vehicle.motion.heading);
            let pose = Vec3::new(body.position.x, 0.0, body.position.y);
            let heading = vehicle.motion.heading.wrapping_mul(32) as i16;
            let body_entity=commands.spawn((
                Prop {
                    kind: PropKind::VehicleRemains,
                    model_id: remains.model_ids[0],
                    source_mpd_offset: usize::MAX,
                    source_position: super::world_collision::FixedPoint { x: fixed[0], z: fixed[1] },
                    source_heading: heading,
                    collision_order,
                    collision_code: remains.collision_code,
                    attack_shape: ContactShape::OrientedRectangle {
                        center: [fixed[0] >> 16, fixed[1] >> 16],
                        half: remains.half_extent,
                        sine,
                        cosine,
                    },
                    car_phase: None,
                    shell: None,
                    car_alarm_sound: None,car_frame:None,parked_wheels:None, car_wreck:None, pimpcar_motion:None,stage21_motion:None,vehicle_body:Some(vehicle_body_pair::VehicleBodyPair::stopped_handoff([fixed[0],0,fixed[1]],heading,vehicle.engine_channel_plus_one)),
                    gate_motion: None,
                    jeep_body: None,
                    traffic_speed: Some(0),
                    bounce_y_fixed: 0,
                    bounce_angle: 0,
                    impact_ticks: 0,
                    smoke_ticks: 0,
                    tilt_angle: 0,
                    roll_angle: 0,
                    health: 4,
                },
                WorldObjectVisual {
                    model_id: remains.model_ids[0],
                    position: pose,
                    heading,
                },

            )).id();
            if let Some(order)=scene_order.as_deref_mut(){
                match order.append_vehicle_pair(body_entity,*slot){
                    Ok(pair)=>{if let Err(error)=collision.bind_object_scene_slot(collision_order,pair.body.index()){error!("vehicle scene collider identity: {error}");}},
                    Err(error)=>error!("vehicle scene tail registration: {error}"),
                }
            }else if stage.stage_id.as_str()=="11"{error!("Stage11 vehicle handoff lacks initialized scene order");}
            //Following41 is canonical paired state, projected by a render view.

            commands.entity(entity).despawn();
            slots.release(*slot);
            // PC 0042bd70 counter 47 advances Stage 11 state 2 -> 3 before
            // 00407aa0 chooses the camera policy for this frame.
            if stage.stage_id.as_str() == "11" {
                run.section = StageSection::VehicleComplete;
            }
            info!(
                "vehicle handoff after {} callbacks at {:?}",
                vehicle.age_ticks, body.position
            );
        }
    }
}

#[derive(SystemParam)]
struct BodyImpactContext<'w, 's> {
    rail_equipment:Query<'w,'s,&'static mut PlayerEquipment,With<Player>>,
    scripted:Query<'w,'s,&'static mut ScriptedActorPlayback>,
    bikes:Query<'w,'s,(Entity,&'static ActorSlot,&'static mut Body,&'static BikeActor),(With<BikeActor>,Without<Fighter>)>,
    null_actions: Query<'w,'s,(Option<&'static EnemyStartupAction>, &'static mut npc_action_state::PendingNpcReaction)>,
    contacts:Query<'w,'s,&'static mut ActorContactHistory>,
    dedicated: Query<'w, 's, &'static mut crate::source_action_playback::SourceActionPlayback, Or<(With<crate::vulkan_runtime::VulkanRuntime>, With<jet_native_controller::JetRuntime>)>>,
    art: Res<'w, CharacterAssets>,
    enemy_grab: ResMut<'w, enemy_grab::EnemyGrab>,
    legacy: ResMut<'w, ImpactEffects>,
    world: ResMut<'w, WorldEffects>,
    sounds: ResMut<'w, SoundCueQueue>,
    camera: Res<'w, CameraHeading>,
    prior_players: Res<'w, PlayerPosesBeforeUpdate>,
    lives: Res<'w, PlayerLives>,
}

fn move_bodies(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    collision: Res<WorldCollision>,
    run: Res<StageRun>,
    grapple: Res<PlayerGrapple>,
    stage: Res<StageBlueprint>,
    motion: Res<MotionProfile>,
    motion_math: Res<MotionMath>,
    dev: Res<DevStart>,
    mut telemetry: ResMut<Telemetry>,
    mut special_contacts: ResMut<SpecialMotionContacts>,
    mut props: Query<&mut Prop>,
    mut items: ResMut<WorldItems>,
    mut combat: ResMut<CombatDirector>,
    mut body_impacts: BodyImpactContext,
    mut bodies: Query<
        (
            Entity,
            &mut Body,
            &mut Fighter,
            &ActorSlot,
            &CharacterId,
            Option<&mut PlayerStride>,
            Option<&PlayerHeading>,
            Option<&mut EnemyReaction>,
            Option<&EnemyDeath>,
            Option<&EnemyBrain>,
            Option<&Stage13Drop>,
            Option<&StartupMotionApplied>,
        ),
        (Without<VehicleBrain>, Without<BikeActor>),
    >,
) {
    let dt = time.delta_secs();
    let active = match collision.active_shapes(
        run.exit_barrier_open(),
        run.section == StageSection::GateOpened,
        props
            .iter()
            .map(|prop| (prop.collision_order, prop.collision_code)),
    ) {
        Ok(active) => active,
        Err(error) => {
            error!("stage collision state failed: {error}");
            return;
        }
    };
    let inspect = dev.inspect_motion_ticks.contains(&(run.ticks + 1));
    let local_pair=body_impacts.enemy_grab.pair_for_victim(crate::game::PlayerSlot::FIRST).copied().and_then(|p|p.victim_action)
        .is_some_and(|a|body_impacts.art.action_metadata(a.slot).is_ok_and(|flags|flags&1!=0))
        && bodies.iter().any(|(_,_,_,slot,_,stride,_,_,_,_,_,_)|slot.0==0&&stride.is_some_and(|s|s.reaction.is_none()));
    let mut actors = bodies
        .iter_mut()
        .filter(|(entity, _, fighter, slot, _, stride, _, reaction, _, _, drop, _)|
            !drop.is_some_and(|drop| drop.phase == DropPhase::Falling)
                && !(slot.0 == 0 && !local_pair && body_impacts.enemy_grab.pair_for_victim(crate::game::PlayerSlot::FIRST).copied().is_some_and(|pair|pair.attachment.victim_is_held()))
                && ((body_impacts.dedicated.contains(*entity)||body_impacts.scripted.contains(*entity)) || !grapple.controls_enemy(**slot) || grapple.releases_to_world_motion(**slot))
                && ((body_impacts.dedicated.contains(*entity)||body_impacts.scripted.contains(*entity)) || fighter.health > 0 || reaction.is_some()
                    || (slot.0==0 && body_impacts.lives.get(crate::game::PlayerSlot::FIRST).is_dying() && !body_impacts.lives.get(crate::game::PlayerSlot::FIRST).actor_removed()
                        && (stride.as_ref().is_some_and(|s|s.reaction.is_some())
                            || body_impacts.enemy_grab.pair_for_victim(crate::game::PlayerSlot::FIRST).copied().is_some_and(|pair|pair.victim_action.is_some())))
                    || grapple.releases_to_world_motion(**slot)))
        .map(
            |(entity, body, fighter, slot, character, stride, heading, enemy_reaction, death, brain, _, startup_moved)| {
                if inspect && slot.0 == 0 {
                    if let (Some(stride), Some(heading)) = (stride.as_ref(), heading) {
                        let entry = stride
                            .reaction
                            .map(|reaction| motion.reaction_entry(reaction.clip));
                        let carried = entry.map(|step| RootStep {
                            lateral: body_impacts.prior_players.get(PlayerSlot::FIRST).carried_lateral,
                            forward: step.forward,
                        });
                        telemetry.record_event(
                            run.ticks + 1,
                            "motion_source",
                            &format!(
                                "slot=0 last_root={:?} prior_lateral={} reaction={:?} entered={:?} entry={:?} carried_step={:?}",
                                stride.last_root,
                                body_impacts.prior_players.get(PlayerSlot::FIRST).carried_lateral,
                                stride.reaction.map(|reaction| reaction.clip.name()),
                                stride.reaction.map(|reaction| reaction.entered_tick),
                                entry,
                                carried.map(|root| FixedPoint::from_world(
                                    motion_math.displacement(root, heading.index)
                                )),
                            ),
                        );
                    }
                }
                let entry = stride.as_ref().and_then(|stride| {
                    stride
                        .reaction
                        .filter(|reaction| reaction.entered_tick == run.ticks)
                        .and_then(|reaction| {
                            let pose = body_impacts.prior_players.for_actor(*slot).ok()?;
                            Some(RootStep {
                                lateral: pose.carried_lateral,
                                forward: motion.reaction_entry(reaction.clip).forward,
                            })
                        })
                });
                let velocity = if startup_moved.is_some() {
                    commands.entity(entity).remove::<StartupMotionApplied>();
                    Vec2::ZERO
                } else {
                    entry.zip(heading).map_or(body.velocity, |(root, heading)| {
                        motion_math.displacement(root, heading.index) / dt
                    })
                };
                let paired_action = body_impacts.enemy_grab.pair_for_victim(crate::game::PlayerSlot::FIRST).copied().and_then(|pair|
                    if slot.0 == 0 {pair.victim_action}
                    else if *slot == pair.holder {pair.holder_action} else {None});
                let falling_impact = paired_action.is_some_and(|action|
                    (action.slot == 0xb4 && action.frame.saturating_sub(1) <= 0x13)
                    || (action.slot == 0x93 && action.frame.saturating_sub(1) <= 0xb))
                    || stride.as_ref().and_then(|stride| stride.reaction).is_some_and(
                    |reaction| reaction.clip.source_slot() == 0x93
                        && reaction.frame.saturating_sub(1) <= 0xb,
                ) || enemy_reaction.as_deref().is_some_and(|reaction| match reaction.clip {
                    EnemyReactionClip::FallRear => reaction.progress.animated_frame().is_some_and(|frame|frame.saturating_sub(1)<=0xb),
                    EnemyReactionClip::FallFront => true,
                    _ => false,
                });
                if let Some(mut stride) = stride {
                    if let Some(reaction) = stride
                        .reaction
                        .filter(|reaction| reaction.entered_tick == run.ticks)
                    {
                        stride.last_root = motion.reaction_steps(reaction.clip)[0];
                    }
                }
                MovingFighter {
                    entity,
                    slot: slot.0,
                    position: body.source_position,
                    velocity,
                    radius: (body.separation_radius * 256.0).round() as i32,
                    bypass_map_collision: brain.is_some_and(|brain| brain.spawn_grace_remaining > 0),
                    receives_push: death.is_none()
                        && !paired_action.is_some_and(|action|matches!(action.slot,10..=23|0xb1..=0xbd|0xa6|0xab))
                        && fighter_separation::receives_push(brain.map(|brain| brain.source_type), fighter.attack.map(|attack| attack.clip.name(motion.for_enemy(*character)))),
                    falling_impact,
                    receives_falling_impact: slot.0 > 1
                        && fighter.health > 0
                        && brain.is_some_and(|brain| brain.kind.uses_suit_rules())
                        && !enemy_reaction.as_deref().is_some_and(|reaction| reaction.clip.blocks_falling_impact()),
                }
            },
        )
        .collect::<Vec<_>>();
    for(entity,slot,body,_)in body_impacts.bikes.iter(){
        actors.push(MovingFighter{entity,slot:slot.0,position:body.source_position,velocity:Vec2::ZERO,
            radius:(body.separation_radius*256.0).round() as i32,bypass_map_collision:true,
            receives_push:true,falling_impact:false,receives_falling_impact: false});
    }
    let before = inspect.then(|| {
        actors
            .iter()
            .map(|actor| {
                (
                    actor.slot,
                    actor.position,
                    FixedPoint::from_world(actor.velocity * dt),
                    actor.bypass_map_collision,
                    actor.receives_push,
                )
            })
            .collect::<Vec<_>>()
    });
    if let Some(before) = &before {
        for &(slot, mut current, step, bypass, _) in before {
            current.x=fighting_force_pc_core::pc_movement::source_entry_x(
                collision.stage_id().campaign_index().expect("source stage index") as i32,current.x);
            let proposed = FixedPoint {
                x: current.x.wrapping_add(step.x),
                z: current.z.wrapping_add(step.z),
            };
            let mut contacts = Vec::new();
            let resolved = if bypass {
                Ok(proposed)
            } else {
                collision.resolve_fixed_observed(current, proposed, &active, |record| {
                    contacts.push(record);
                    Ok(())
                })
            };
            telemetry.record_event(
                run.ticks + 1,
                "motion_map",
                &format!(
                    "slot={slot} proposed=({}, {}) resolved={resolved:?} contacts={contacts:?}",
                    proposed.x, proposed.z,
                ),
            );
        }
    }
    let mut separation_trace = Vec::new();
    let mut dedicated_contacts = Vec::new();
    let ordinary_events = match fighter_separation::advance_with_actor_phases(
        &mut actors,
        dt,
        &collision,
        &active,
        inspect.then_some(&mut separation_trace),
        |actor, admission| {
            if admission {
                if actor.slot==0 && body_impacts.rail_equipment.get(actor.entity).ok()
                    .and_then(|equipment|equipment.wrench).is_some_and(|wrench|wrench.frame>=motion.wrench_steps.len()) {
                    return Ok(fighter_separation::ActorMotion::Resolved{needs_separation:false});
                }
                if let Ok(mut animation)=body_impacts.scripted.get_mut(actor.entity){
                    if animation.finish_null_binding(&body_impacts.art)?||animation.finished(){
                        return Ok(fighter_separation::ActorMotion::Resolved{needs_separation:false});
                    }
                    return Ok(fighter_separation::ActorMotion::Common);
                }
                if !body_impacts.dedicated.contains(actor.entity) {
                    let (_,_,_,_,_,_,_,reaction,_,_,_,_)=bodies.get_mut(actor.entity).map_err(|error|error.to_string())?;
                    if let Ok((startup,mut pending))=body_impacts.null_actions.get_mut(actor.entity) {
                        if npc_action_state::late_null_prepass(reaction.map(|r|r.into_inner()),startup,&mut pending)? {
                            return Ok(fighter_separation::ActorMotion::Resolved{needs_separation:false});
                        }
                    }
                }
                return Ok(fighter_separation::ActorMotion::Common);
            }
            if actor.slot==0 && body_impacts.rail_equipment.get(actor.entity).ok().is_some_and(|equipment|equipment.wrench.is_some()) {
                let mut equipment=body_impacts.rail_equipment.get_mut(actor.entity).map_err(|error|error.to_string())?;
                let(_,_,_,_,_,stride,_,_,_,_,_,_)=bodies.get_mut(actor.entity).map_err(|error|error.to_string())?;
                let mut stride=stride.ok_or("legacy rail movement stride absent")?;
                return match rail_weapon::prepare_late_motion(&mut equipment,&mut stride,&motion,actor.position,actor.velocity,dt)? {
                    rail_weapon::LateRailMotion::Moved(proposal)=>{actor.position=proposal;Ok(fighter_separation::ActorMotion::Resolved{needs_separation:true})},
                    rail_weapon::LateRailMotion::Finished=>Ok(fighter_separation::ActorMotion::Resolved{needs_separation:false}),
                    rail_weapon::LateRailMotion::NotRail=>Err("legacy rail owner disappeared inside ordered phase".into()),
                };
            }
            if actor.slot==0 && (body_impacts.lives.get(crate::game::PlayerSlot::FIRST).is_dying()||local_pair) {
                let (_,_,_,_,character,stride,heading,_,_,_,_,_)=bodies.get_mut(actor.entity).map_err(|e|e.to_string())?;
                let mut stride=stride.ok_or("paired/dead player stride absent")?;
                let heading=heading.ok_or("paired/dead player heading absent")?.index;
                let step=if stride.reaction.is_none() {
                    if let Some(pair)=body_impacts.enemy_grab.pair_for_victim_mut(crate::game::PlayerSlot::FIRST) {
                        let held=pair.attachment.victim_is_held();
                        if let Some(action)=pair.victim_action.as_mut() {
                            Some(player_defeat_motion::prepare_pair(&body_impacts.art,*character,heading,actor.position,action,&mut stride.last_root,run.ticks+1,body_impacts.prior_players.get(PlayerSlot::FIRST).carried_lateral,held)?)
                        }else{None}
                    }else{None}
                }else{None};
                if let Some(step)=step {
                    if let Some(proposal)=step.proposal {
                        actor.position=collision.resolve_fixed_observed(actor.position,proposal,&active,|record|{dedicated_contacts.push(SeparationEvent::ObjectContact{slot:actor.slot,record,oriented_point_tail:None});Ok(())})?;
                    }
                    return Ok(fighter_separation::ActorMotion::Resolved{needs_separation:step.needs_separation});
                }
                if body_impacts.lives.get(crate::game::PlayerSlot::FIRST).is_dying()&&stride.reaction.is_some(){
                    if let Some(proposal)=player_defeat_motion::prepare(&body_impacts.art,*character,heading,actor.position,&mut stride)? {
                        actor.position=collision.resolve_fixed_observed(actor.position,proposal,&active,|record|{dedicated_contacts.push(SeparationEvent::ObjectContact{slot:actor.slot,record,oriented_point_tail:None});Ok(())})?;
                        return Ok(fighter_separation::ActorMotion::Resolved{needs_separation:true});
                    }
                    return Ok(fighter_separation::ActorMotion::Resolved{needs_separation:false});
                }
            }
            if let Ok(mut animation)=body_impacts.scripted.get_mut(actor.entity){
                let (heading,grace)=if let Ok((_,_,_,bike))=body_impacts.bikes.get(actor.entity){
                    (bike.motion.heading(),0)
                }else{
                    let(_,_,_,_,_,_,heading,_,_,brain,_,_)=bodies.get(actor.entity).map_err(|e|e.to_string())?;
                    (heading.map(|h|h.index).or_else(||brain.map(|b|b.heading_index)).ok_or("scripted heading absent")?,brain.map_or(0,|b|b.spawn_grace_remaining))
                };
                let input=crate::dedicated_actor_motion::MotionInputs{heading:heading as i16,spawn_grace_remaining:grace,held_by:grapple.links(ActorSlot(actor.slot)).held_by};
                let(step,proposal)=scripted_movement_owner::prepare_late_motion(&body_impacts.art,collision.executable(),actor.position,&mut animation,input)?;
                if let Some(proposal)=proposal{
                    actor.position=if step.map_pass{collision.resolve_fixed_observed(actor.position,proposal,&active,|record|{
                        dedicated_contacts.push(SeparationEvent::ObjectContact{slot:actor.slot,record,oriented_point_tail:None});Ok(())
                    })?}else{proposal};
                }
                return Ok(fighter_separation::ActorMotion::Resolved{needs_separation:step.needs_separation});
            }
            let Ok(mut playback) = body_impacts.dedicated.get_mut(actor.entity) else {
                return Ok(fighter_separation::ActorMotion::Common);
            };
            let (_, mut body, mut fighter, _, character, _, heading, _, _, brain, _, _) = bodies
                .get_mut(actor.entity).map_err(|error| error.to_string())?;
            let heading = heading.map(|heading| heading.index)
                .or_else(|| brain.map(|brain| brain.heading_index))
                .ok_or("dedicated motion actor has no source heading")?;
            // The dedicated controller changes the canonical source heading.
            // Keep its native render-facing projection in step with that owner.
            fighter.facing = enemy_steering::facing(heading);
            // Earlier slots may already have pushed this actor. Decode/map
            // from that authoritative ordered position, not its stale Body.
            body.source_position = actor.position;
            body.position = actor.position.world();
            let input = crate::dedicated_actor_motion::MotionInputs {
                heading: heading as i16,
                spawn_grace_remaining: brain.map_or(0, |brain| brain.spawn_grace_remaining),
                held_by: grapple.links(ActorSlot(actor.slot)).held_by,
            };
            let on_contact = |record, _: &mut crate::source_action_playback::SourceActionPlayback| {
                dedicated_contacts.push(SeparationEvent::ObjectContact {
                    slot: actor.slot, record, oriented_point_tail: None,
                });
                Ok(())
            };
            let step = match *character {
                CharacterId::Jet => crate::dedicated_actor_motion::advance_jet(
                    &body_impacts.art, &collision, &active, &mut body, &mut playback, input, on_contact),
                CharacterId::Vulkan => crate::dedicated_actor_motion::advance_vulkan(
                    &body_impacts.art, &collision, &active, &mut body, &mut playback, input, on_contact),
                _ => Err("dedicated motion character has no typed source owner".into()),
            }?;
            actor.position = body.source_position;
            Ok(fighter_separation::ActorMotion::Resolved {
                needs_separation: step.needs_separation,
            })
        },
    ) {
        Ok(events) => events,
        Err(error) => {
            error!("fighter movement and separation failed: {error}");
            return;
        }
    };
    let mut events: Vec<SeparationEvent> = special_contacts.0.drain(..)
        .map(|contact| SeparationEvent::ObjectContact {
            slot: 0,
            record: contact.record,
            oriented_point_tail: contact.oriented_point_tail,
        })
        .collect();
    events.extend(dedicated_contacts);
    events.extend(ordinary_events);
    if let Some(before) = before {
        for (slot, position, step, bypass, receives_push) in before {
            if let Some(after) = actors.iter().find(|actor| actor.slot == slot) {
                telemetry.record_event(run.ticks + 1, "motion", &format!(
                    "slot={slot} pre=({}, {}) step=({}, {}) post=({}, {}) bypass={} receives_push={}",
                    position.x, position.z, step.x, step.z,
                    after.position.x, after.position.z, bypass, receives_push,
                ));
            }
        }
        for event in &events {
            telemetry.record_event(run.ticks + 1, "motion_contact", &format!("{event:?}"));
        }
        for decision in separation_trace {
            telemetry.record_event(run.ticks + 1, "separation", &format!("{decision:?}"));
        }
    }
    for actor in actors {
        if let Ok((_,_,mut body,_))=body_impacts.bikes.get_mut(actor.entity){body.source_position=actor.position;body.position=actor.position.world();}
        if let Ok((_, mut body, _, _, _, _, _, _, _, _, _, _)) = bodies.get_mut(actor.entity) {
            body.source_position = actor.position;
            body.position = actor.position.world();
        }
    }
    // PC `00437ce0` can dispatch a linked code-10 car during the actor's
    // motion collision pass. Keep the actor's source contact latch, then use
    // the same car callback and effect pool as an attack contact.
    for event in events {
        let (slot, record, oriented_point_tail) = match event {
            SeparationEvent::FallingImpact { source, target, source_slot, target_slot } => {
                let word = combat.shared_random_word();
                let clip = EnemyReactionClip::from_separation_word(word);
                if let Ok((_, _, mut fighter, _, character, _, _, _, _, _, _, _)) = bodies.get_mut(target) {
                    fighter.attack = None;
                    body_impacts.contacts.get_mut(target).expect("separation victim contact owner").clear();
                    commands.entity(target).insert(EnemyReaction::new(clip, source, run.ticks,body_impacts.art.bound_action_clip(*character,clip.source_slot() as u16).is_some()));
                    info!(
                        "PC actor separation: slot {source_slot} knocked slot {target_slot} into {} at tick {} rng={word}",
                        clip.name(), run.ticks + 1,
                    );
                }
                continue;
            }
            SeparationEvent::ObjectContact { slot, record, oriented_point_tail } => {
                (slot, record, oriented_point_tail)
            }
        };
        if slot != 0 {
            continue;
        }
        let Some(order) = collision.object_order_for_projectile_record(record) else {
            continue;
        };
        let Some(mut prop) = props.iter_mut().find(|prop| prop.collision_order == order && prop.collision_code == 10) else {
            continue;
        };
        let Some((entity, _, mut fighter, _, _, Some(mut stride), Some(heading), _, _, _, _, _)) =
            bodies.iter_mut().find(|(_, _, _, slot, _, _, _, _, _, _, _, _)| slot.0 == 0)
        else {
            continue;
        };
        let eligible = stride.reaction.is_some_and(|reaction| {
            matches!(reaction.clip.source_slot(), 0x93 | 0x94 | 0x9a)
        });
        if !eligible || body_impacts.contacts.get(entity).expect("moving player contact owner").motion_object_contacted() {
            continue;
        }
        body_impacts.contacts.get_mut(entity).expect("moving player contact owner").mark_motion_object_contact();
        let prop = &mut *prop;
        let stage_state = stage.stage_id.campaign_index()
            .expect("active game stage must have a PC campaign index") as i32;
        let (outcome, pickup_slot) = if let Some(point_kind) = oriented_point_tail {
            let point = [
                prop.source_position.x,
                0x8001_0000u32 as i32,
                prop.source_position.z,
            ];
            prop.contact_car(
                point,
                point_kind,
                heading.index as i16,
                body_impacts.camera.current,
                stage_state,
                collision.executable(),
                &mut items,
                &mut body_impacts.world,
                &mut combat,
                &mut body_impacts.sounds,
            ).unwrap_or_else(|error| panic!("PC motion car contact failed: {error}"))
        } else {
            // Special-motion contacts do not yet carry the PC point word.
            body_impacts.legacy.car_body_hit(heading.index, || combat.shared_random_word());
            let mut phase = prop.car_phase.expect("code-10 car has body phase");
            let outcome = apply_car_body_contact(
                &mut prop.model_id,
                &mut phase,
                &mut prop.health,
                prop.source_position,
                prop.source_heading,
                stage_state,
                collision.executable(),
                &mut items,
            ).unwrap_or_else(|error| panic!("PC motion car contact failed: {error}"));
            prop.car_phase = Some(phase);
            if matches!(outcome.0,CarBodyHit::Transition{phase:CarBodyPhase::Open}){
                prop.parked_wheels.as_mut().expect("source parked following row initialized").model=0x37;
            }
            outcome
        };
        if matches!(outcome, CarBodyHit::Transition { phase: CarBodyPhase::Open }) {
            fighter.bonus_tokens = fighter.bonus_tokens.wrapping_add(1);
        }
        info!("PC actor-motion car contact at tick {}: {:?}, pickup={pickup_slot:?}", run.ticks, outcome);
    }
}

/// `00433780` calls `0042c9d0` for an actor linked to Hawk. The ordinary
/// movement system excludes that actor and this callback owns its position.
fn follow_grappled_enemy(
    mut grapple: ResMut<PlayerGrapple>,
    run: Res<StageRun>,
    collision: Res<WorldCollision>,
    props: Query<&Prop>,
    player: Query<(&Body, &PlayerHeading), With<Player>>,
    mut enemies: Query<(&ActorSlot, &mut Body, &mut Fighter, &mut EnemyBrain), (With<Enemy>, Without<Player>)>,
    mut telemetry: ResMut<Telemetry>,
) {
    let Some(pair) = grapple.active_for(crate::game::PlayerSlot::FIRST) else { return };
    if !pair.attachment.victim_is_held()||matches!(pair.phase, GrapplePhase::NeutralRelease { .. }
        | GrapplePhase::RearRelease { .. }) || pair.skip_follow_tick == Some(run.ticks + 1) { return; }
    let Ok((holder_body, holder_heading)) = player.single() else { return };
    let Ok(active) = collision.active_shapes(
        run.exit_barrier_open(),
        run.section == StageSection::GateOpened,
        props.iter().map(|prop| (prop.collision_order, prop.collision_code)),
    ) else { return };
    let Some((_, mut target_body, mut target_fighter, mut target_brain)) = enemies.iter_mut()
        .find(|(slot, _, _, _)| **slot == pair.slot) else {
            grapple.clear_active_for(crate::game::PlayerSlot::FIRST);
            return;
        };
    if target_fighter.health <= 0 {
        grapple.clear_active_for(crate::game::PlayerSlot::FIRST);
        return;
    }
    let target = HeldActor {
        action: if pair.escaping { i32::from(held_victim::escape_slot(target_brain.source_type)) } else { 0xab },
        heading: target_brain.heading_index,
        position: [target_body.source_position.x, target_body.source_position.z],
        hold_mode: 0,
    };
    let holder = Holder {
        actor_type: 0,
        heading: holder_heading.index,
        position: [holder_body.source_position.x, holder_body.source_position.z],
        hold_mode: 0,
    };
    match pc_held_actor_follow::follow_held_actor(
        collision.executable(), holder, target,
        |current, proposed| {
            let resolved = collision.resolve_fixed(
                FixedPoint { x: current[0], z: current[1] },
                FixedPoint { x: proposed[0], z: proposed[1] }, &active,
            )?;
            Ok([resolved.x, resolved.z])
        },
    ) {
        Ok(result) => {
            target_brain.heading_index = result.actor.heading;
            target_fighter.facing = enemy_steering::facing(result.actor.heading);
            if result.still_linked {
                target_body.source_position = FixedPoint {
                    x: result.actor.position[0], z: result.actor.position[1],
                };
                target_body.position = target_body.source_position.world();
            } else {
                grapple.clear_active_for(crate::game::PlayerSlot::FIRST);
                telemetry.record_event(run.ticks + 1, "grapple_break", "stage_collision");
            }
        }
        Err(error) => {
            error!("held enemy follow failed: {error}");
            grapple.clear_active_for(crate::game::PlayerSlot::FIRST);
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum AttackSide {
    Player,
    Enemy,
}

#[derive(SystemParam)]
struct AttackContext<'w, 's> {
    frame_geometry:Option<Res<'w,cached_actor_geometry::ActorFrameGeometry>>,
    contacts:Query<'w,'s,&'static mut ActorContactHistory>,
    lives: ResMut<'w, PlayerLives>,
    commands: Commands<'w, 's>,
    dev: Res<'w, DevStart>,
    actor_slots: Query<'w, 's, &'static ActorSlot>,
    fighters: Query<
        'w,
        's,
        (
            Entity,
            &'static mut Fighter,
            &'static mut Body,
            &'static CharacterId,
            Option<&'static EnemyBrain>,
            Option<&'static Player>,
        ),
    >,
    props: Query<'w, 's, (Entity, &'static mut Prop)>,
    stage: Res<'w, StageBlueprint>,
    collision: ResMut<'w, WorldCollision>,
    items: ResMut<'w, WorldItems>,
    sounds: ResMut<'w, SoundCueQueue>,
    run: ResMut<'w, StageRun>,
    sequence_objects: Option<ResMut<'w,crate::scripted_object_runtime::SequenceObjects>>,
    target_selection: ResMut<'w, crate::game::PlayerTargetSelections>,
    team_policy:Option<Res<'w,player_combat_owner::SourceUnarmedPlayerPolicy>>,
    motion: Res<'w, MotionProfile>,
    secondary_motion: Option<Res<'w,crate::player_motion::SecondaryPlayerMotion>>,
    damage: Res<'w, DamageRules>,
    combat: ResMut<'w, CombatDirector>,
    world_effects: ResMut<'w, WorldEffects>,
    characters: Res<'w, CharacterAssets>,
    camera: Res<'w, CameraHeading>,
    pre_players: Res<'w, PlayerPosesBeforeUpdate>,
    player_heading: Query<'w, 's, &'static PlayerHeading, With<Player>>,
    player_stride: Query<'w, 's, &'static mut PlayerStride, With<Player>>,
    player_equipment: Query<'w, 's, (&'static mut PlayerEquipment, &'static SimulationPose), With<Player>>,
    grapple: ResMut<'w, PlayerGrapple>,
    enemy_grab: ResMut<'w, enemy_grab::EnemyGrab>,
    enemy_equipment: Query<'w, 's, &'static mut EnemyEquipment, With<Enemy>>,
    drops: Query<'w, 's, &'static Stage13Drop>,
    enemy_reactions: unarmed_npc_receiver::Reactions<'w,'s>,
    npc_receivers: unarmed_npc_receiver::Owners<'w,'s>,
    dedicated_actions: DedicatedNpcActions<'w, 's>,
    dedicated_planning: DedicatedNpcPlanning<'w, 's>,
    enemy_poses: Query<'w, 's, &'static SimulationPose, With<Enemy>>,
}

#[path = "player_melee.rs"]
mod player_melee;
#[path="player_combat_owner.rs"]
pub(crate) mod player_combat_owner;
#[path="player_projectile_receiver.rs"]
pub(crate) mod player_projectile_receiver;

pub(crate) fn melee_for(subject:Option<Entity>,context:AttackContext){
    if let Some(subject)=subject{if let Err(error)=melee_for_owner(subject,PlayerSlot::FIRST,context){error!("player melee owner: {error}");}}
}
pub(crate) fn melee_for_owner(entity:Entity,owner:PlayerSlot,mut context:AttackContext)->Result<(),String>{
    let slot=*context.actor_slots.get(entity).map_err(|_|"melee actor slot absent")?;
    let identity=player_melee::PlayerMeleeIdentity::new(entity,slot)?;
    if identity.owner()!=owner{return Err("melee caller/actor owner mismatch".into())}
    let(_,fighter,_,character,_,marker)=context.fighters.get(entity).map_err(|_|"melee Fighter absent")?;
    if marker.is_none(){return Err("melee subject is not an actual Player".into())}
    let other_live=context.fighters.iter().any(|(e,f,..,player)|e!=entity&&player.is_some()&&f.health>0);
    if fighter.attack.is_some(){player_combat_owner::validate_unarmed(other_live,context.team_policy.as_deref())?;}
    let primary=Res::clone(&context.motion);let secondary=context.secondary_motion.as_ref().map(Res::clone);
    let motion=crate::player_motion::motion_for_player(&primary,secondary.as_deref(),&context.stage.stage_id,
        owner,slot,*character).map_err(|e|format!("player melee motion: {e:?}"))?;
    player_melee::dispatch_actor_contacts(identity,motion,&mut PlayerMeleeHost{context:&mut context});Ok(())
}
fn melee_events_for(subject:Option<Entity>,events:u16,contact_action:i32,context:AttackContext){
    if let Some(subject)=subject{if let Err(error)=melee_events_for_owner(subject,PlayerSlot::FIRST,events,contact_action,context){error!("player contact owner: {error}");}}
}
pub(crate) fn melee_events_for_owner(entity:Entity,owner:PlayerSlot,events:u16,contact_action:i32,mut context:AttackContext)->Result<(),String>{
    let slot=*context.actor_slots.get(entity).map_err(|_|"contact actor slot absent")?;
    if PlayerSlot::new(slot.0)?!=owner{return Err("contact caller/actor owner mismatch".into())}
    let(_,fighter,_,character,_,marker)=context.fighters.get(entity).map_err(|_|"contact Fighter absent")?;
    if marker.is_none(){return Err("contact subject is not an actual Player".into())}
    let primary=Res::clone(&context.motion);let secondary=context.secondary_motion.as_ref().map(Res::clone);
    crate::player_motion::motion_for_player(&primary,secondary.as_deref(),&context.stage.stage_id,
        owner,slot,*character).map_err(|e|format!("player contact motion: {e:?}"))?;
    if fighter.attack.is_some()&&crate::player_contacts::ordered_joints(u32::from(events)).next().is_some(){
        let other_live=context.fighters.iter().any(|(e,f,..,player)|e!=entity&&player.is_some()&&f.health>0);
        player_combat_owner::validate_unarmed(other_live,context.team_policy.as_deref())?;
    }
    for joint in crate::player_contacts::ordered_joints(u32::from(events)) {
        resolve_contact_pass_events(&mut context,AttackSide::Player,Some(joint),Some(entity),Some((events,contact_action)));
    }Ok(())
}

fn resolve_player_attacks(mut context: AttackContext) {
    //Keep the adapter Solo until complete player callbacks can be ordered.
    let mut players = context.fighters.iter().filter(|(_, _, _, _, _, player)| player.is_some())
        .map(|(entity, ..)| entity);
    let Some(entity) = players.next() else { return; };
    if players.next().is_some() { return; }
    let Ok(slot) = context.actor_slots.get(entity) else { return; };
    let Ok(identity) = player_melee::PlayerMeleeIdentity::new(entity, *slot) else { return; };
    if identity.owner() != PlayerSlot::FIRST {
        error!("Solo player melee requires actor slot zero");
        return;
    }
    drop(players);
    let primary=Res::clone(&context.motion);
    let secondary=context.secondary_motion.as_ref().map(Res::clone);
    let Ok((_,_,_,character,..))=context.fighters.get(entity)else{return};
    let motion=match crate::player_motion::motion_for_player(&primary,secondary.as_deref(),
        &context.stage.stage_id,identity.owner(),identity.actor(),*character) {
        Ok(profile)=>profile,Err(error)=>{error!("player melee motion owner: {error:?}");return;}
    };
    player_melee::dispatch_actor_contacts(identity, &motion,
        &mut PlayerMeleeHost {context: &mut context});
}

struct PlayerMeleeHost<'a, 'w, 's> { context: &'a mut AttackContext<'w, 's> }
impl player_melee::ActorContactHost for PlayerMeleeHost<'_, '_, '_> {
    fn current_attack(&self, identity: player_melee::PlayerMeleeIdentity) -> Option<Attack> {
        if self.context.actor_slots.get(identity.entity()).ok().copied() != Some(identity.actor()) { return None; }
        let (_, fighter, _, _, _, player) = self.context.fighters.get(identity.entity()).ok()?;
        if player.is_none() || (fighter.health <= 0 && !self.context.lives.get(identity.owner())
            .first_final_callback_at(self.context.run.ticks + 1)) { return None; }
        fighter.attack
    }
    fn dispatch_joint(&mut self, identity: player_melee::PlayerMeleeIdentity, joint: u8) {
        resolve_contact_pass(self.context, AttackSide::Player, Some(joint), Some(identity.entity()));
    }
}

fn resolve_enemy_attacks(mut context: AttackContext) {
    resolve_enemy_held_contacts(&mut context);
    resolve_contacts(context, AttackSide::Enemy);
}

///00433780 dispatches the flagged frame callback after contact resolution.
///Use the cached pre-input pose; navigation may already have selected a new clip.
fn resolve_enemy_swing_sounds(
    motion: Res<MotionProfile>,
    run: Res<StageRun>,
    mut sounds: ResMut<crate::game_audio::SoundCueQueue>,
    mut telemetry: ResMut<Telemetry>,
    actors: Query<(&ActorSlot,&CharacterId,&Fighter,&EnemyBrain,&SimulationPose,Option<&EnemyReaction>),With<Enemy>>,
) {
    let mut requests=actors.iter().filter_map(|(slot,character,fighter,brain,pose,reaction)| {
        if fighter.health<=0 || reaction.is_some() {return None;}
        let attack=fighter.attack?;
        let action=attack.suit_strike?;
        if attack.frame==0 || !fighting_force_pc_core::pc_attack_frame_callback::generic_swoosh_callback_slot(i32::from(action)) {return None;}
        let profile=motion.for_enemy(*character);
        if pose.clip!=attack.clip.name(profile) {return None;}
        let event=profile.suit_event_once(&pose.clip,pose.frame);
        if event&0x1000==0 {return None;}
        let sound=pc_audio::generic_swoosh_sound(u32::from(event))?;
        Some((slot.0,brain.source_type,action,pose.frame,sound))
    }).collect::<Vec<_>>();
    requests.sort_by_key(|request|request.0);
    for (slot,kind,action,frame,sound) in requests {
        sounds.push_request(sound);
        telemetry.record_event(run.ticks+1,"enemy_swing_swoosh",&format!("actor={slot} type={kind} action={action:#x} frame={frame} sound={:#x}",sound.id));
    }
}

/// 0042b4d0 tests actor +0x0c, the selected PC action, before its radius
/// check. Read the same gameplay state that chooses Hawk's active ADT clip;
/// the render pose is updated later and can still show the preceding clip.
fn player_held_victim_action(
    fighter: &Fighter, stride: &PlayerStride, equipment: &PlayerEquipment,
    grapple: &PlayerGrapple, characters: &CharacterAssets, items: &WorldItems,
) -> Result<i32,String> {player_held_victim_action_for(CharacterId::Hawk,fighter,stride,equipment,grapple,characters,items)}
///Explicit Solo wrapper; paired callers must supply their source owner.
pub(crate) fn player_held_victim_action_for(
    character:CharacterId,fighter: &Fighter, stride: &PlayerStride, equipment: &PlayerEquipment,
    grapple: &PlayerGrapple, characters: &CharacterAssets, items: &WorldItems,
) -> Result<i32,String> {
    player_held_victim_action_for_owner(PlayerSlot::FIRST,character,fighter,stride,equipment,grapple,characters,items)
}
pub(crate) fn player_held_victim_action_for_owner(
    owner:PlayerSlot,character:CharacterId,fighter:&Fighter,stride:&PlayerStride,equipment:&PlayerEquipment,
    grapple:&PlayerGrapple,characters:&CharacterAssets,items:&WorldItems,
)->Result<i32,String>{
    player_action_slot_for_owner(owner,fighter,stride,equipment,grapple,
        |name|characters.held_victim_action_slot_for(character,name),items,&characters.player_idle_bindings(character))
}

///Explicit Solo compatibility entry for existing single-player services.
fn player_action_slot(
    fighter: &Fighter,
    stride: &PlayerStride,
    equipment: &PlayerEquipment,
    grapple: &PlayerGrapple,
    resolve_name: impl Fn(&str) -> Result<i32,String>,
    items: &WorldItems,
    idle_bank:&impl world_items::PlayerIdleBank,
) -> Result<i32, String> {
    player_action_slot_for_owner(PlayerSlot::FIRST,fighter,stride,equipment,grapple,resolve_name,items,idle_bank)
}
fn player_action_slot_for_owner(
    owner:PlayerSlot,fighter:&Fighter,stride:&PlayerStride,equipment:&PlayerEquipment,
    grapple:&PlayerGrapple,resolve_name:impl Fn(&str)->Result<i32,String>,
    items:&WorldItems,idle_bank:&impl world_items::PlayerIdleBank,
)->Result<i32,String>{
    if equipment.wrench.is_some() { return Ok(0x82); }
    if let Some(reaction) = stride.reaction {
        return Ok(reaction.clip.source_slot());
    }
    if fighter.attack.is_none() && grapple.active_for(owner).is_some_and(|pair|pair.attachment.holder_holds_victim()&&pair.phase==GrapplePhase::Holding) {
        return resolve_name("STBY7");
    }
    if let Some(pickup) = equipment.animation {
        return Ok(pickup.slot);
    }
    if let Some(action) = equipment.held_action {
        if let Some(slot) = action.source_slot() {
            return Ok(slot);
        }
        return resolve_name(action.clip);
    }
    if let Some(attack) = fighter.attack {
        return match attack.clip {
            AttackClip::SourceSlot(slot)|AttackClip::SelectedHold(slot) => Ok(i32::from(slot)),
            AttackClip::Named(name) => resolve_name(name),
        };
    }
    if stride.jump.is_some() {
        //0044e970 selects slot0x9e for this jump. JUMP1 has other PC
        //aliases with different target gates; its name is insufficient.
        return Ok(0x9e);
    }
    if stride.turn_frame.is_some() {
        return resolve_name(equipment.held_turn_clip(items));
    }
    if stride.moving {
        return resolve_name(
            if stride.running { equipment.held_run_clip(items) } else { equipment.held_walk_clip(items) });
    }
    Ok(i32::from(equipment.idle_action(items,idle_bank)?.slot))
}

/// The PC sends event 0x400 to 0042b4d0 before its ordinary joint-contact
/// callback. Keep the actor state in ECS; the source-specific gate and
/// reaction choice live in the shared equipped-combat subsystem.
fn resolve_enemy_held_contacts(context: &mut AttackContext) {
    let mut attackers = context.fighters.iter_mut().filter_map(
        |(entity, fighter, body, character, brain, side)| {
            let brain = brain.filter(|_| side.is_none())?;
            let attack = fighter.attack?;
            attack.suit_strike?;
            if fighter.health <= 0 || attack.frame == 0 {
                return None;
            }
            let clip = attack.clip.name(context.motion.for_enemy(*character));
            (context.motion.for_enemy(*character)
                .suit_event_once(clip, usize::from(attack.frame - 1)) & 0x400 != 0)
                .then_some((entity, context.actor_slots.get(entity).ok()?.0,
                    *body, *character, brain.heading_index, attack))
        },
    ).collect::<Vec<_>>();
    attackers.sort_by_key(|(_, slot, ..)| *slot);
    for (attacker, attacker_slot, body, character, heading, attack) in attackers {
        let Ok(equipment) = context.enemy_equipment.get_mut(attacker) else { continue };
        let Some(item_slot) = equipment.right else { continue };
        let Some(item) = context.items.slots.get(item_slot) else { continue };
        let model_id = item.model_id;
        let clip = attack.clip.name(context.motion.for_enemy(character));
        let point = match (if let Some(cache)=context.frame_geometry.as_deref(){cache.view(attacker,ActorSlot(attacker_slot)).held(&context.characters,model_id,0,context.camera.pose())}else{context.characters.enemy_held_contact_point(
            character, clip, usize::from(attack.frame - 1), model_id,
            body.position, heading, context.camera.pose(),
        )}) {
            Ok(point) => point,
            Err(error) => {
                warn!("enemy held contact point: {error}");
                continue;
            }
        };
        let Some((player_entity, player, player_body, player_character)) = context.fighters.iter_mut()
            .find_map(|(entity, fighter, body, character, _, side)|
                side.map(|_| (entity, *fighter, *body,*character)))
        else { continue };
        let Ok(player_heading) = context.player_heading.single() else { continue };
        let Ok(stride) = context.player_stride.single_mut() else { continue };
        let player_action = match context.player_equipment.single_mut() {
            Ok((equipment, _)) => player_held_victim_action_for(
                player_character,&player, &stride, &equipment, &context.grapple,
                &context.characters, &context.items,
            ),
            Err(error) => Err(format!("player equipment unavailable for held contact: {error}")),
        };
        let player_action = context.enemy_grab.pair_for_victim(crate::game::PlayerSlot::FIRST).copied().and_then(|pair| pair.victim_action)
            .map(|action| Ok(i32::from(action.slot))).unwrap_or(player_action);
        let player_action = match player_action {
            Ok(action) => action,
            Err(error) => {
                warn!("enemy held victim action: {error}");
                continue;
            }
        };
        if player.health <= 0 || !enemy_held_combat::can_hit_player(
            context.contacts.get(attacker).expect("held attacker contact owner").source_word(), player_action, point, player_body.source_position,
        ) || context.dev.god_mode {
            continue;
        }
        // 00431370 allocates the impact flash before 00432250 may release
        // Hawk's special items, then 00408be0 and the 40 particles run.
        if let Err(error) = context.items.spawn_impact_flash(0x361, point, context.camera.current) {
            warn!("enemy held impact flash: {error}");
            continue;
        }
        if let Ok((mut equipment, visual)) = context.player_equipment.single_mut() {
            if equipment.has_special_hand(&context.items) {
                match (if let Some(cache)=context.frame_geometry.as_deref(){cache.bound_hands(ActorSlot(0),&context.characters,context.camera.pose())}else{context.characters.player_held_release_points(
                    &visual.clip, visual.frame, context.pre_players.get(PlayerSlot::FIRST).position,
                    context.pre_players.get(PlayerSlot::FIRST).heading, context.camera.pose(),
                )}) {
                    Ok([right, left]) => {
                        if let Err(error) = equipment.release_special_hands(&mut context.items, right, left) {
                            warn!("enemy held special hand release: {error}");
                        }
                    }
                    Err(error) => warn!("enemy held special hand pose: {error}"),
                }
            }
        }
        let broken = fighting_force_pc_core::pc_held_item_actor_contact::breakable_held_model(model_id);
        let (particles, sound) = match context.world_effects.enemy_held_to_player_hit(
            player_character, point, player_heading.index, broken.map(|(_, fragment)| fragment), &mut context.combat,
        ) {
            Ok(effect) => effect,
            Err(error) => {
                warn!("enemy held impact effects: {error}");
                continue;
            }
        };
        context.sounds.push(sound.id as i32, sound.volume as i32, sound.pitch as i32);
        let damage_model = if let Some((after, _)) = broken {
            if let Some(item) = context.items.slots.get_mut(item_slot) {
                item.model_id = after;
            }
            context.sounds.push(0x72, 0xff, 0x1900);
            after
        } else { model_id };
        let outcome = match context.damage.enemy_held_model(
            context.collision.executable(), damage_model, attacker_slot,
            context.fighters.get(attacker).map_or(player.stats, |(_, fighter, _, _, _, _)| fighter.stats),
            player.stats, player.health, player.hit_total,
        ) {
            Ok(outcome) => outcome,
            Err(error) => {
                warn!("enemy held model damage: {error}");
                continue;
            }
        };
        let health = outcome.map_or(player.health as i16, |result| result.health);
        let hit_total = outcome.map_or(player.hit_total, |result| result.hit_total);
        let reaction = match enemy_held_combat::reaction(
            context.collision.executable(), player_body.source_position,
            player_heading.index, body.source_position, health, hit_total,
        ) {
            Ok(reaction) => reaction,
            Err(error) => {
                warn!("enemy held hit reaction: {error}");
                continue;
            }
        };
        let Ok([(_, mut source, _, _, _, _), (_, mut victim, _, _, _, _)]) =
            context.fighters.get_many_mut([attacker, player_entity])
        else { continue };
        victim.health = i32::from(health);
        victim.hit_total = if matches!(reaction, hit_reaction::ReactionClip::FallRear | hit_reaction::ReactionClip::FallFront) {
            0
        } else {
            hit_total
        };
        victim.last_damage_from = Some(attacker_slot);
        victim.attack = None;
        if health > 0 {context.contacts.get_mut(attacker).expect("held attacker contact owner").record_hit(0);}
        if matches!(reaction, hit_reaction::ReactionClip::FallRear | hit_reaction::ReactionClip::FallFront)
            && let Ok((mut equipment, visual)) = context.player_equipment.single_mut()
            && (equipment.right.is_some() || equipment.left.is_some())
        {
            match (if let Some(cache)=context.frame_geometry.as_deref(){cache.bound_hands(ActorSlot(0),&context.characters,context.camera.pose())}else{context.characters.player_held_release_points(
                &visual.clip, visual.frame, context.pre_players.get(PlayerSlot::FIRST).position,
                context.pre_players.get(PlayerSlot::FIRST).heading, context.camera.pose(),
            )}) {
                Ok([right, left]) => {
                    if let Err(error) = equipment.release_hands(&mut context.items, right, left) {
                        warn!("enemy held heavy hand release: {error}");
                    }
                }
                Err(error) => warn!("enemy held heavy hand pose: {error}"),
            }
        }
        if let Ok((mut equipment, _)) = context.player_equipment.single_mut() {
            equipment.interrupt_pickup_and_use();
        }
        if let Ok(mut stride) = context.player_stride.single_mut() {
            stride.moving = false;
            stride.turn_frame = None;
            context.contacts.get_mut(player_entity).expect("held victim contact owner").clear();
            stride.reaction = Some(HitReaction {
                clip: reaction,
                owner_slot: Some(attacker_slot),
                frame: 1,
                entered_tick: context.run.ticks,
            });
        }
        info!("enemy held hit at tick {}: slot={} model={} hp={} reaction={:?} particles={particles}",
            context.run.ticks, attacker_slot, model_id, health, reaction);
    }
}

fn enemy_melee_contact_untouchable(reaction: Option<&EnemyReaction>) -> bool {
    reaction.is_some_and(|reaction| {
        pc_contact::untouchable_slot(reaction.clip.source_slot())
    })
}

fn resolve_contacts(mut context: AttackContext, phase: AttackSide) {
    if phase == AttackSide::Enemy {
        // Finish each actor's authored contacts before advancing to the next
        // source slot. A first hit may change the next joint's eligibility.
        let mut actors = context.fighters.iter().filter(|(_, _, _, _, _, player)| player.is_none())
            .filter_map(|(entity, ..)| context.actor_slots.get(entity).ok().map(|slot| (slot.0, entity)))
            .collect::<Vec<_>>();
        actors.sort_unstable_by_key(|(slot, _)| *slot);
        for (_, entity) in actors {
            let events = context.fighters.get(entity).ok().map_or(0, |(_, fighter, _, character, brain, _)| {
                if fighter.health <= 0 { return 0; }
                let motion = context.motion.for_enemy(*character);
                let (contacts, frame) = if let Some(attack) = fighter.attack {
                    let Some(strike) = attack.suit_strike.and_then(|slot| motion.suit_strikes.get(&slot)) else { return 0; };
                    (&strike.contacts, usize::from(attack.frame))
                } else if let Some(brain) = brain {
                    let contacts = match brain.motion {
                        EnemyMotion::CounterAttack => &motion.suit_counter_contacts,
                        EnemyMotion::CounterGrab => &motion.suit_counter_grab_contacts,
                        EnemyMotion::CounterKick => &motion.suit_counter_kick_contacts,
                        _ => return 0,
                    };
                    (contacts, brain.motion_frame.saturating_sub(1))
                } else { return 0; };
                contacts.iter().filter(|(at, _)| usize::from(*at) == frame)
                    .fold(0u32, |mask, (_, joint)| mask | (1 << (joint - 1)))
            });
            for joint in crate::player_contacts::enemy_ordered_joints(events) {
                resolve_contact_pass(&mut context, phase, Some(joint), Some(entity));
            }
        }
        return;
    }
    //The production player adapter dispatches one explicit actor through
    //player_melee. Keep the enemy shared entry from selecting player rows.
    resolve_player_attacks(context);
}

///00432330 samples cached joints3/2, including the source vertical root.
fn dedicated_hand_release_points(
    characters:&CharacterAssets,character:CharacterId,pose:&SimulationPose,
    body:&Body,heading:u16,camera:super::camera_heading::CameraPose,
)->Result<[[i32;3];2],String> {
    let origin=[body.source_position.x,0,body.source_position.z];
    Ok([characters.simulation_joint_point_fixed(character,pose,3,origin,heading,camera)?,
        characters.simulation_joint_point_fixed(character,pose,2,origin,heading,camera)?])
}

/// Dedicated playback is the query boundary. Optional typed owners let a
/// malformed dedicated actor fail instead of silently becoming generic AI.
pub(crate) type DedicatedNpcActions<'w,'s> = Query<'w,'s,(
    Option<&'static mut crate::source_action_playback::SourceActionPlayback>,
    Option<&'static mut crate::vulkan_runtime::VulkanRuntime>,
    Option<&'static mut crate::jet_ground_movement::JetActionState>,
    Option<&'static mut scripted_movement_owner::ScriptedActorPlayback>,
),(With<Enemy>,Or<(With<crate::source_action_playback::SourceActionPlayback>,With<scripted_movement_owner::ScriptedActorPlayback>)>)>;
pub(crate) type DedicatedNpcPlanning<'w,'s> = Query<'w,'s,(
    Option<&'static mut crate::vulkan_planning::VulkanPlanningState>,
    Option<&'static mut crate::jet_ground_movement::JetMovementState>,
    Option<&'static mut ComboState>,
),With<Enemy>>;

pub(crate) fn owned_npc_character(actors:&DedicatedNpcActions<'_,'_>,target:Entity)->Result<Option<CharacterId>,String>{
    let Ok((playback,vulkan,jet,scripted))=actors.get(target)else{return Ok(None)};
    if let Some(scripted)=scripted{if playback.is_some(){return Err("NPC has two playback owners".into())}return scripted.character().map(Some)}
    let playback=playback.ok_or("owned NPC lacks playback")?;
    dedicated_npc_character(playback.source_identity(),vulkan.is_some(),jet.is_some()).map(Some)
}
pub(crate) fn owned_npc_action(actors:&DedicatedNpcActions<'_,'_>,target:Entity)->Result<Option<(i32,i32)>,String>{
    let Ok((playback,_,_,scripted))=actors.get(target)else{return Ok(None)};
    if let Some(scripted)=scripted{if playback.is_some(){return Err("NPC has two playback owners".into())}return Ok(Some((scripted.action(),scripted.next_frame())))}
    let playback=playback.ok_or("owned NPC lacks playback")?;Ok(Some((playback.action(),playback.next_frame())))
}

fn dedicated_npc_character(identity:(i16,i32),vulkan:bool,jet:bool)->Result<CharacterId,String>{
    match (identity,vulkan,jet) {
        ((50,21),true,false)=>Ok(CharacterId::Vulkan),
        ((48,20),false,true)=>Ok(CharacterId::Jet),
        _=>Err("dedicated incoming hit has mismatched actor/stage/counter ownership".into()),
    }
}

fn dedicated_npc_effective_action(
    actors:&DedicatedNpcActions<'_,'_>,planning:&DedicatedNpcPlanning<'_,'_>,target:Entity,characters:&CharacterAssets,
)->Result<Option<i32>,String>{
    let Ok((playback,vulkan,jet,scripted))=actors.get(target) else{return Ok(None)};
    if let Some(scripted)=scripted{
        if playback.is_some(){return Err("NPC has two playback owners".into())}
        let [default,approach]=pc_actor_spawn::default_action_slots(characters.executable(),scripted.source_identity().0)?;
        return Ok(Some(fighting_force_pc_core::pc_enemy_attack::effective_slot(scripted.action(),default,approach)))
    }
    let playback=playback.ok_or("owned NPC lacks playback")?;
    let character=dedicated_npc_character(playback.source_identity(),vulkan.is_some(),jet.is_some())?;
    let (vulkan,jet,_)=planning.get(target).map_err(|_|"dedicated incoming hit has no planning owner")?;
    let (default,approach)=match(character,vulkan,jet){
        (CharacterId::Vulkan,Some(p),None)=>(p.default_action,p.approach_action),
        (CharacterId::Jet,None,Some(p))=>(p.default_action,p.approach_action),
        _=>return Err("dedicated incoming hit has mismatched planning owner".into()),
    };
    Ok(Some(fighting_force_pc_core::pc_enemy_attack::effective_slot(playback.action(),default,approach)))
}

fn set_dedicated_npc_recovery(
    actors:&DedicatedNpcActions<'_,'_>,planning:&mut DedicatedNpcPlanning<'_,'_>,target:Entity,tick:i32,
)->Result<bool,String>{
    let Ok((playback,vulkan,jet,scripted))=actors.get(target) else{return Ok(false)};
    if scripted.is_some(){
        let (_,_,combo)=planning.get_mut(target).map_err(|_|"scripted recovery lacks combat owner")?;
        combo.ok_or("scripted recovery lacks canonical ComboState")?.ready_at=u64::try_from(tick).map_err(|_|"negative scripted recovery deadline")?;
        return Ok(true)
    }
    let playback=playback.ok_or("owned NPC lacks playback")?;
    let character=dedicated_npc_character(playback.source_identity(),vulkan.is_some(),jet.is_some())?;
    let (vulkan,jet,_)=planning.get_mut(target).map_err(|_|"dedicated incoming hit has no planning owner")?;
    match(character,vulkan,jet){
        (CharacterId::Vulkan,Some(mut p),None)=>p.next_attack_at=tick,
        (CharacterId::Jet,None,Some(mut p))=>p.next_attack_at=tick,
        _=>return Err("dedicated incoming hit has mismatched recovery owner".into()),
    }
    Ok(true)
}

pub(crate) fn select_dedicated_npc_action(
    actors:&mut DedicatedNpcActions<'_,'_>,
    target:Entity,slot:i32,characters:&CharacterAssets,commands:&mut Commands,contacts:&mut ActorContactHistory,
) -> Result<bool,String> {
    let Ok((playback,vulkan,jet,scripted))=actors.get_mut(target) else {return Ok(false)};
    if let Some(mut scripted)=scripted{
        if playback.is_some(){return Err("NPC has two playback owners".into())}
        let accepted=scripted.select_source_action(characters,contacts,u16::try_from(slot).map_err(|_|"invalid scripted incoming action")?)?;
        if accepted{commands.entity(target).remove::<(EnemyReaction,EnemyStartupAction,GuardHit)>();}
        return Ok(true)
    }
    let mut playback=playback.ok_or("owned NPC lacks playback")?;
    let character=dedicated_npc_character(playback.source_identity(),vulkan.is_some(),jet.is_some())?;
    let slot=u16::try_from(slot).map_err(|_|"invalid dedicated incoming-hit action")?;
    let accepted=match character {
        CharacterId::Vulkan=>vulkan.unwrap().select_action(characters,&mut playback,contacts,slot)?,
        CharacterId::Jet=>jet.unwrap().select_action(characters,&mut playback,contacts,slot)?,
        _=>unreachable!(),
    };
    if accepted {commands.entity(target).remove::<(EnemyReaction,EnemyStartupAction,GuardHit)>();}
    //True means handled by a dedicated owner, not selection acceptance. A
    //blocked119 must NOT fall through into the ordinary reaction owner.
    Ok(true)
}

///00439a60 requires both EA/EB bindings for the low-health dizzy pair.
/// Vulkan lacks those bindings; the source then selects ordinary85/98,
/// rather than inventing a replacement animation for an unbound dizzy slot.
fn dedicated_unarmed_reaction(
    characters:&CharacterAssets,character:CharacterId,position:Vec2,heading:u16,
    attacker:Vec2,health:i16,hit_total:i16,force_fall:bool,
) -> EnemyReactionClip {
    if force_fall {return enemy_reaction::death_fall(position,heading,attacker);}
    let selected=enemy_reaction::choose_unarmed(position,heading,attacker,health,hit_total);
    match selected {
        EnemyReactionClip::DizzyHitFront|EnemyReactionClip::DizzyHitBack
            if characters.bound_action_clip(character,0xea).is_none()
                || characters.bound_action_clip(character,0xeb).is_none()=> {
                if hit_reaction::relative_attack_bearing(position,heading,attacker)<0 {
                    EnemyReactionClip::HitRear
                } else {EnemyReactionClip::HitFront}
            }
        _=>selected,
    }
}

fn resolve_contact_pass(context: &mut AttackContext, phase: AttackSide, selected_joint: Option<u8>, selected_attacker: Option<Entity>) {
    resolve_contact_pass_events(context,phase,selected_joint,selected_attacker,None);
}
fn resolve_contact_pass_events(context: &mut AttackContext, phase: AttackSide, selected_joint: Option<u8>, selected_attacker: Option<Entity>, retained_contact:Option<(u16,i32)>) {
    let retained_events=retained_contact.map(|(events,_)|events);
    let AttackContext {
        frame_geometry,
        lives,
        contacts,
        commands,
        dev,
        actor_slots,
        fighters,
        props,
        stage,
        collision,
        items,
        sounds,
        run,
        sequence_objects,
        target_selection,
        motion,
        team_policy:_,
        secondary_motion,
        damage,
        combat,
        world_effects,
        characters,
        camera,
        pre_players,
        player_heading,
        player_stride,
        player_equipment,
        grapple,
        enemy_grab,
        enemy_equipment,
        drops,
        enemy_reactions,
        npc_receivers,
        dedicated_actions,
        dedicated_planning,
        enemy_poses,
    } = context;
    let player_owner = if phase == AttackSide::Player {
        let Some(owner) = selected_attacker.and_then(|entity| actor_slots.get(entity).ok())
            .and_then(|slot| PlayerSlot::new(slot.0).ok()) else { return; };
        owner
    } else { PlayerSlot::FIRST };
    let target_selection = target_selection.get_mut(player_owner);
    let pre_player = pre_players.get(player_owner);
    let mut collision = collision;
    let mut items = items;
    let mut sounds = sounds;
    let mut run = run;
    let mut combat = combat;
    let mut world_effects = world_effects;

    // 00439a60 checks a stage object before scanning actors. Bit 15 prevents
    // another object contact in this attack, leaving actor-slot bits separate.
    let mut object_blocked_attackers = Vec::new();
    if phase == AttackSide::Player {
        for (attacker_entity, mut fighter, _, attacker_character, _, side) in fighters.iter_mut() {
            if selected_attacker.is_some_and(|selected| selected != attacker_entity) { continue; }
            if side.is_none() {
                continue;
            }
            let Ok(attacker_slot)=actor_slots.get(attacker_entity)else{continue};
            let player_motion=match crate::player_motion::motion_for_player(&**motion,secondary_motion.as_deref(),
                &stage.stage_id,player_owner,*attacker_slot,*attacker_character) {
                Ok(profile)=>profile,Err(error)=>{error!("player contact motion owner: {error:?}");continue;}
            };
            let Some(attack) = fighter.attack else {
                continue;
            };
            let Some(joint) = retained_events.and(selected_joint).or_else(||player_contact_joint(player_motion, attack, selected_joint)) else {
                continue;
            };
            if contacts.get(attacker_entity).expect("actor contact owner").attack_object_contacted() {
                continue;
            }
            let Ok(hit_point) = (player_melee::sample_contact_point(
                attacker_entity, *actor_slots.get(attacker_entity).expect("contact attacker slot"),*attacker_character,
                attack.clip.name(player_motion), attack.frame.saturating_sub(1) as usize, joint,
                &characters, frame_geometry.as_deref(), pre_player, camera.pose(),
            )) else {
                continue;
            };
            let point = Vec2::new(
                hit_point[0] as f32 / 65536.0 / 256.0,
                hit_point[2] as f32 / 65536.0 / 256.0,
            );
            let hit={
                let rows=sequence_objects.as_deref_mut().map(|s|s.ordered_rows_mut()).unwrap_or(&mut[]);
                let mut history=contacts.get_mut(attacker_entity).expect("actor contact owner");
                canonical_scene_melee::scan(hit_point,&mut history,&collision,&run,rows,props.iter().map(|(_,p)|p))
                    .expect("source391C0 canonical melee scan")
            };
            let Some(hit)=hit else{continue};
            if let Some(side)=hit.oriented_side{run.last_object_contact_side=side;}
            let code=i8::try_from(hit.collision_code).expect("source melee callback code");
            let prop_entity=hit.object_index.and_then(|order|props.iter().find(|(_,p)|p.collision_order==order).map(|(e,_)|e));
            if prop_entity.is_none(){
                if matches!(code,0|2|3){continue;}
                let slot=collision.linked_scene_slot(hit.record_index).expect("source melee scene link");
                let sequence=sequence_objects.as_deref_mut().expect("canonical melee scene owner");
                let result=native_map_contact::dispatch_scene_rows(code,sequence.ordered_rows_mut(),slot,hit.record_index,&mut collision,
                    [hit_point[0],hit_point[1],hit_point[2],0],actor_slots.get(attacker_entity).expect("melee actor slot").0,
                    FixedPoint::from_world(pre_player.position),pre_player.heading,
                    breakable_panel_response::Services{exe:characters.executable(),camera:camera.current,run:&mut run,items:&mut items,
                        effects:&mut world_effects,combat:&mut combat,sounds:&mut sounds}).expect("source canonical scene melee response");
                if result!=0{object_blocked_attackers.push(attacker_entity);}
                continue;
            }
            if let Some(entity)=prop_entity {
                let (_,mut prop)=props.get_mut(entity).expect("selected canonical Prop exists");
                let mut response_blocks_actor = matches!(code,1 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 16 | 17 | 18 | 19 | 20 | 21 | 22);
                match code {
                    12 => {
                        vehicle_body_response::hit(&mut prop,[hit_point[0],hit_point[1],hit_point[2],0],
                            Some((pre_player.heading as i16,&mut fighter.bonus_tokens)),breakable_panel_response::Services{
                                exe:collision.executable(),camera:camera.current,run:&mut run,
                                items:&mut items,effects:&mut world_effects,combat:&mut combat,sounds:&mut sounds,
                            }).expect("source stopped vehicle body response12");
                    }
                    1 => {
                        native_map_contact::hit_firebox_physical(&mut prop,hit_point,
                            Some(&mut fighter.bonus_tokens),breakable_panel_response::Services{
                                exe:collision.executable(),camera:camera.current,run:&mut run,
                                items:&mut items,effects:&mut world_effects,combat:&mut combat,sounds:&mut sounds,
                            }).expect("source firebox response1");
                    }
                    16 => {
                        native_map_contact::hit_metal_panel_physical(&mut prop,hit_point,
                            Some(&mut fighter.bonus_tokens),breakable_panel_response::Services{
                                exe:collision.executable(),camera:camera.current,run:&mut run,
                                items:&mut items,effects:&mut world_effects,combat:&mut combat,sounds:&mut sounds,
                            }).expect("source metal panel response16");
                    }
                    20 => {
                        let hits = (prop.health - 1) as i16;
                        wall_gate_damage::hit(&mut prop, hits, hit_point,
                            Some(&mut fighter.bonus_tokens), &mut run, collision.executable(),
                            camera.current, &mut items, &mut world_effects, &mut combat, &mut sounds)
                            .expect("source wall gate response20");
                    }
                    8 => {
                        bottle_dispenser::hit(prop.source_position,hit_point,false,camera.current,
                            &mut items,&mut world_effects,&mut combat,&mut sounds)
                            .expect("source token dispenser response");
                    }
                    code @ (18 | 19) => {
                        native_map_contact::hit_furniture_physical(code,&mut prop,
                            [hit_point[0],hit_point[1],hit_point[2],0],Some((pre_player.heading as i16,&mut fighter.bonus_tokens)),
                            breakable_panel_response::Services{exe:collision.executable(),camera:camera.current,run:&mut run,
                                items:&mut items,effects:&mut world_effects,combat:&mut combat,sounds:&mut sounds})
                            .expect("source furniture response18/19");
                    }
                    17 => {
                        let handled = vending_damage::hit(&mut prop, hit_point, pre_player.heading as i16,
                            false, &mut fighter.bonus_tokens, collision.executable(), camera.current,
                            &mut items, &mut world_effects, &mut combat, &mut sounds)
                            .expect("source vending machine hit");
                        if !handled { warn!("untranslated code17 fixture model {}", prop.model_id); }
                    }
                    5 => {
                        let definition=stage.props.iter().find(|source|source.collision_order==prop.collision_order)
                            .and_then(|source|source.fixture.as_ref()).expect("source fixture profile loaded");
                        let hits_minus_one=(prop.health-1) as i16;
                        fixture_damage::apply_to_prop(&mut prop,hits_minus_one,hit_point,
                            Some(&mut fighter.bonus_tokens),&mut run,definition,&mut collision,
                            camera.current,&mut items,&mut world_effects,&mut combat,&mut sounds)
                            .expect("verified fixture callback");
                        info!("PC fixture contact MPD {:#x}: model={} hp={} code={}",
                            prop.source_mpd_offset,prop.model_id,prop.health,prop.collision_code);
                    }
                    // 0041a590 binds code 3 to 0043c5b0: no object effects.
                    3 => {}
                    11 => {
                        use fighting_force_pc_core::pc_vehicle_shell_hit::{ShellCollision,ShellObject,ShellWorld};
                        let selected_side = prop.attack_shape.oriented_contact_side(collision.executable(),hit_point,prop.source_heading)
                            .expect("verified vehicle collision side");
                        let mut source_collision = ShellCollision { hits_minus_one: (prop.health - 1) as i16 };
                        let mut object = {
                            let shell = prop.shell.as_ref().expect("source vehicle linked row initialized");
                            ShellObject { model: prop.model_id,position: [prop.source_position.x,prop.bounce_y_fixed,prop.source_position.z],
                                heading: prop.source_heading,pitch_target: shell.pitch_target,roll_target: shell.roll_target,
                                following_model: shell.following.model,part_anchor: [shell.following.position[0],shell.following.position[2]] }
                        };
                        let mut world = ShellWorld { contact_side: selected_side.unwrap_or(run.last_object_contact_side),
                            loop_sound_handle: prop.shell.as_ref().unwrap().loop_sound_handle };
                        let mut contact = [hit_point[0],hit_point[1],hit_point[2],0];
                        let outcome = vehicle_shell_damage::apply(&mut source_collision,&mut object,&mut contact,
                            Some((&mut fighter.bonus_tokens,pre_player.heading as i16)),&mut world,
                            collision.executable(),camera.current,&mut items,&mut world_effects,&mut combat,&mut sounds)
                            .expect("verified vehicle shell hit");
                        prop.model_id = object.model; prop.health = i32::from(source_collision.hits_minus_one) + 1;
                        let shell = prop.shell.as_mut().unwrap();
                        shell.pitch_target = object.pitch_target; shell.roll_target = object.roll_target;
                        shell.following.model = object.following_model; shell.loop_sound_handle = world.loop_sound_handle;
                        run.last_object_contact_side = world.contact_side;
                        info!("PC vehicle shell MPD {:#x}: model={:#x} hp={} side={} outcome={outcome:?}",
                            prop.source_mpd_offset,prop.model_id,prop.health,world.contact_side);
                    }
                    9 => {
                        use fighting_force_pc_core::pc_breakable_prop::{PropCollision, PropObject, PropWorld};
                        let special=sequence_objects.as_ref().is_some_and(|objects|objects.is_retained_truck(prop.source_mpd_offset));
                        let mut following=if prop.model_id==0x310{
                            let slot=collision.linked_scene_slot(hit.record_index).expect("unarmed310 actual linked scene slot");
                            Some(sequence_objects.as_deref_mut().expect("unarmed310 actual ordered scene owner")
                                .model310_following_model(slot,prop.source_mpd_offset).expect("unarmed310 actual child provenance"))
                        }else{None};
                        let mut source_collision = PropCollision {
                            hits_minus_one: (prop.health - 1) as i16,
                            collision_code: i16::from(prop.collision_code),
                        };
                        let mut object = PropObject {
                            model: prop.model_id,
                            position: [prop.source_position.x, prop.bounce_y_fixed, prop.source_position.z],
                            flags_16: prop.impact_ticks, timer_1a: prop.smoke_ticks,
                            following_model: following.as_deref().copied().unwrap_or(0x37),
                        };
                        let mut world = PropWorld {
                            effect_flag: run.prop_effect_frames, shake: run.prop_shake,
                            special_active: u8::from(run.scripted_sequence.state.script_locked),
                            is_special_object: special,
                        };
                        let outcome = prop_damage::apply(&mut source_collision, &mut object,
                            hit_point, Some((&mut fighter.bonus_tokens, pre_player.heading as i16)),
                            &mut world, collision.executable(), camera.current, &mut items,
                            &mut world_effects, &mut combat, &mut sounds)
                            .expect("verified breakable-prop response");
                        if let Some(owner)=following.as_deref_mut(){*owner=object.following_model;}
                        prop.model_id = object.model;
                        prop.collision_code = source_collision.collision_code as i8;
                        prop.health = i32::from(source_collision.hits_minus_one) + 1;
                        prop.impact_ticks = object.flags_16;
                        prop.smoke_ticks = object.timer_1a;
                        run.prop_effect_frames = world.effect_flag;
                        run.prop_shake = world.shake;
                        if world.is_special_object {run.scripted_sequence.state.script_locked=world.special_active!=0;}
                        info!("PC breakable prop MPD {:#x}: model={:#x} hp={} collision={} outcome={outcome:?}",
                            prop.source_mpd_offset, prop.model_id, prop.health, prop.collision_code);
                    }
                    7 => {
                        let mut bounds = prop.attack_shape.window_bounds(prop.collision_code)
                            .expect("source window rectangle validated");
                        let mut object = fighting_force_pc_core::pc_window_break::WindowObject {
                            model: prop.model_id, x: prop.source_position.x, z: prop.source_position.z,
                        };
                        world_effects.window_hit(&mut bounds, &mut object,
                            Some(&mut fighter.bonus_tokens), &mut run.prop_shake, &mut combat, &mut sounds)
                            .expect("source window contact effects");
                        prop.model_id = object.model;
                        prop.collision_code = bounds.collision_code as i8;
                        info!("PC window broken at MPD {:#x}; model={:#x} code={}",
                            prop.source_mpd_offset, prop.model_id, prop.collision_code);
                    }
                    6 => {
                        let box_position = [prop.source_position.x, prop.bounce_y_fixed, prop.source_position.z];
                        let mut metal = MetalBox {
                            hits_minus_one: (prop.health - 1) as i16,
                            collision_code: i16::from(prop.collision_code),
                            model_id: prop.model_id,
                            x: box_position[0],
                            y: box_position[1],
                            z: box_position[2],
                            object_flags_16: prop.impact_ticks,
                        };
                        let mut events = Vec::new();
                        pc_breakable_box::hit(
                            &mut metal, hit_point, Some(&mut fighter.bonus_tokens),
                            pre_player.heading as i16, &[0; 9], &mut events,
                        );
                        let impact = events.iter().find_map(|event| match event {
                            BoxEvent::Impact(model, x, y, z) => Some((*model, [*x, *y, *z])),
                            _ => None,
                        }).expect("PC metal-box callback always requests an impact");
                        items.spawn_impact_flash(impact.0, impact.1, camera.current)
                            .unwrap_or_else(|error| panic!("PC metal-box impact: {error}"));
                        let pickup_model = world_effects.metal_box_events(
                            collision.executable(), &mut events, &mut combat, &mut sounds,
                            box_position,
                        ).unwrap_or_else(|error| panic!("PC metal-box effects: {error}"));
                        if let Some(model) = pickup_model {
                            items.spawn_corpse_drop(model, prop.source_position, 0)
                                .unwrap_or_else(|error| panic!("PC metal-box pickup: {error}"));
                        }
                        prop.model_id = metal.model_id;
                        prop.collision_code = metal.collision_code as i8;
                        prop.health = i32::from(metal.hits_minus_one) + 1;
                        prop.impact_ticks = metal.object_flags_16;
                        info!(
                            "PC metal-box contact {:?} at {:?}: model={:#x} hp={} pickup={pickup_model:?}",
                            prop.kind, point, prop.model_id, prop.health,
                        );
                    }
                    21 => {
                        explosive_prop_damage::apply_to_prop(&mut prop,[hit_point[0],hit_point[1],hit_point[2],0],
                            Some((&mut fighter.bonus_tokens,pre_player.heading as i16)),&mut run,collision.executable(),camera.current,
                            &mut items,&mut world_effects,&mut combat,&mut sounds).expect("shared explosive prop contact");
                    }
                    22 => {
                        let rows=sequence_objects.as_deref_mut().expect("security-door actual ordered scene owner");
                        security_door_response::hit(&mut prop,hit_point,Some(&mut fighter.bonus_tokens),rows.ordered_rows_mut(),
                            breakable_panel_response::Services{exe:collision.executable(),camera:camera.current,run:&mut run,
                                items:&mut items,effects:&mut world_effects,combat:&mut combat,sounds:&mut sounds})
                            .expect("source security-door response22");
                    }
                    14 => {
                        let armed = if sequence_objects.is_some(){run.scripted_sequence.state.stage_phase==1}
                            else {run.section == StageSection::GateArmed};
                        let prop = &mut *prop;
                        let motion = prop.gate_motion.as_mut().expect("code-14 gate has source motion");
                        let outcome = apply_stage11_gate_contact(
                            &mut prop.model_id, &mut prop.health,
                            &mut prop.collision_code, motion, armed,
                        );
                        if let Err(error) = route_gate_events(
                            &outcome.events, hit_point, camera.current,
                            &mut items, &mut sounds,
                        ) {
                            error!("PC gate event: {error}");
                        }
                        if outcome.events.contains(&GateEvent::AttackerHit) {
                            fighter.bonus_tokens = fighter.bonus_tokens.wrapping_add(1);
                        }
                        if outcome.opened {
                            run.section = StageSection::GateOpened;
                            if sequence_objects.is_some(){run.scripted_sequence.state.script_locked=false;}
                        }
                        info!("PC gate contact at {:?}: {:?}", point, outcome);
                    }
                    15 => {
                        let stage_phase = if sequence_objects.is_some() {
                            run.scripted_sequence.state.stage_phase
                        } else { run.source_stage_state() };
                        let result = native_map_contact::panel_contact(
                            &mut prop,
                            stage_phase,
                            hit_point,
                            Some(&mut fighter.bonus_tokens),
                            &mut run,
                            collision.executable(),
                            camera.current,
                            &mut items,
                            &mut world_effects,
                            &mut combat,
                            &mut sounds,
                        )
                        .expect("PC code-15 panel contact");
                        response_blocks_actor = result != 0;
                    }
                    10 => {
                        let prop = &mut *prop;
                        let stage_state = stage.stage_id.campaign_index()
                            .expect("active game stage must have a PC campaign index") as i32;
                        let (outcome, pickup_slot) = prop.contact_car(
                            hit_point, 0, pre_player.heading as i16, camera.current,
                            stage_state, collision.executable(), &mut items,
                            &mut world_effects, &mut combat, &mut sounds,
                        ).unwrap_or_else(|error| panic!("PC car body contact failed: {error}"));
                        if matches!(outcome, CarBodyHit::Transition { phase: CarBodyPhase::Open }) {
                            fighter.bonus_tokens = fighter.bonus_tokens.wrapping_add(1);
                        }
                        if let Some(slot) = pickup_slot {
                            info!(
                                "PC car breakout at MPD {:#x}: model {:#x}, pickup slot {slot}",
                                prop.source_mpd_offset, prop.model_id,
                            );
                        }
                        info!("PC car-body contact at {:?}: {:?}", point, outcome);
                    }
                    13 => {
                        let object_position = [prop.source_position.x, 0, prop.source_position.z];
                        let response = prop.contact_jeep(JeepContact {
                            point: hit_point,
                            object_position,
                            hit_word: 0, // 00439a60 writes the fourth contact word.
                            attacker_heading: Some(pre_player.heading as i16),
                        }).unwrap_or_else(|error| panic!("PC melee jeep contact failed: {error}"));
                        if let JeepResponse::Impact(impact) = response {
                            if let Err(error) = items.spawn_impact_flash(
                                impact.model_id, impact.point, camera.current,
                            ) {
                                error!("PC jeep melee flash: {error}");
                            }
                            if let Err(error) = world_effects.body_debris(
                                impact.point, impact.debris_heading, &mut combat,
                            ) {
                                error!("PC jeep melee debris: {error}");
                            }
                            sounds.push(impact.sound.id, impact.sound.volume, impact.sound.pitch);
                        }
                        info!("PC jeep melee contact at {:?}: {:?}", point, response);
                    }
                    code => warn!(
                        "stage object code {code} contact selected at {:?}; response pending",
                        point
                    ),
                }
                if response_blocks_actor { object_blocked_attackers.push(attacker_entity); }

            }
        }
    }
    // Gather hit intents before mutating targets. Both sides use the ADT
    // contact event's posed joint, transformed into world coordinates.
    let mut hits = Vec::new();
    let camera_pose = camera.pose();
    let paired_action_blocks = enemy_grab.pair_for_victim(crate::game::PlayerSlot::FIRST).copied().and_then(|pair| pair.victim_action)
        .is_some_and(|action| enemy_held_combat::unavailable_action(i32::from(action.slot)));
    let player_blocks_enemy_contact = phase == AttackSide::Enemy
        && (fighters.iter().any(|(_, fighter, _, _, _, side)| side.is_some()
            && fighter.attack.is_some_and(|attack| attack.kind == AttackKind::Special))
            || paired_action_blocks || player_stride.single_mut().is_ok_and(|stride| {
            stride
                .reaction
                .is_some_and(|reaction| reaction.clip.blocks_enemy_contact())
        }));
    // 00439a60 scans the fixed PC actor array from slot 0 through 7 and
    // returns after the first eligible contact. Bevy query order changes
    // when a reaction moves an actor to another archetype.
    let mut actors = fighters.iter().filter_map(|(entity, _, _, _, _, _)| {
        actor_slots.get(entity).ok().map(|slot| (slot.0, entity))
    }).collect::<Vec<_>>();
    actors.sort_unstable_by_key(|(slot, _)| *slot);
    for &(_, attacker_entity) in &actors {
        if selected_attacker.is_some_and(|selected| selected != attacker_entity) { continue; }
        if object_blocked_attackers.contains(&attacker_entity) { continue; }
        let Ok((_, fighter, body, character, brain, side)) = fighters.get(attacker_entity) else {
            continue;
        };
        if fighter.health <= 0 && !(side.is_some() && phase==AttackSide::Player
            && lives.get(player_owner).first_final_callback_at(run.ticks+1)) {
            continue;
        }
        if side.is_some() != (phase == AttackSide::Player) {
            continue;
        }
        let enemy_motion = if side.is_some(){
            let Ok(slot)=actor_slots.get(attacker_entity)else{continue};
            match crate::player_motion::motion_for_player(&**motion,secondary_motion.as_deref(),&stage.stage_id,player_owner,*slot,*character){
                Ok(selected)=>selected,Err(error)=>{error!("contact event player bank: {error:?}");continue;}
            }
        }else{motion.for_enemy(*character)};
        let (clip, frame_index, joint, action) = if let Some(attack) = fighter.attack {
            // Each ADT contact event is a separate PC 0043a720 call. A suit
            // can land another hit later in the same clip (PUNCH6 does this).
            if attack.frame == 0 && !(side.is_some()&&retained_events.is_some()) {
                continue;
            }
            let Some(joint) = (if side.is_some() {
                retained_events.and(selected_joint).or_else(||player_contact_joint(enemy_motion, attack, selected_joint))
            } else {
                attack
                    .suit_strike
                    .and_then(|slot| enemy_motion.suit_strikes.get(&slot))
                    .and_then(|strike| {
                        crate::player_contacts::contact_at(&strike.contacts, attack.frame, selected_joint)
                    })
            }) else {
                continue;
            };
            let action = if side.is_some() {
                match attack.kind {
                    AttackKind::Punch => HitAction::PlayerPunch(match attack.clip.name(enemy_motion) {
                        "PUNCH2" => 1,
                        "PUNCH3" => 2,
                        _ => 0,
                    }),
                    AttackKind::Kick => HitAction::PlayerKick,
                    AttackKind::Special => HitAction::PlayerSpecial,
                    AttackKind::Backfist => HitAction::PlayerBackfist(u8::from(attack.clip.name(enemy_motion) == "BFIST2")),
                    AttackKind::Grab => HitAction::PlayerGrab,
                }
            } else if let Some(slot) = attack.suit_strike {
                HitAction::SuitStrike(slot)
            } else {
                continue;
            };
            (attack.clip.name(enemy_motion), usize::from(attack.frame.saturating_sub(1)), joint, action)
        } else if let Some(brain) = brain.filter(|brain| matches!(brain.motion, EnemyMotion::CounterAttack | EnemyMotion::CounterGrab | EnemyMotion::CounterKick))
        {
            let (clip, contacts, action) = if brain.motion == EnemyMotion::CounterKick {
                ("ATTACK3", &enemy_motion.suit_counter_kick_contacts, HitAction::SuitStrike(0xe8))
            } else if brain.motion == EnemyMotion::CounterGrab {
                ("ATTACK2", &enemy_motion.suit_counter_grab_contacts, HitAction::SuitStrike(0xe7))
            } else {
                ("ATTACK1", &enemy_motion.suit_counter_contacts, HitAction::SuitCounter)
            };
            let Some(event_frame) = brain.motion_frame.checked_sub(1).and_then(|frame| u16::try_from(frame).ok()) else { continue; };
            let Some(joint) = crate::player_contacts::contact_at(contacts, event_frame, selected_joint) else { continue; };
            let Some(frame_index) = usize::from(event_frame).checked_sub(1) else { continue; };
            (clip, frame_index, joint, action)
        } else {
            continue;
        };
        let fixed_point = if let Some(cache)=frame_geometry.as_deref(){match cache.view(attacker_entity,*actor_slots.get(attacker_entity).expect("contact attacker slot")).joint(&characters,joint,camera_pose){Ok(point)=>point,Err(error)=>{warn!("source frame contact joint: {error}");continue}}}else if side.is_some() {
            match player_melee::sample_contact_point(attacker_entity,*actor_slots.get(attacker_entity).expect("contact attacker slot"),
                *character,clip,frame_index,joint,&characters,None,pre_player,camera_pose) {
                Ok(point) => {
                    info!(
                        "player {:?} contact joint {} at {:?} frame {}",
                        action,
                        joint,
                        point,
                        frame_index + 1
                    );
                    point
                }
                Err(error) => {
                    warn!("cannot resolve selected player attack joint: {error}");
                    continue;
                }
            }
        } else {
            let Some(brain) = brain else { continue };
            match characters.enemy_attack_point_fixed(
                *character,
                clip,
                frame_index,
                joint,
                body.position,
                brain.heading_index,
                camera_pose,
            ) {
                Ok(point) => {
                    debug!(
                        "suit {:?} {:?} contact frame {} joint {} point {:?} actor {:?}",
                        attacker_entity,
                        action,
                        frame_index + 1,
                        joint,
                        point,
                        body.position
                    );
                    point
                }
                Err(error) => {
                    warn!("cannot resolve suit attack joint: {error}");
                    continue;
                }
            }
        };
        let attack_point = Vec2::new(
            fixed_point[0] as f32 / 65536.0 / 256.0,
            fixed_point[2] as f32 / 65536.0 / 256.0,
        );
        for &(target_slot, target_entity) in &actors {
            let Ok((_, target, target_body, target_character, _, target_side)) =
                fighters.get(target_entity) else { continue };
            if attacker_entity == target_entity
                || side.is_some() == target_side.is_some()
                || target.health <= 0
                || drops.get(target_entity).is_ok_and(|drop| drop.phase == DropPhase::Falling)
                || dedicated_actions.get(target_entity).map_or_else(
                    |_| enemy_melee_contact_untouchable(enemy_reactions.get(target_entity).ok().and_then(|(r,..)|r)),
                    |(playback,_,_,scripted)| {let action=scripted.map(|p|p.action()).or_else(||playback.map(|p|p.action())).expect("owned NPC playback");pc_contact::untouchable_slot(action)||matches!(action,0xcd|0xcb)})
                || *target_character == CharacterId::Vehicle
                || (target_side.is_some() && player_blocks_enemy_contact)
                || (side.is_some() && contacts.get(attacker_entity).expect("actor contact owner").has_hit(target_slot))
            {
                continue;
            }
            let distance = enemy_steering::approximate_distance(attack_point, target_body.position);
            let hit = distance <= (target_body.separation_radius * 256.0).round() as i32;
            if side.is_none() {
                debug!(
                    "suit {:?} {:?} target {:?} position {:?} contact distance {} radius {} hit {}",
                    attacker_entity,
                    action,
                    target_entity,
                    target_body.position,
                    distance,
                    (target_body.separation_radius * 256.0).round() as i32,
                    hit
                );
            }
            if hit {
                hits.push((attacker_entity, target_entity, action, fixed_point, joint));
                break;
            }
        }
    }
    for (attacker, target, action, fixed_point, joint) in hits {
        let Ok(
            [
                (_, mut source, source_body, source_character, source_brain, _),
                (_, mut victim, mut victim_body, target_character, victim_brain, victim_side),
            ],
        ) = fighters.get_many_mut([attacker, target])
        else {
            continue;
        };
        // PC 0042b060 resolves each attacker callback immediately. A lethal
        // hit changes Hawk to FALL1/2, so the next callback cannot select him.
        // Our intents were gathered before any damage and must be checked
        // again before the later intent can produce damage or effects.
        if victim.health <= 0 {
            continue;
        }
        // Developer invincibility bypasses both damage and the hit reaction,
        // so repeated enemy contacts cannot prevent movement during a route.
        if dev.god_mode && victim_side.is_some() {
            continue;
        }
        let dedicated_action = match dedicated_npc_effective_action(dedicated_actions,dedicated_planning,target,characters) {
            Ok(action)=>action,
            Err(error)=>{error!("dedicated incoming action: {error}");continue;},
        };
        let victim_contact_actions=if victim_brain.is_some_and(|brain|brain.kind.uses_suit_rules()){
            let raw=owned_npc_action(dedicated_actions,target).expect("validated NPC action owner")
                .map(|(raw,_)|raw).unwrap_or_else(||{
                    let(reaction,startup,pending,_)=enemy_reactions.get(target).expect("ordinary contact action owner");
                    npc_action_state::action_slot(victim_brain.unwrap(),reaction,startup,Some(pending))
                });
            let effective=if let Some(effective)=dedicated_action{effective}else{
                let[default,approach]=match pc_actor_spawn::default_action_slots(characters.executable(),victim_brain.unwrap().source_type){
                    Ok(actions)=>actions,Err(error)=>{error!("legacy contact action aliases: {error}");continue;}
                };
                fighting_force_pc_core::pc_enemy_attack::effective_slot(raw,default,approach)
            };
            Some((raw,effective))
        }else{None};
        let response=if matches!(action,HitAction::PlayerPunch(_)|HitAction::PlayerKick
            |HitAction::PlayerGrab|HitAction::PlayerSpecial|HitAction::PlayerBackfist(_))
            &&victim_contact_actions.is_some_and(|(raw,effective)|
                fighting_force_pc_core::pc_unarmed_contact_response::guarded_contact(raw,effective)){
            ContactResponse::Guarded
        }else{ContactResponse::Normal};
        //439C7C..439D6E publishes the guard flash before replacement/damage.
        if response==ContactResponse::Guarded{
            items.spawn_impact_flash(0x362,fixed_point,camera.current).expect("source guarded contact flash");
        }
        if response==ContactResponse::Guarded && matches!(dedicated_action,Some(0x39|0x3b|0x3c)) {
            //00439a60 selects BLOCKHT1 before its guarded-strength damage.
            let needs_selection=owned_npc_action(dedicated_actions,target).expect("owned NPC source clock").is_some_and(|(_,next)|dedicated_action!=Some(0x3b)||next==-1);
            if needs_selection && let Err(error)=select_dedicated_npc_action(
                dedicated_actions,target,0x3b,characters,commands,&mut contacts.get_mut(target).expect("victim contact owner")) {
                error!("dedicated guarded hit: {error}"); continue;
            }
        }
        let damage_result = if source_brain.is_none() {
            source.attack.and_then(|attack|motion.player_attack_strength(attack.clip.name(&motion)))
                .map(|strength|damage.apply_animation_strength(action,strength,response,source.stats,victim.stats,victim.health,victim.hit_total))
                .unwrap_or_else(||damage.apply(action,response,source.stats,victim.stats,victim.health,victim.hit_total))
        } else {
            damage.apply(action,response,source.stats,victim.stats,victim.health,victim.hit_total)
        };
        let result = match damage_result {
            Ok(result) => result,
            Err(error) => {
                warn!("cannot apply PC actor damage: {error}");
                continue;
            }
        };
        //439A60 reads actual current actions, not a broad punch/grab category.
        let npc_response = if victim_brain.is_some_and(|brain|brain.kind.uses_suit_rules()) {
            let (_,victim_action)=victim_contact_actions.expect("NPC response actions");
            let attacker_action=if let Some(attack)=source.attack {
                if source_brain.is_none(){
                    match attack.clip{
                        AttackClip::SourceSlot(slot)|AttackClip::SelectedHold(slot)=>i32::from(slot),
                        AttackClip::Named(name)=>match characters.held_victim_action_slot_for(*source_character,name){
                            Ok(slot)=>slot,Err(error)=>{error!("contact attacker action: {error}");continue;}
                        },
                    }
                }else{attack.suit_strike.map(i32::from).unwrap_or(0xe6)}
            }else{match action{HitAction::SuitStrike(slot)=>i32::from(slot),HitAction::SuitCounter=>0xe6,_=>{error!("contact lacks current attacker action");continue;}}};
            let kind=victim_brain.expect("NPC brain").source_type;
            let bank=match fighting_force_pc_core::pc_animation_bank_registry::actor_table(kind as u16){
                Ok(bank)=>bank,Err(error)=>{error!("contact victim bank: {error}");continue;}
            };
            Some(fighting_force_pc_core::pc_unarmed_contact_response::decide(
                fighting_force_pc_core::pc_unarmed_contact_response::Input{
                    attacker_action,victim_action,victim_health:result.health,hit_total:result.hit_total,
                    held:grapple.links(*actor_slots.get(target).expect("victim source slot")).held_by.is_some(),
                    guarded:response==ContactResponse::Guarded,
                    rear:hit_reaction::relative_attack_bearing(victim_body.position,victim_brain.unwrap().heading_index,source_body.position)<0,
                    dizzy_pair_bound:characters.bound_action_clip(*target_character,0xea).is_some()
                        &&characters.bound_action_clip(*target_character,0xeb).is_some(),
                    held_punch_offset:bank.held_punch_contact_offset(),
                }))
        }else{None};
        if let Some(attack) = &mut source.attack
            && let Ok(slot) = actor_slots.get(target)
        {
            contacts.get_mut(attacker).expect("actor contact owner").record_hit(slot.0);
            if attack.kind == AttackKind::Special && victim_side.is_none() {
                let contacts = (contacts.get(attacker).expect("actor contact owner").source_word() & 0xfc).count_ones();
                if let Some(bonus) = crate::score_popup::special_bonus(contacts) {
                    lives.get_mut(player_owner).score = lives.get(player_owner).score.wrapping_add(bonus.points);
                    items.spawn_score_popup(bonus.model,
                        [victim_body.source_position.x, -192 << 16, victim_body.source_position.z], camera.current);
                }
            }

        }
        if response==ContactResponse::Normal && npc_response.is_some(){
            let brain=victim_brain.expect("unarmed NPC receiver identity");
            let sound=world_effects.unarmed_actor_voice(brain.source_type,&mut combat);
            sounds.push(sound.id as i32,sound.volume as i32,sound.pitch as i32);
            {
                let mut equipment=enemy_equipment.get_mut(target).expect("unarmed receiver inventory owner");
                if equipment.has_special_hand(&items){
                    let[right,left]=npc_receivers.hands(target,*actor_slots.get(target).expect("receiver slot"),
                        &victim_body,brain.heading_index,*target_character,enemy_poses.get(target).ok(),characters,
                        frame_geometry.as_deref(),camera_pose).expect("unarmed special drop retained geometry");
                    equipment.release_special_hands(&mut items,right,left).expect("unarmed receiver special drop");
                }
            }
            if response == ContactResponse::Normal
                && matches!(
                    action,
                    HitAction::PlayerPunch(_) | HitAction::PlayerKick | HitAction::PlayerGrab | HitAction::PlayerSpecial | HitAction::PlayerBackfist(_)
                )
                && let Some(brain) = victim_brain
            {
                //One mutable query owns ComboState for generic and scripted NPCs.
                //Do not declare a second Query<&mut ComboState>: all player/enemy
                //attack phases share this SystemParam and Bevy must borrow it once.
                let deadline=enemy_reaction::callback_clock(run.ticks)+u64::from(brain.contact_recovery[brain.melee_selector]);
                let has_combo=if let Ok((_,_,Some(mut combo)))=dedicated_planning.get_mut(target){
                    //PC39DC0's source+B0 profile recovery, including lethal hits.
                    combo.ready_at=deadline;true
                }else{false};
                //The previous borrow ends before the typed boss/scripted adapter
                //reborrows this SAME canonical query; no pending/proxy Combo exists.
                if has_combo{
                    match i32::try_from(deadline) {
                        Ok(tick)=>if let Err(error)=set_dedicated_npc_recovery(dedicated_actions,dedicated_planning,target,tick) {
                            error!("dedicated contact recovery: {error}");
                        },
                        Err(_)=>error!("dedicated contact recovery exceeds source clock"),
                    }
                }
            }
            items.spawn_impact_flash(0x361,fixed_point,camera.current).expect("unarmed impact flash");
            world_effects.unarmed_actor_particles(collision.executable(),brain.source_type,fixed_point,
                victim_body.source_position,source_body.source_position,&mut combat).expect("unarmed impact particles");
        }
        victim.health = i32::from(result.health);
        victim.last_damage_from = actor_slots.get(attacker).ok().map(|slot| slot.0);
        victim.hit_total = result.hit_total;
        if response == ContactResponse::Normal {
            victim.stagger = if victim_side.is_some() { 0.35 } else { 0.0 };
        }
        if result.health <= 0
            && matches!(
                action,
                HitAction::PlayerPunch(_) | HitAction::PlayerKick | HitAction::PlayerGrab | HitAction::PlayerSpecial | HitAction::PlayerBackfist(_)
            )
            && let Some(brain) = victim_brain.filter(|brain| brain.kind.uses_suit_rules())
        {
            // PC 00439a60 tests death immediately after 0043c380, before
            // the guarded-contact return. At frame 1419 its BLOCKHT1 hit
            // is replaced by FALL1 in the same source callback.
            {
                let mut equipment=enemy_equipment.get_mut(target).expect("lethal receiver inventory");
                let mut pairs=native_area_contact::PairOwners{player:&mut **grapple,enemy:&mut **enemy_grab};
                npc_receivers.death(target,*actor_slots.get(target).expect("lethal receiver slot"),brain.source_type,
                    &mut victim,&mut equipment,&victim_body,brain.heading_index,*target_character,
                    enemy_poses.get(target).ok(),characters,frame_geometry.as_deref(),camera_pose,
                    dedicated_actions,commands,&mut items,&mut combat,&mut sounds,&mut run,lives,&mut pairs)
                    .expect("unarmed immediate death admission");
            }
            let decision=npc_response.expect("lethal NPC contact response");
            let clip=enemy_reaction::EnemyReactionClip::from_contact_slot(decision.action.expect("death response selects action"))
                .expect("source death contact response represented");
            if unarmed_npc_receiver::select(target,clip.source_slot(),attacker,run.ticks,
                dedicated_actions,enemy_reactions,&mut contacts.get_mut(target).expect("victim history"),
                characters,commands).expect("unarmed lethal selection") {victim.attack=None;}
            victim.health=0;
            info!(
                "enemy lethal reaction {} at tick {}",
                clip.name(),
                run.ticks
            );
        } else if response == ContactResponse::Guarded
            && dedicated_action.is_none()
            && matches!(action, HitAction::PlayerPunch(_) | HitAction::PlayerKick)
            && victim_brain.is_some_and(|brain| {
                matches!(
                    brain.motion,
                    EnemyMotion::BlockIn | EnemyMotion::BlockHit | EnemyMotion::BlockHold
                )
            })
        {
            contacts.get_mut(target).expect("guard victim contact owner").clear();
            commands.entity(target).insert(GuardHit);
        }
        if response == ContactResponse::Normal
            && result.health > 0
            //39A60's normal response is shared by every authored ordinary
            //joint contact, including BFIST and HEAD1/paired strikes.
            && (matches!(action, HitAction::PlayerPunch(_) | HitAction::PlayerKick
                | HitAction::PlayerBackfist(_) | HitAction::PlayerGrab)
                || action==HitAction::PlayerSpecial)
        {
            if let Some(brain) = victim_brain.filter(|brain| brain.kind.uses_suit_rules()) {
                let decision=npc_response.expect("surviving NPC contact response");
                if decision.action.is_none()&&decision.clear_hit_total{victim.hit_total=0;}
                if let Some(slot)=decision.action {
                let clip=enemy_reaction::EnemyReactionClip::from_contact_slot(slot)
                    .expect("source surviving contact response represented");
                if decision.release_hands && let Ok(mut equipment) = enemy_equipment.get_mut(target)
                    && (equipment.right.is_some() || equipment.left.is_some())
                {
                    let[right,left]=npc_receivers.hands(target,*actor_slots.get(target).expect("heavy receiver slot"),
                        &victim_body,brain.heading_index,*target_character,enemy_poses.get(target).ok(),characters,
                        frame_geometry.as_deref(),camera_pose).expect("unarmed heavy retained hands");
                    equipment.release_hands(&mut items,right,left).expect("unarmed heavy hand release");
                }
                //439A60 heavy order is drop, clear accumulation, then select.
                if decision.clear_hit_total{victim.hit_total=0;}
                if unarmed_npc_receiver::select(target,clip.source_slot(),attacker,run.ticks,
                    dedicated_actions,enemy_reactions,&mut contacts.get_mut(target).expect("victim history"),
                    characters,commands).expect("unarmed surviving selection"){victim.attack=None;}
                if decision.heading_offset!=0 {
                    let heading=usize::from(brain.heading_index);
                    let dx=fighting_force_pc_core::pc_collision_math::sin(characters.executable(),heading)
                        .expect("source heading sine").wrapping_mul(decision.heading_offset);
                    let dz=fighting_force_pc_core::pc_collision_math::cos(characters.executable(),heading)
                        .expect("source heading cosine").wrapping_mul(-decision.heading_offset);
                    victim_body.source_position.x=victim_body.source_position.x.wrapping_add(dx);
                    victim_body.source_position.z=victim_body.source_position.z.wrapping_add(dz);
                    victim_body.position=victim_body.source_position.world();
                }
                info!("suit hit reaction {} at tick {}", clip.name(), run.ticks);
                }
            }
        }
        if let Some(brain)=victim_brain.filter(|_|npc_response.is_some()){
            //Alive guarded contact returns before43A51A; guarded lethal does not.
            if result.health<=0||response==ContactResponse::Normal{
                if npc_receivers.mounted_tail(target,brain.source_type,attacker,run.ticks,
                    dedicated_actions,enemy_reactions,&mut contacts.get_mut(target).expect("mounted history"),
                    characters,commands).expect("unarmed mounted tail"){victim.attack=None;}
            }
            let slot=*actor_slots.get(target).expect("unarmed selected victim");
            //Normal43A51A tail follows mounted119; alive guarded tail arrives
            //here directly. Native solo player uses original mode0 semantics.
            if source_brain.is_none(){
                if source.health>0||lives.get(player_owner).source_death_age()==0{
                    let(mut equipment,visual)=player_equipment.get_mut(attacker).expect("unarmed owner equipment");
                    let hands=if source.health<1&&(equipment.right.is_some()||equipment.left.is_some()){
                        if let Some(cache)=frame_geometry.as_deref(){Some(cache.bound_hands(ActorSlot(player_owner.index() as u8),characters,camera.pose()).expect("unarmed owner retained hands"))}
                        else{Some(characters.player_held_release_points(&visual.clip,visual.frame,pre_player.position,pre_player.heading,camera.pose()).expect("unarmed owner sampled hands"))}
                    }else{None};
                    let mut services=vulkan_outgoing::OutgoingServices{grapple:None,frame_geometry:frame_geometry.as_deref(),art:characters,
                        exe:collision.executable(),rules:damage,camera:camera.pose(),items:&mut items,effects:&mut world_effects,
                        combat:&mut combat,sounds:&mut sounds,god_mode:dev.god_mode};
                    native_area_contact::account_player_owner_parts(source_character.player_source_kind().expect("unarmed owner kind"),
                        &mut source,&mut equipment,hands,slot,&mut services,target_selection).expect("unarmed owner tail");
                }else{source.health=0;target_selection.show(slot);}
            }
        }
        if victim_side.is_some() && response == ContactResponse::Normal {
            // 0042b060 clears a struck holder's pair before later joint callbacks.
            grapple.interrupt_holder_damage_for(crate::game::PlayerSlot::FIRST);
            if let (Ok(heading), Ok(mut stride)) =
                (player_heading.single(), player_stride.single_mut())
            {
                // 0042b060 chooses a fall on lethal damage even when the
                // accumulated hit total is below the ordinary fall limit.
                let heavy = result.health <= 0 || result.hit_total >= 0x31;
                let origin = [victim_body.source_position.x, fixed_point[1],
                    victim_body.source_position.z];
                // 0042b060 allocates this sprite before its two sound draws
                // and eight particles; the source item pool may simply be full.
                items.spawn_impact_flash(0x361, origin, camera.current)
                    .expect("PC suit-to-player hit flash model");
                let (word, sound) = world_effects.suit_to_player_hit(
                    origin, (heading.index ^ 0x400) as i16, !heavy, &mut combat,
                ).expect("PC suit-to-player impact effects");
                sounds.push(sound.id as i32, sound.volume as i32, sound.pitch as i32);
                let clip = if heavy {
                    victim.hit_total = 0;
                    hit_reaction::choose_heavy_reaction(
                        victim_body.position,
                        heading.index,
                        source_body.position,
                    )
                } else {
                    hit_reaction::choose_random_reaction(
                        victim_body.position,
                        heading.index,
                        source_body.position,
                        word.expect("ordinary PC hit selects a reaction word"),
                    )
                };
                // 0042b060 releases both hands before selecting FALL1/2
                // when accumulated hit total reaches 0x31 or health is zero.
                // Use the captured pre-input position and heading for the
                // current visual pose; its exact frame still needs a joined
                // PC/Bevy hand-point comparison.
                if heavy
                    && let Ok((mut equipment, visual)) = player_equipment.single_mut()
                    && (equipment.right.is_some() || equipment.left.is_some())
                {
                    match (if let Some(cache)=frame_geometry.as_deref(){cache.bound_hands(ActorSlot(0),&characters,camera.pose())}else{characters.player_held_release_points(
                        &visual.clip,
                        visual.frame,
                        pre_player.position,
                        pre_player.heading,
                        camera.pose(),
                    )}) {
                        Ok([right, left]) => {
                            if let Err(error) = equipment.release_hands(&mut items, right, left) {
                                error!("Hawk heavy-hit item release: {error}");
                            } else {
                                info!("Hawk released hand items on {} at tick {}", clip.name(), run.ticks);
                            }
                        }
                        Err(error) => error!("Hawk heavy-hit hand points: {error}"),
                    }
                }
                // 0042b060 replaces the actor's active animation with the
                // hit clip. A held attack cannot resume from its old frame
                // when that reaction finishes.
                if let Ok((mut equipment, _)) = player_equipment.single_mut() {
                    equipment.interrupt_pickup_and_use();
                }
                victim.attack = None;
                stride.moving = false;
                stride.turn_frame = None;
                contacts.get_mut(target).expect("player victim contact owner").clear();
                stride.reaction = Some(HitReaction {
                    clip,
                    owner_slot: actor_slots.get(attacker).ok().map(|slot| slot.0),
                    frame: 1,
                    entered_tick: run.ticks,
                });
                info!(
                    "Hawk hit reaction {} at tick {} rng={word:?}",
                    clip.name(),
                    run.ticks
                );
            }
        }
        // The source player callback emits the attack voice after its nested
        // successful contact returns. Keep this shared across unarmed moves.
        if phase == AttackSide::Player && let Some(attack) = source.attack {
            match retained_contact.map(|(_,action)|Ok(action)).unwrap_or_else(||characters.held_victim_action_slot_for(*source_character,attack.clip.name(&motion))) {
                Ok(slot) => {
                    let slot = fighting_force_pc_core::pc_player_animation_choice::base_movement_slot(slot);
                    if let Some(sound) = source_character.player_source_kind().and_then(|kind|
                        pc_audio::player_unarmed_contact_sound(kind, slot, 1 << (joint - 1), 1)) {
                        sounds.push_request(sound);
                    }
                }
                Err(error) => warn!("player contact voice source action unresolved: {error}"),
            }
        }
        if let Some(brain)=source_brain {
            // The actor callback requests this only after0042b060 returns
            // a successful ordinary joint contact, after its nested effects.
            let sound=pc_combat_audio::actor_contact_voice(brain.source_type,
                ||combat.shared_random_word());
            sounds.push(sound.id as i32,sound.volume as i32,sound.pitch as i32);
        }
        info!(
            "combat hit {:?} -> {:?}: {:?}, remaining {}",
            attacker, target, action, victim.health
        );
    }
}

fn retire_defeated(
    mut commands: Commands,
    mut run: ResMut<StageRun>,
    mut lives: ResMut<PlayerLives>,
    mut combat: ResMut<CombatDirector>,
    mut sounds: ResMut<SoundCueQueue>,
    mut corpse_drops: ResMut<CorpseDrops>,
    mut grapple: ResMut<PlayerGrapple>,
    mut items: ResMut<WorldItems>,
    camera: Res<CameraHeading>,
    characters: Res<CharacterAssets>,
    mut slots: ResMut<ActorSlots>,
    mut enemy_equipment: Query<(&mut EnemyEquipment, &EnemyBrain, Option<&SimulationPose>), With<Enemy>>,
    mut fighters: Query<(
        Entity,
        &Fighter,
        Option<&Player>,
        &ActorSlot,
        &CharacterId,
        Option<&EnemyBrain>,
        &Body,
        Option<&mut EnemyDeath>,
        Option<&ActorContactHistory>,
        Option<&npc_hit_feedback::NpcHitFeedback>,
    ), (Without<crate::vulkan_runtime::VulkanRuntime>, Without<jet_native_controller::JetRuntime>,Without<ScriptedActorPlayback>)>,
 ) {
    let tick = run.ticks + 1;
    for (entity, fighter, player, slot, character, brain, body, death, contacts, feedback) in &mut fighters {
        if fighter.health > 0 {
            continue;
        }
        if player.is_some() {
            // Solo 0044e970 spends a life on the next player callback. Its
            // final-life timer keeps the stage running before game over.
            continue;
        } else if let Some(mut death) = death {
            if death.advance(tick) {
                if let Some((item_slot, model)) = corpse_drops
                    .retire(&mut combat, &mut items, body.source_position, camera.current)
                    .unwrap_or_else(|error| panic!("PC corpse drop failed: {error}"))
                {
                    info!("enemy corpse drop at tick {tick}: model {model:#x}, item slot {item_slot}");
                }
                commands.entity(entity).despawn();
                grapple.forget_actor(*slot);
                if let (Some(brain), Some(contacts), Some(feedback)) = (brain, contacts, feedback) {
                    slots.retire_striker(
                        *slot,
                        RetiredStriker::capture(fighter, body, brain, contacts, feedback),
                    );
                } else {
                    slots.release(*slot);
                }
                info!("enemy corpse retired at tick {tick}; slot {} free", slot.0);
            }
        } else {
            if let Ok((mut equipment, brain, visual)) = enemy_equipment.get_mut(entity) {
                if equipment.right.is_some() || equipment.left.is_some() {
                    let Some(visual) = visual else {
                        error!("enemy slot {} died before its held-item pose was available", slot.0);
                        continue;
                    };
                    let points = characters.enemy_held_release_points(
                        *character, &visual.clip, visual.frame, body.position,
                        brain.heading_index, camera.pose(),
                    );
                    match points.and_then(|[right, left]| equipment.release_hands(&mut items, right, left)) {
                        Ok(()) => info!("enemy slot {} released scripted hand items on death", slot.0),
                        Err(error) => {
                            error!("enemy slot {} death item release: {error}", slot.0);
                            continue;
                        }
                    }
                }
            }
            let kind = brain.map_or(-1, |brain| brain.source_type);
            let sound = combat.actor_death_sound(kind);
            sounds.push(sound.id as i32, sound.volume as i32, sound.pitch as i32);
            info!("enemy death sound at tick {tick}: {sound:?}");
            if let Some(brain)=brain
                &&let Some((owner,points))=npc_death::credit_last_player(&mut lives,brain.source_type,fighter.last_damage_from){
                info!("player{} score +{points} for actor type {} at tick {tick}: {}",owner.index(),
                    brain.source_type,lives.get(owner).score);
            }
            commands.entity(entity).insert(EnemyDeath::new(tick));
            run.kills += 1;
            info!("enemy defeated at tick {tick}; kills={}", run.kills);
        }
    }
    // Destroyed map objects retain their null model and disabled collision
    // record. Removing Prop would let active_shapes restore the initial collider.
}

pub(super) fn spawn_enemy(
    commands: &mut Commands,
    spawn: &EnemySpawn,
    motion: &MotionProfile,
    slots: &mut ActorSlots,
    items: &mut WorldItems,
    actor_names: &mut ActorNameRegistry,
) -> Option<Entity> {
    let paired_initial_slot=if spawn.linked_actor_type==Some(51){
        match spawn.opening{
            SpawnOpening::SourceAction{slot}=>Some(slot),
            SpawnOpening::Untranslated{source_slot}=>match u16::try_from(source_slot){Ok(slot)=>Some(slot),Err(_)=>{warn!("negative mounted source initial action");return None}},
            _=>Some(0x117),
        }
    }else{None};
    if matches!(spawn.opening, SpawnOpening::Birth { .. })
        && motion.for_enemy(spawn.character).suit_birth_frames.is_none()
    {
        warn!("PC actor type {} requests unbound BSBRTH", spawn.source_type);
        return None;
    }
    if let SpawnOpening::SourceAction { slot } = spawn.opening
        && motion.for_enemy(spawn.character).startup_action(slot).is_none()
    {
        warn!("PC actor type {} requests unbound startup action {slot:#x}", spawn.source_type);
        return None;
    }
    let (slot, bike_slot) = match spawn.linked_actor_type {
        None => (slots.allocate_enemy()?, None),
        Some(51) if matches!(spawn.source_type, 44..=46) => {
            let (rider, bike) = slots.allocate_pair()?;
            (rider, Some(bike))
        }
        Some(other) => {
            warn!("PC actor type {} needs unsupported linked actor {other}", spawn.source_type);
            return None;
        }
    };
    //42CAB0 resets a newly allocated actor's78/7A. Queue this at the actual
    //allocation boundary; snapshot restoration deliberately does not use it.
    commands.queue(move|world:&mut World|{
        if let Some(mut grapple)=world.get_resource_mut::<PlayerGrapple>(){
            grapple.forget_actor(slot);if let Some(bike)=bike_slot{grapple.forget_actor(bike);}
        }
    });
    let hud_name = actor_names.0.name_for_spawn(spawn.source_type).unwrap_or("").to_owned();
    info!("PC actor name: slot {} type {} name {}", slot.0, spawn.source_type, hud_name);
    // 0042cce0 allocates permitted right- then left-hand item records after
    // claiming the actor slot and before requesting its opening animation.
    let position = super::world_collision::FixedPoint::from_world(spawn.position);
    let mut equipment = EnemyEquipment::default();
    for (hand, requested) in spawn.carried_items.into_iter().enumerate() {
        let Some(requested) = requested else { continue; };
        let allocated = items.spawn_actor_held_item(
            requested.model_id, requested.use_count, position,
        );
        match hand {
            0 => equipment.right = allocated,
            _ => equipment.left = allocated,
        }
        info!("PC enemy slot {} hand {hand} item {:#x} allocated at {allocated:?}",
            slot.0, requested.model_id);
    }
    // 0042cce0 requests the script's final clip after 0042cab0's STBY1
    // allocation and decodes frame zero on the spawn tick. The next actor
    // callback therefore starts at frame one with that clip's first root.
    let initial_idle =
        EnemyIdleClip::from_equipment(&equipment, items, motion.for_enemy(spawn.character));
    let (initial_motion, initial_frame, initial_root) = match spawn.opening {
        SpawnOpening::Motion(SpawnMotion::Stand) => (
            EnemyMotion::Stand,
            1,
            initial_idle.steps(motion.for_enemy(spawn.character))[0],
        ),
        SpawnOpening::Motion(SpawnMotion::Walk) => (
            EnemyMotion::Walk,
            1,
            motion.for_enemy(spawn.character).suit_walk_steps[0],
        ),
        SpawnOpening::Motion(SpawnMotion::Run) => (
            EnemyMotion::Run,
            1,
            motion.for_enemy(spawn.character).suit_run_steps[0],
        ),
        SpawnOpening::SourceAction { slot } => {
            let clip = motion.for_enemy(spawn.character).startup_action(slot)
                .expect("validated startup action binding");
            (EnemyMotion::Stand, 0, clip.steps[0])
        }
        SpawnOpening::Active | SpawnOpening::Birth { .. } | SpawnOpening::Untranslated { .. } => {
            (EnemyMotion::Stand, 0, RootStep::ZERO)
        }
        SpawnOpening::Stage13Drop => (EnemyMotion::Stand, 0, RootStep::ZERO),
    };
    if let SpawnOpening::Untranslated { source_slot } = spawn.opening
        && !(spawn.linked_actor_type == Some(51) && source_slot == 0x117)
        && !ordinary_actor_capability::primary_common(spawn.source_type) {
        warn!(
            "source spawn clip {source_slot:#x} for {:?} is not implemented",
            spawn.character
        );
    }
    let entity = commands
        .spawn((
            Enemy,
            slot,
            HudName(hud_name),
            HudDisplayedHealth(spawn.health.clamp(i16::MIN as i32, i16::MAX as i32) as i16),
            spawn.character,
            equipment,
            EnemyBrain {
                source_type: spawn.source_type,
                kind: spawn.kind,
                spawn_grace_remaining: spawn.spawn_grace_ticks,
                claim: ClaimMode::Unassigned,
                target: None,
                pickup: None,
                melee_profiles: spawn.melee_profiles,
                melee_selector: 0,
                contact_recovery: spawn.contact_recovery,
                dizzy_recovery: spawn.dizzy_recovery,
                birth_frame: matches!(spawn.opening, SpawnOpening::Birth { .. }).then_some(0),
                birth_turn_frame: match spawn.opening {
                    SpawnOpening::Birth { turn_frame } => turn_frame,
                    SpawnOpening::Active
                    | SpawnOpening::Motion(_)
                    | SpawnOpening::SourceAction { .. }
                    | SpawnOpening::Stage13Drop
                    | SpawnOpening::Untranslated { .. } => 0,
                },
                heading_index: spawn.heading_index,
                motion: initial_motion,
                idle_clip: initial_idle,
                motion_frame: initial_frame,
                last_root: initial_root,
                last_sidestep: None,
                reverse_step_until: 0,
                attack_chance: spawn.attack_chance,
                attack_retry_at: 0,
                attack_completion: None,
                weapon_phase: None,
            },
            ComboState::default(),
            Fighter {
                health: spawn.health,
                maximum_health: spawn.maximum_health,
                hit_total: 0,
                bonus_tokens: 0,
                last_damage_from: Some(0), //42CAB0 clears source81: allocated credit belongs to player0.
                stats: spawn.stats,
                facing: enemy_steering::facing(spawn.heading_index),
                stagger: 0.0,
                attack: None,
            },
            Body {
                position: spawn.position,
                source_position: super::world_collision::FixedPoint::from_world(spawn.position),
                separation_radius: if spawn.kind == EnemyKind::Vehicle {
                    0x1a0 as f32 / 256.0
                } else {
                    0x78 as f32 / 256.0
                },
                velocity: Vec2::ZERO,
            },
        ))
        .id();
    if let SpawnOpening::SourceAction { slot: source_slot } = spawn.opening {
        let clip = motion.for_enemy(spawn.character).startup_action(source_slot)
            .expect("validated startup action binding");
        commands.entity(entity).insert(EnemyStartupAction {
            slot: source_slot, pose_slot: source_slot, frame: 0, next_frame: 1,
            vertical_root: clip.vertical_roots[0],
        });
        info!("PC enemy slot {} starts {} action {source_slot:#x} with grace {}",
            slot.0, clip.name, spawn.spawn_grace_ticks);
    }
    if spawn.kind == EnemyKind::Vehicle {
        commands.entity(entity).insert(VehicleBrain {
            age_ticks: 0,
            engine_channel_plus_one:0,
            motion: VehicleMotion::new(spawn.position, spawn.heading_index),
        });
    }
    if let Some(bike_slot) = bike_slot {
        let bike = commands.spawn((
            bike_slot,
            CharacterId::Bike,
            Body {
                position: spawn.position,
                source_position: position,
                separation_radius: fighting_force_pc_core::pc_actor_separation::radius(51).expect("source bike separation radius") as f32/256.0,
                velocity: Vec2::ZERO,
            },
            BikeActor {
                rider: entity,
                rider_slot: slot,
                motion: BikeKinematics::new(spawn.heading_index),
            },
        )).id();
        commands.entity(entity).insert(MountedRider {
            bike,
            bike_slot,

        });
        scripted_movement_owner::queue_install_pair(commands,entity,bike,paired_initial_slot.expect("paired bootstrap was validated before allocation"));
        info!("PC biker pair: rider slot {} type {}, bike slot {} type 51", slot.0, spawn.source_type, bike_slot.0);
    }
    if matches!(spawn.opening, SpawnOpening::Stage13Drop) {
        commands.entity(entity).insert(Stage13Drop::new());
        commands.queue(|world: &mut World| {
            let Some(stage) = world.get_resource::<StageBlueprint>() else { return; };
            let stage_index = stage.stage_id.campaign_index().expect("campaign stage");
            let requests = fighting_force_pc_core::pc_actor_arrival_audio::spawn(stage_index, 0xcb);
            let mut sounds = world.resource_mut::<SoundCueQueue>();
            for request in requests { sounds.push_request(request); }
        });
    }
    Some(entity)
}

/// Shared arrival path for vehicle passengers and airborne deployments.
/// The source pose stays exact even when its display-space Vec2 loses bits.
fn spawn_arriving_enemy(
    commands: &mut Commands, spawn: &EnemySpawn, source_position: FixedPoint,
    target: Option<EnemyTarget>, claim: ClaimMode, entry:scripted_movement_owner::ArrivalEntry, motion: &MotionProfile,
    slots: &mut ActorSlots, items: &mut WorldItems, actor_names: &mut ActorNameRegistry,
) -> Option<Entity> {
    let entity = spawn_enemy(commands, spawn, motion, slots, items, actor_names)?;
    commands.queue(move |world: &mut World| {
        if let Err(error)=scripted_movement_owner::install_arrival(world,entity,entry,source_position,target,claim){
            error!("canonical dynamic arrival failed: {error}");
            world.write_message(AppExit::error());
        }
    });
    Some(entity)
}

/// Exercise the real ECS factory without a campaign clear or GUI input.
pub fn probe_hover_bike_spawn(
    spawn: &EnemySpawn, source_position: [i32; 2], motion: &MotionProfile, exe: &[u8],
    root:&std::path::Path, stage_id:&crate::stage_catalog::StageId
) -> Result<(), String> {
    use bevy::ecs::world::CommandQueue;
    if spawn.source_type != 47 { return Err("hover-bike spawn probe requires actor47".into()); }
    let mut world = World::new();
    let repo=fighting_force_pc_core::pc_asset_repository::AssetRepository::new(root,vec![]);
    let mut stage=StageBlueprint::from_pc(&repo,root)?;stage.stage_id=stage_id.clone();
    world.insert_resource(stage);
    world.insert_resource(CharacterAssets::from_stage(&repo,root,stage_id)?);
    world.insert_resource(WorldCollision::from_stage(&repo,root,stage_id)?);
    world.insert_resource(StageRun::default());world.insert_resource(Time::<Fixed>::from_hz(30.));
    world.insert_resource(PlayerGrapple::default());world.insert_resource(enemy_grab::EnemyGrab::default());
    let mut queue = CommandQueue::default();
    let mut slots = ActorSlots::default(); slots.reset();
    let mut items = WorldItems::default();
    let mut names = ActorNameRegistry(ActorHudNames::from_executable(exe)?);
    let exact = FixedPoint { x: source_position[0], z: source_position[1] };
    let selected=ScriptedActorPlayback::new_arrival(world.resource::<CharacterAssets>(),spawn.character,47,stage_id.campaign_index().unwrap()as i32)?;
    let roots=selected.roots();
    let expected=fighting_force_pc_core::pc_movement::propose_root_motion(exe,world.resource::<CharacterAssets>().action_metadata(0x10d)?,
        spawn.heading_index as i16,roots[1],roots[2],exact.x,exact.z)?.ok_or("hover normal motion proposal absent")?;
    let entity = {
        let mut commands = Commands::new(&mut queue, &world);
        spawn_arriving_enemy(&mut commands, spawn, exact, Some(EnemyTarget::Player(0)),
            ClaimMode::Primary, scripted_movement_owner::ArrivalEntry::HoverDeployment, motion, &mut slots, &mut items, &mut names)
            .ok_or("rider actor allocation failed")?
    };
    queue.apply(&mut world);
    let body = world.get::<Body>(entity).ok_or("rider body absent")?;
    if body.source_position.x != expected.x_fixed_16_16 || body.source_position.z != expected.z_fixed_16_16 {
        return Err("rider immediate38670 fixed-point proposal differs at ECS boundary".into());
    }
    let brain = world.get::<EnemyBrain>(entity).ok_or("rider brain absent")?;
    if brain.claim != ClaimMode::Primary || brain.target != Some(EnemyTarget::Player(0))
        || brain.spawn_grace_remaining != 25 {
        return Err("rider activation state differs from0042bce0(slot,1)".into());
    }
    let action = world.get::<ScriptedActorPlayback>(entity).ok_or("rider canonical deployment action absent")?;
    if action.action() != 0x10d || action.pose().map(|p|p.frame) != Some(0) || action.next_frame() != 1 {
        return Err("rider first deployment frame not decoded".into());
    }
    if world.get::<ActorSlot>(entity).map(|slot|slot.0) != Some(2) {
        return Err("rider did not use first free actor slot2".into());
    }
    if world.get::<Fighter>(entity).map(|f|f.health) != Some(spawn.health) || !items.slots.is_empty() {
        return Err("rider health or empty inventory changed during spawn".into());
    }
    Ok(())
}

/// Source-content probe for the first Stage 21 biker. It exercises the same
/// ECS spawn function used by stage flow, including atomic actor-slot claims.
pub fn probe_mounted_spawn(
    spawn: &EnemySpawn,
    motion: &MotionProfile,
    exe: &[u8],
    game_root:&std::path::Path,
) -> Result<(u8, u8), String> {
    use bevy::ecs::world::CommandQueue;

    if spawn.linked_actor_type != Some(51) {
        return Err("probe requires a source rider linked to type-51 bike".into());
    }
    let mut world = World::new();
    world.insert_resource(SoundCueQueue::default());
    let repository=fighting_force_pc_core::pc_asset_repository::AssetRepository::new(game_root,vec![]);
    let stage_id=crate::stage_catalog::StageId::parse("21")?;
    world.insert_resource(bike_integrity::BikeSpawnProfile::from_stage(&repository,&stage_id,exe)?);
    world.insert_resource(CharacterAssets::from_stage(&repository,game_root,&stage_id)?);
    world.insert_resource(crate::stage21_blueprint::opening(&repository,game_root)?);
    let mut queue = CommandQueue::default();
    let mut slots = ActorSlots::default();
    slots.reset();
    let mut items = WorldItems::default();
    let mut names = ActorNameRegistry(ActorHudNames::from_executable(exe)?);
    let rider = {
        let mut commands = Commands::new(&mut queue, &world);
        spawn_enemy(&mut commands, spawn, motion, &mut slots, &mut items, &mut names)
            .ok_or("source rider-bike pair did not fit actor pool")?
    };
    world.insert_resource(slots);
    world.insert_resource(items.clone());
    queue.apply(&mut world);
    let rider_ref = world.entity(rider);
    let rider_slot = *rider_ref.get::<ActorSlot>().ok_or("rider has no PC actor slot")?;
    if rider_ref.get::<Fighter>().and_then(|fighter|fighter.last_damage_from)!=Some(0){return Err("allocated rider credit differs from42CAB0 source81 zero".into());}
    let mount = *rider_ref.get::<MountedRider>().ok_or("rider has no bike link")?;
    let bike_ref = world.entity(mount.bike);
    let bike_slot = *bike_ref.get::<ActorSlot>().ok_or("bike has no PC actor slot")?;
    let bike = *bike_ref.get::<BikeActor>().ok_or("linked actor is not a bike")?;
    let bike_clock=bike_ref.get::<ScriptedActorPlayback>().ok_or("bike playback absent")?;
    let rider_clock=rider_ref.get::<ScriptedActorPlayback>().ok_or("rider playback absent")?;
    if bike_clock.action()!=0x115||bike_clock.next_frame()!=0||rider_clock.action()!=0x117||rider_clock.next_frame()!=1{
        return Err("source paired/primary bootstrap clocks differ".into());
    }
    if bike.rider != rider || bike.rider_slot != rider_slot || mount.bike_slot != bike_slot
        || rider_slot == bike_slot || bike_ref.get::<CharacterId>() != Some(&CharacterId::Bike)
    {
        return Err("rider-bike ECS links or source actor slots are not reciprocal".into());
    }
    let mut near_full = slots;
    while near_full.allocate_enemy().is_some() {}
    near_full.release(ActorSlot(7));
    if near_full.allocate_pair().is_some() || near_full.occupied[7] {
        return Err("pair allocator consumed a slot when only one was free".into());
    }
    Ok((rider_slot.0, bike_slot.0))
}



/// The source interpreter marks the initialized actor type -1 here. Do not
///route through death/reward logic or skip its earlier allocation/item effects.
pub(super) fn retire_script_initialized_actor(world:&mut World,entity:Entity){
    if let Some(slot)=world.get::<ActorSlot>(entity).copied(){world.resource_mut::<ActorSlots>().release(slot);}
    world.despawn(entity);
}














#[path="ordered_movement_host.rs"]
mod ordered_movement_host;

#[path="native_map_contact.rs"]
mod native_map_contact;

#[path="player_special_map.rs"]
mod player_special_map;



#[path="grenade_runtime.rs"]
mod grenade_runtime;





#[path="cafe_table_response.rs"]
mod cafe_table_response;



#[path="scene_bottle_motion.rs"]
mod scene_bottle_motion;



#[path="scene_area_contact.rs"]
pub(crate) mod scene_area_contact;

#[path="scene_hazard_motion.rs"]
pub(crate) mod scene_hazard_motion;



#[path="shared_scene_driver.rs"]
pub(crate) mod shared_scene_driver;

#[path="scene_collision_view.rs"]
pub(crate) mod scene_collision_view;

#[path="canonical_scene_melee.rs"]
mod canonical_scene_melee;









#[path="world_feedback_prefix.rs"]
mod world_feedback_prefix;





#[path="scene_update_order.rs"]
pub(crate) mod scene_update_order;
















#[path="prop_update_service.rs"]
mod prop_update_service;
#[path="ordinary_airborne_drop.rs"]
mod ordinary_airborne_drop;



#[path="background_helicopter.rs"]
mod background_helicopter;



#[path="actor_carry_state.rs"]pub(crate) mod actor_carry_state;

#[path="ordinary_driver_pair.rs"]pub(crate) mod ordinary_driver_pair;



#[path="cached_actor_geometry.rs"]pub(crate) mod cached_actor_geometry;



#[path="ordered_actor_controllers.rs"]mod ordered_actor_controllers;

#[path="static_scene_dispatch.rs"]pub(super) mod static_scene_dispatch;

#[path="ordinary_actor_capability.rs"]pub(crate) mod ordinary_actor_capability;



#[path="bike_audio.rs"]pub(crate) mod bike_audio;

#[path="bike_profile.rs"]pub(crate) mod bike_profile;

#[path="bike_controller_tail.rs"]pub(crate) mod bike_controller_tail;

#[path="actor_controller_prefix.rs"]pub(crate) mod actor_controller_prefix;

#[path="actor_controller_wrappers.rs"]pub(crate) mod actor_controller_wrappers;

#[path="actor_pose_pool.rs"]pub(crate) mod actor_pose_pool;

#[path="vehicle_contact_world.rs"]pub(crate) mod vehicle_contact_world;



#[path="player_controller_prefix.rs"]mod player_controller_prefix;

#[path="static_scene_rows.rs"]pub(crate) mod static_scene_rows;

#[path="helicopter_projectile_world.rs"]pub(crate) mod helicopter_projectile_world;

#[path="actor_environment_suffix.rs"]pub(crate) mod actor_environment_suffix;
#[path="actor_environment_visual.rs"]pub(crate) mod actor_environment_visual;

#[path="stage21_vehicle_owner.rs"]pub(crate) mod stage21_vehicle_owner;


#[path="actor_presence.rs"]pub(crate) mod actor_presence;
#[path="canonical_actor_pipeline.rs"]pub(crate) mod canonical_actor_pipeline;


#[path="ordinary_held_follow_world.rs"]mod ordinary_held_follow_world;

#[path="scene_clock.rs"]pub(crate) mod scene_clock;




#[path="background_scene_motion.rs"]pub(crate) mod background_scene_motion;



#[path="static_frame_pipeline.rs"]pub(crate) mod static_frame_pipeline;
#[path="restored_stage_services.rs"]pub(crate) mod restored_stage_services;

#[path="player_god_mode.rs"]mod player_god_mode;




#[path="street_scene_callbacks.rs"]pub(crate) mod street_scene_callbacks;




#[path="stage14_explosion_control.rs"]pub(crate) mod stage14_explosion_control;




#[path="missile_target_lifetime.rs"]pub(crate) mod missile_target_lifetime;


#[path="stage13_hall_host.rs"]pub(crate) mod stage13_hall_host;

#[path="office_exit_door.rs"]pub(crate) mod office_exit_door;


#[path="stage12_gate_cleanup.rs"]pub(crate) mod stage12_gate_cleanup;



#[path="stage22_demolition_control.rs"]pub(crate) mod stage22_demolition_control;



#[path="stage15_opening_control.rs"]pub(crate) mod stage15_opening_control;


#[path="stage15_helicopter.rs"]pub(crate) mod stage15_helicopter;









#[path="player_defeat_motion.rs"]mod player_defeat_motion;




















#[path="ordinary_passive_bike_roster.rs"]mod ordinary_passive_bike_roster;


#[path="player_hold_capabilities.rs"]mod player_hold_capabilities;

#[path="selected_hold_adapter.rs"]mod selected_hold_adapter;

#[path="selected_hold_world.rs"]mod selected_hold_world;

#[path="selected_hold_events.rs"]mod selected_hold_events;

























































#[path="camera_subjects.rs"]mod camera_subjects;


#[path = "checkpoint_actor_common.rs"]
mod checkpoint_actor_common;

#[path = "checkpoint_player_stride.rs"]
mod checkpoint_player_stride;

#[path = "checkpoint_enemy_actor.rs"]
mod checkpoint_enemy_actor;

#[path = "checkpoint_objects.rs"]
pub(crate) mod checkpoint_objects;

#[path="checkpoint_actor_names.rs"]
mod checkpoint_actor_names;

#[path="checkpoint_props.rs"]
mod checkpoint_props;




















#[path="ordinary_players.rs"]
mod ordinary_players;

#[path="npc_player_roster.rs"]
mod npc_player_roster;
#[path="npc_player_query.rs"]
mod npc_player_query;

