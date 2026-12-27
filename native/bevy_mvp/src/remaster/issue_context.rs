//!Searchable diagnostic context; complete resumable checkpoints live in bounded
//!private disk slots. This versioned JSON contains context and receipt metadata,
//!not the serialized game state.
use crate::game::{PlayerIntents, PlayerSlot};
use super::super::AttackClip;
use super::{
    ActorSlot, BikeActor, Body, CameraHeading, CombatDirector, ComboState, DevStart, EnemyBrain,
    EnemyDeath, EnemyEquipment, EnemyReaction, Fighter, IssueCheckpoints, MountedRider, Player,
    PlayerEquipment, PlayerHeading, PlayerLives, PlayerStride, Prop, SimulationPose,
    StageRun, TargetSelection, WorldCollision, WorldItems,
};
use crate::{
    content::{CharacterId, StageBlueprint},
    modern_controls::ModernControlsSettings,
};
use bevy::prelude::*;
use serde_json::{json, Value};
#[path="camera_issue_context.rs"]
mod camera_render_diagnostics;

fn player_content_context(world:&World)->Value {
    let identity=|player:fighting_force_pc_core::pc_player_character::PcPlayerCharacter|
        json!({"source_kind":player.index(),"name":format!("{player:?}")});
    json!({
        "loaded":world.get_resource::<crate::player_content::LoadedPlayerContent>().map(|loaded|{
            let hex=loaded.revision().0.iter().map(|byte|format!("{byte:02x}")).collect::<String>();
            json!({"stage":loaded.stage().as_str(),"selected_fighter":identity(loaded.player()),
                "revision":{"algorithm":"blake3","hex":hex}})
        }),
        "selected_player":world.get_resource::<crate::content::SelectedPlayer>().map(|selected|identity(selected.0)),
        "motion_profile":world.get_resource::<crate::content::MotionProfile>().map(|profile|identity(profile.player_character()))
    })
}

fn body_context(body: &Body) -> Value {
    json!({"world_metres":[body.position.x,body.position.y],
        "source_fixed":{"x":body.source_position.x,"z":body.source_position.z},
        "velocity_world":[body.velocity.x,body.velocity.y],"separation_radius":body.separation_radius})
}
fn progress_context(progress: &crate::stage_flow::StageProgress) -> Value {
    use crate::stage_flow::StageProgress::*;
    match progress {
        WaitingForEnemies => json!({"kind":"waiting_for_enemies"}),
        Spawning(s) => {
            json!({"kind":"spawning","wave_index":s.wave_index,"next_spawn":s.next_spawn,"delay_remaining":s.delay_remaining})
        }
        WaitingForSequence { wave_index } => {
            json!({"kind":"waiting_for_sequence","wave_index":wave_index})
        }
        WaitingForGate { wave_index } => json!({"kind":"waiting_for_gate","wave_index":wave_index}),
        WaitingForHall { wave_index } => json!({"kind":"waiting_for_hall","wave_index":wave_index}),
        StageStartTimer {
            elapsed,
            installed_at_tick,
        } => {
            json!({"kind":"stage_start_timer","elapsed":elapsed,"installed_at_tick":installed_at_tick})
        }
        StageStartLocked => json!({"kind":"stage_start_locked"}),
        Stage13FinalHallLock => json!({"kind":"stage13_final_hall_lock"}),
        Stage13Endpoint => json!({"kind":"stage13_endpoint"}),
        Finishing { elapsed, exit_open } => {
            json!({"kind":"finishing","elapsed":elapsed,"exit_open":exit_open})
        }
        ClearRequested { exit_open } => json!({"kind":"clear_requested","exit_open":exit_open}),
        SourceCallbackPending { address } => {
            json!({"kind":"source_callback_pending","address":address})
        }
    }
}
fn item_context(slot: usize, item: &super::super::world_items::WorldItem) -> Value {
    json!({"slot":slot,"model_id":item.model_id,"location":format!("{:?}",item.location),
        "source_position_fixed":[item.position.x,item.y_fixed,item.position.z],"heading":item.heading,
        "uses":item.use_count,"bounce_count":item.bounce_count,
        "free_motion":item.free_motion.map(|motion|json!({"speed":motion.speed(),"tilt_angle":motion.tilt_angle(),"owner_slot":motion.owner_slot(),"vertical_speed":motion.vertical_speed()})),
        "missile":item.missile.map(|m|json!({"model_id":m.model_id,"position_fixed":m.position,
            "heading":m.heading,"pitch":m.pitch,"speed":m.speed,"vertical_speed":m.vertical_speed,
            "target_actor_slot":m.target_actor,"owner_slot":m.owner})),
        "smoke":item.smoke.map(|s|json!({"fall_phase":s.fall_phase})),
        "scene_debris":item.scene_debris.map(|state|format!("{state:?}")),
        "source_spawn":item.source_spawn.map(|s|json!({"y_fixed":s.y_fixed,"heading":s.heading,
            "field_12":s.field_12,"field_18":s.field_18,"field_20":s.field_20,"field_22":s.field_22}))})
}

fn sequence_command_context(
    command: &fighting_force_pc_core::pc_scripted_sequence::SequenceCommand,
) -> Value {
    use fighting_force_pc_core::pc_scripted_sequence::SequenceCommand::*;
    match command {
        HelicopterApproach { target, parameter } => {
            json!({"kind":"helicopter_approach","target":target,"parameter":parameter})
        }
        HelicopterRetarget { target } => json!({"kind":"helicopter_retarget","target":target}),
        TruckDeparture => json!({"kind":"truck_departure"}),
    }
}
fn grapple_context(world: &World) -> Value {
    grapple_context_for_owner(world, PlayerSlot::FIRST)
}
fn grapple_context_for_owner(world: &World, owner: PlayerSlot) -> Value {
    use crate::game::player_grapple::GrapplePhase::*;
    world.get_resource::<super::PlayerGrapple>().and_then(|g|g.active_for(owner)).map_or(Value::Null,|g| {
        let phase=match g.phase {
            Reaching=>json!({"kind":"reaching"}),Holding=>json!({"kind":"holding"}),
            NeutralRelease {recovery_at}=>json!({"kind":"neutral_release","recovery_at":recovery_at}),
            RearRelease {until_tick}=>json!({"kind":"rear_release","until_tick":until_tick}),
        };
        json!({"target_slot":g.slot.0,"phase":phase,"attachment":format!("{:?}",g.attachment),"holder_holds_victim":g.attachment.holder_holds_victim(),"victim_is_held":g.attachment.victim_is_held(),"selected_tick":g.selected_tick,"phase_tick":g.phase_tick,"completed_repeats":g.completed_repeats,"escape_remaining":g.escape_remaining,"escaping":g.escaping,"skip_follow_tick":g.skip_follow_tick})
    })
}

fn collision_context(world: &World) -> Value {
    let Some(collision) = world.get_resource::<WorldCollision>() else {
        return Value::Null;
    };
    let run = world.get_resource::<StageRun>();
    let gates = world
        .iter_entities()
        .filter_map(|entity| entity.get::<Prop>())
        .map(|prop| (prop.collision_order, prop.collision_code));
    match collision.active_shapes(
        run.is_some_and(|r| r.exit_barrier_open()),
        run.is_some_and(|r| r.section == crate::stage_flow::StageSection::GateOpened),
        gates,
    ) {
        Err(error) => {
            json!({"source_record_count":collision.source_collision_count(),"error":error})
        }
        Ok(active) => {
            use fighting_force_pc_core::pc_collision::RuntimeGeometry::*;
            let records=active.runtime_shapes().iter().enumerate().map(|(index,shape)|{
                let geometry=match shape.geometry {
                    Rectangle {min_x,max_x,min_z,max_z}=>json!({"kind":"rectangle","min_x":min_x,"max_x":max_x,"min_z":min_z,"max_z":max_z}),
                    Circle {center_x,center_z,radius}=>json!({"kind":"circle","center_x":center_x,"center_z":center_z,"radius":radius}),
                    OrientedRectangle {center_x,center_z,half_width_x,half_length_z,heading_u16}=>json!({"kind":"oriented_rectangle","center_x":center_x,"center_z":center_z,"half_width_x":half_width_x,"half_length_z":half_length_z,"heading":heading_u16}),
                };
                json!({"index":index,"object_collision_order":collision.object_order_for_projectile_record(index),"gate":shape.collision_gate,"geometry":geometry})
            }).collect::<Vec<_>>();
            let rails=world.get_resource::<super::super::rail_weapon::ExtractedRails>();
            let regions=collision.extraction_regions().iter().map(|region|json!({
                "map_record":region.map_record,"bounds":region.bounds,"heading":region.heading,
                "mpd_offset":region.source_mpd_offset,"scene_slot":region.source_scene_slot,"original_model":region.model,
                "current_model":rails.map_or(region.model,|rails|rails.model(region)),
                "object_position_fixed":[region.object_position.x,region.object_position.z],
            })).collect::<Vec<_>>();
            json!({"source_record_count":collision.source_collision_count(),"records":records,
                "extraction_owner_present":rails.is_some(),"extraction_regions":regions})
        }
    }
}

/// No state mutation or file I/O. The report writer chooses where this JSON is
/// persisted. Missing optional resources are represented as null, not panics.
pub fn issue_context(world: &World) -> Value {
    let mut actors = Vec::new();
    let mut props = Vec::new();
    for entity in world.iter_entities() {
        if let Some(slot) = entity.get::<ActorSlot>() {
            let mut actor = json!({"slot":slot.0,"is_player":entity.contains::<Player>(),
                "vehicle":entity.get::<crate::game::VehicleBrain>().map(|v|json!({"age_ticks":v.age_ticks,"engine_channel_plus_one":v.engine_channel_plus_one,"action_clock":v.motion.source_action_clock(),"fixed_position":v.motion.fixed_position(),"heading":v.motion.heading})),
                "contact_history":entity.get::<crate::actor_contact_history::ActorContactHistory>().map(|c|c.source_word()),
                "elevation_fixed":entity.get::<crate::actor_elevation::ActorElevation>().map(|y|y.source_fixed()),
                "character":entity.get::<CharacterId>().map(|v|format!("{v:?}")),
                "body":entity.get::<Body>().map(body_context),
                "pose":entity.get::<SimulationPose>().map(|p|json!({"clip":p.clip,"frame":p.frame,"vertical_root_fixed":p.vertical_root})),
                "close_attack":entity.get::<crate::vulkan_close_attack::CloseAttackState>().map(|v|json!({"sequence_cursor":v.sequence_cursor,"previous_action":v.previous_action})),
                "pending_npc_reaction":entity.get::<super::super::npc_action_state::PendingNpcReaction>().map(|p|json!({
                    "startup_cleared":p.startup_cleared,"mounted_cleared":p.mounted_cleared,
                    "new_reaction":p.new_reaction.map(|r|json!({"source_slot":r.clip.source_slot(),"progress":format!("{:?}",r.progress),"animated_frame":r.progress.animated_frame(),
                        "owner_slot":r.owner.and_then(|owner|world.get::<ActorSlot>(owner)).map(|s|s.0),"entered_tick":r.entered_tick,
                        "recovery_at":r.recovery_at,"dismounted_height_world":r.dismounted_height}))})),
                "region_trigger":entity.get::<super::super::actor_region_trigger::ActorRegionState>().map(|s|json!({"directions":s.directions,"rail":s.rail.map(|r|json!({"record":r.record,"heading":r.heading})),"lighting":s.lighting})),
                "npc_hit_feedback":entity.get::<super::super::npc_hit_feedback::NpcHitFeedback>().map(|v|json!({"last_victim":v.last_victim.map(|s|s.0),"remaining":v.remaining})),
                "jet_runtime":entity.get::<super::super::jet_native_controller::JetRuntime>().map(|v|json!({"flags":v.flags,"joint_mask":v.joint_mask,"death_age":v.death_age,"defense_ready_at":v.defense_ready_at,"double_swing_requested":v.double_swing_requested})),
                "jet_flight":entity.get::<super::super::jet_native_controller::JetFlightState>().map(|v|json!({"forward_speed_fixed":v.flight.forward_speed,"distance_error":v.flight.distance_error,"hover_until_tick":v.flight.hover_until,"thruster_length_fixed":v.flight.thruster_length})),
                "jet_action":entity.get::<crate::jet_ground_movement::JetActionState>().map(|v|json!({"event_count":v.event_count})),
                "jet_movement":entity.get::<crate::jet_ground_movement::JetMovementState>().map(|v|json!({"default_action":v.default_action,"approach_action":v.approach_action,"next_attack_at":v.next_attack_at,"avoidance_until":v.avoidance_until,"avoidance_marker":v.avoidance_marker})),
                "vulkan_runtime":entity.get::<crate::vulkan_runtime::VulkanRuntime>().map(|v|json!({"flags":v.flags,"joint_mask":v.joint_mask,"event_count":v.event_count,"volley_hits":v.volley_hits,"death_age":v.death_age,"defense_ready_at":v.defense_ready_at,"audio":{"engine":v.audio.engine,"contact":v.audio.contact,"charge":v.audio.charge,"intensity":v.audio.intensity}})),
                "player_contact_counter":entity.get::<crate::vulkan_runtime::PlayerContactCounter>().map(|v|v.0),
                "electrical_contact":entity.get::<crate::vulkan_runtime::ElectricalContactState>().map(|v|json!({"flags":v.flags,"joint_mask":v.joint_mask,"until_tick":v.until_tick})),
                "vulkan_planning":entity.get::<crate::vulkan_planning::VulkanPlanningState>().map(|p|json!({"target":format!("{:?}",p.target),"secondary_claim":p.secondary_claim,"selector":p.selector,"default_action":p.default_action,"approach_action":p.approach_action,"next_attack_at":p.next_attack_at,"avoidance_until":p.avoidance_until,"avoidance_marker":p.avoidance_marker,"close_attack_pending":p.close_attack_pending})),
                "source_action_playback":entity.get::<crate::source_action_playback::SourceActionPlayback>().map(|p|json!({"action":p.action(),"finished":p.finished(),"events":p.events(),"roots_fixed":p.roots(),"pose":p.pose().map(|pose|json!({"clip":pose.clip,"frame":pose.frame,"vertical_root":pose.vertical_root}))})),
                "startup_action":entity.get::<crate::game::EnemyStartupAction>().map(|action|json!({"source_slot":action.slot,"frame":action.frame,"next_frame":action.next_frame,"vertical_root_fixed":action.vertical_root})),
                "heading":entity.get::<PlayerHeading>().map(|h|json!({"index":h.index,"desired":h.contact_state().1}))});
            if let Some(f) = entity.get::<Fighter>() {
                actor["fighter"] = json!({"health":f.health,"maximum_health":f.maximum_health,
                    "hit_total":f.hit_total,"bonus_tokens":f.bonus_tokens,"last_damage_from_slot":f.last_damage_from,
                    "stats":{"attack":f.stats.attack,"defense":f.stats.defense},"facing":[f.facing.x,f.facing.y],
                    "stagger":f.stagger,"attack":f.attack.map(|a|json!({"kind":format!("{:?}",a.kind),
                        "clip":match a.clip {AttackClip::Named(name)=>json!({"name":name}),AttackClip::SourceSlot(slot)=>json!({"source_slot":slot}),AttackClip::SelectedHold(slot)=>json!({"selected_hold_slot":slot})},
                        "suit_strike":a.suit_strike,"frame":a.frame,"duration":a.duration,"event_count":a.event_count}))});
            }
            if let Some(s) = entity.get::<PlayerStride>() {
                actor["stride"] = json!({"frame":s.frame,"stand_frame":s.stand_frame,"moving":s.moving,
                    "running":s.running,"turn_frame":s.turn_frame,"jump_frame":s.jump.map(|j|j.frame),
                    "special_speed":s.special_speed,
                    "completed_attack":s.completed_attack.map(|clip|format!("{clip:?}")),"last_root":{"lateral":s.last_root.lateral,"forward":s.last_root.forward},
                    "reaction":s.reaction.map(|r|json!({"clip":r.clip.name(),"source_slot":r.clip.source_slot(),
                        "owner_slot":r.owner_slot,"frame":r.frame,"entered_tick":r.entered_tick}))});
            }
            if let Some(e) = entity.get::<PlayerEquipment>() {
                actor["equipment"] = json!({"left_item_slot":e.left,"right_item_slot":e.right,
                    "right_model":e.right_model,"pending_item_slot":e.pending,
                    "wrench":e.wrench.map(|a|json!({"region":a.region,"frame":a.frame,"committed":a.committed})),
                    "pickup":e.animation.map(|a|json!({"clip":a.clip,"slot":a.slot,"frame":a.frame,"selected_tick":a.selected_tick})),
                    "held_action":e.held_action.map(|a|json!({"clip":a.clip,"frame":a.frame,"selected_tick":a.selected_tick,
                        "shot_pending":a.shot_pending,"event_count":a.event_count}))});
                //Report-time eligibility is separate from the earlier input decision.
                //Use the live selected fighter and source first-slot selector so a
                //pickup complaint retains the candidate without changing gameplay.
                if let (Some(items),Some(collision),Some(body),Some(heading),Some(character))=(
                    world.get_resource::<WorldItems>(),world.get_resource::<WorldCollision>(),
                    entity.get::<Body>(),entity.get::<PlayerHeading>(),entity.get::<CharacterId>()) {
                    actor["pickup_selection_at_report"] = match items.nearby_for_character(
                        collision.executable(),body.source_position,heading.index,e.left,e.right,*character) {
                        Ok(slot)=>json!({"source_function":"00432430","candidate_slot":slot,
                            "candidate":slot.and_then(|slot|items.slots.get(slot).map(|item|item_context(slot,item)))}),
                        Err(error)=>json!({"source_function":"00432430","error":error}),
                    };
                }
            } else if let Some(e) = entity.get::<EnemyEquipment>() {
                actor["equipment"] = json!({"left_item_slot":e.left,"right_item_slot":e.right});
            }
            if let Some(b) = entity.get::<EnemyBrain>() {
                actor["ai"] = json!({"source_type":b.source_type,"kind":format!("{:?}",b.kind),
                    "spawn_grace_remaining":b.spawn_grace_remaining,"claim":format!("{:?}",b.claim),
                    "target":b.target.map(|t|match t {crate::game::enemy_targeting::EnemyTarget::Player(slot)=>json!({"kind":"player","slot":slot}),
                        crate::game::enemy_targeting::EnemyTarget::Item(slot)=>json!({"kind":"item","slot":slot})}),
                    "pickup":b.pickup.map(|a|json!({"slot":a.source_slot(),"phase":format!("{:?}",a.phase),"item_slot":a.item_slot,"frame":a.frame})),
                    "heading_index":b.heading_index,"motion":format!("{:?}",b.motion),"motion_frame":b.motion_frame,
                    "motion_clip":b.motion_clip(),"birth_frame":b.birth_frame,"birth_turn_frame":b.birth_turn_frame,
                    "attack_chance":b.attack_chance,"attack_retry_at":b.attack_retry_at,"melee_profiles":b.melee_profiles,
                    "melee_selector":b.melee_selector,"reverse_step_until":b.reverse_step_until,
                    "contact_recovery":b.contact_recovery,"dizzy_recovery":b.dizzy_recovery,
                    "weapon_phase":b.weapon_phase.map(|w|{let (clip,frame)=w.clip_and_frame();json!({"clip":clip,"frame":frame})})});
            }
            if let Some(intent)=entity.get::<crate::actor_turn_intent::ActorTurnIntent>(){actor["turn_intent"]=json!({"desired_heading":intent.desired_heading()});}
            actor["contact_grace_remaining"]=entity.get::<crate::player_contact_grace::PlayerContactGrace>().map(|grace|json!(grace.remaining())).unwrap_or(Value::Null);
            if let Some(audio)=entity.get::<super::super::player_action_audio::PlayerActionAudio>(){
                actor["action_audio"]=json!({"slide_loop_handle":audio.slide_loop_handle()});
            }
            if let Some(carry)=entity.get::<super::super::actor_carry_state::ActorCarryState>(){
                actor["carry_state"]=json!({"mode":carry.mode,"local_x":carry.offset.local_x,"local_z":carry.offset.local_z,"previous_player_action":carry.previous_player_action});
                actor["ground_jump"]=carry.ground_jump.map(|arc|json!({"midpoint":arc.midpoint,
                    "distance":arc.distance,"duration":arc.duration,
                    "attack_frame":entity.get::<Fighter>().and_then(|fighter|fighter.attack)
                        .filter(|attack|matches!(attack.clip,super::super::AttackClip::Named("JUMPS1")))
                        .map(|attack|attack.frame)})).unwrap_or(serde_json::Value::Null);
            }
            if let Some(c) = entity.get::<ComboState>() {
                actor["combo"] = json!({"cursor":c.cursor,"ready_at":c.ready_at});
            }
            if let Some(playback)=entity.get::<super::super::scripted_movement_owner::ScriptedActorPlayback>(){
                actor["swing_marker"]=entity.get::<crate::actor_swing_marker::ActorSwingMarker>().map(|marker|json!({"double_swing_requested":marker.double_swing_requested})).unwrap_or(Value::Null);
                actor["ordinary_drop"]=entity.get::<super::super::ordinary_airborne_drop::OrdinaryDropState>()
                    .map(|state|json!({"velocity":state.velocity,"linked_item":state.linked_item})).unwrap_or(Value::Null);
                actor["scripted_playback"]=json!({"action":playback.action(),"next_frame":playback.next_frame(),"roots":playback.roots(),"skeleton_angles":playback.skeleton_angles()});
            }
            if let Some(r) = entity.get::<EnemyReaction>() {
                actor["reaction"] = json!({"clip":r.clip.name(),"source_slot":r.clip.source_slot(),"progress":format!("{:?}",r.progress),"animated_frame":r.progress.animated_frame(),
                    "owner_slot":r.owner.and_then(|owner|world.get::<ActorSlot>(owner)).map(|s|s.0),"entered_tick":r.entered_tick,"recovery_at":r.recovery_at,
                    "dismounted_height_world":r.dismounted_height});
            }
            if let Some(d) = entity.get::<EnemyDeath>() {
                actor["death"] = json!({"counter":d.counter,"entered_tick":d.entered_tick});
            }
            if let Some(m) = entity.get::<MountedRider>() {
                actor["mounted"] = json!({"bike_slot":m.bike_slot.0});
            }
            if let Some(b) = entity.get::<BikeActor>() {
                actor["region_trigger"]=entity.get::<super::super::actor_region_trigger::ActorRegionState>().map(|s|json!({"directions":s.directions,"rail":s.rail.map(|r|json!({"record":r.record,"heading":r.heading})),"lighting":s.lighting})).unwrap_or(Value::Null);
                actor["bike_integrity"]=entity.get::<super::super::bike_integrity::BikeIntegrity>().map(|integrity|json!({"current":integrity.current_integrity(),"maximum":integrity.maximum_integrity(),"defense":integrity.defense(),"accumulated_hit":integrity.accumulated_hit(),"last_damage_from":integrity.last_damage_from()})).unwrap_or(Value::Null);
                actor["npc_hit_feedback"]=entity.get::<super::super::npc_hit_feedback::NpcHitFeedback>().map(|v|json!({"last_victim":v.last_victim.map(|s|s.0),"remaining":v.remaining})).unwrap_or(Value::Null);
                actor["bike_audio"]=entity.get::<super::super::bike_audio::BikeAudioState>().map(|s|json!({"engine":s.engine_channel_plus_one,"secondary":s.secondary_channel_plus_one,"turn":s.turn_channel_plus_one})).unwrap_or(Value::Null);
                actor["bike_profile"]=entity.get::<super::super::bike_profile::BikeProfileState>().map(|s|json!({"selector":s.selector,"sequence_cursor":s.sequence_cursor})).unwrap_or(Value::Null);
                actor["bike_contact_credit"]=entity.get::<crate::bike_contact_credit::BikeContactCredit>().map(|s|json!(s.credit())).unwrap_or(Value::Null);
                actor["bike"] = json!({"rider_slot":b.rider_slot.0,"motion":format!("{:?}",b.motion)});
            }
            actors.push(actor);
        }
        if let Some(p) = entity.get::<Prop>() {
            use crate::object_contact::ContactShape;
            let shape = match &p.attack_shape {
                ContactShape::Rectangle { min, max } => {
                    json!({"kind":"rectangle","min":min,"max":max})
                }
                ContactShape::OrientedRectangle {
                    center,
                    half,
                    sine,
                    cosine,
                } => {
                    json!({"kind":"oriented_rectangle","center":center,"half":half,"sine":sine,"cosine":cosine})
                }
            };
            props.push(json!({"mpd_offset":p.source_mpd_offset,"collision_order":p.collision_order,
                "kind":format!("{:?}",p.kind),"model_id":p.model_id,"health":p.health,"collision_code":p.collision_code,
                "source_position_fixed":[p.source_position.x,p.bounce_y_fixed,p.source_position.z],"heading":p.source_heading,
                "stage21_motion":p.stage21_motion.map(|m|json!({"start_tick":m.start_tick,"speed":m.speed,"movement_channel_plus_one":m.movement_channel_plus_one,"engine_channel_plus_one":m.engine_channel_plus_one})),
                "jeep_response":p.jeep_body.map(|state|json!({"field_16":state.object_field_16,"field_20":state.object_field_20})),
                "attack_shape":shape,"impact_ticks":p.impact_ticks,"smoke_ticks":p.smoke_ticks,
                "tilt_angle":p.tilt_angle,"roll_angle":p.roll_angle,"traffic_speed":p.traffic_speed,
                "gate":p.gate_motion.map(|g|json!({"origin_fixed":[g.origin.x,g.origin.z],"hit_timer":g.hit_timer,
                    "base_x":g.base_x,"base_z":g.base_z,"angle":g.angle,"extra_timer":g.extra_timer})),
                "parked_wheels":p.parked_wheels.map(|w|json!({"model":w.model,"position":w.position,"yaw":w.orientation.yaw,"pitch":w.orientation.pitch,"roll":w.orientation.roll})),"car_alarm_sound":p.car_alarm_sound,"car_frame":p.car_frame.map(|s|json!({"phase":s.phase,"sound_timer":s.sound_timer})),"vehicle_body":p.vehicle_body.map(|v|json!({"body_vertical_speed":v.body_vertical_speed,"body_phase":v.body_phase,"body_channel_plus_one":v.body_channel_plus_one,"following_model":v.following_model,"following_position":v.following_position,"following_heading":v.following_heading,"following_sound_channel":v.following_sound_channel})),"car_wreck":p.car_wreck.map(|s|json!({"vertical_speed":s.vertical_speed})),"car_phase":p.car_phase.map(|v|format!("{v:?}"))}));
        }
    }
    actors.sort_by_key(|a| a["slot"].as_u64().unwrap_or(u64::MAX));
    props.sort_by_key(|p| p["collision_order"].as_u64().unwrap_or(u64::MAX));
    let stage=world.get_resource::<StageRun>().map(|r| {
        let s=r.scripted_sequence.state;
        json!({"tick":r.ticks,"wave_index":r.wave,"kills":r.kills,"started":r.started,
            "section":format!("{:?}",r.section),"progress":progress_context(&r.progress),
            "effect_frames":r.prop_effect_frames,"shake":r.prop_shake,"last_object_contact_side":r.last_object_contact_side,
            "sequence":{"active":s.active,"timer":s.timer,"script_locked":s.script_locked,"pitch_override":s.pitch_override,
                "stage_phase":s.stage_phase,"flight_target":s.flight_target,"camera_point":s.camera_point,"flight_parameter":s.flight_parameter,
                "army_truck_slot":r.scripted_sequence.army_truck,"helicopter_slot":r.scripted_sequence.helicopter,
                "truck_model":r.sequence_truck_model,"queued_commands":r.sequence_commands.iter().map(sequence_command_context).collect::<Vec<_>>(),
                "flight_response":{"altitude":r.scripted_sequence.flight_response.altitude,"yaw":r.scripted_sequence.flight_response.yaw}}})
    });
    let enemy_grab = world.get_resource::<crate::game::enemy_grab::EnemyGrab>().and_then(|g|g.pair_for_victim(crate::game::PlayerSlot::FIRST).copied()).map(|pair| {
            let action = |a: crate::game::enemy_grab::PairedAction| json!({
                "slot":a.slot,"frame":a.frame,"callback_timer":a.callback_timer,"selected_tick":a.selected_tick,"local_forward_offset":a.local_forward_offset
            });
            json!({"holder_slot":pair.holder.0,"actor_type":pair.actor_type,"attachment":format!("{:?}",pair.attachment),"holder_holds_victim":pair.attachment.holder_holds_victim(),"victim_is_held":pair.attachment.victim_is_held(),
                "holder_action":pair.holder_action.map(action),"victim_action":pair.victim_action.map(action)})
        });
    let enemy_grab_pairs = world.get_resource::<crate::game::enemy_grab::EnemyGrab>().map(|g|g.iter().map(|pair| {
            let action = |a: crate::game::enemy_grab::PairedAction| json!({
                "slot":a.slot,"frame":a.frame,"callback_timer":a.callback_timer,"selected_tick":a.selected_tick,"local_forward_offset":a.local_forward_offset
            });
            json!({"victim_slot":pair.victim.index(),"holder_slot":pair.holder.0,"actor_type":pair.actor_type,"attachment":format!("{:?}",pair.attachment),"holder_holds_victim":pair.attachment.holder_holds_victim(),"victim_is_held":pair.attachment.victim_is_held(),
                "holder_action":pair.holder_action.map(action),"victim_action":pair.victim_action.map(action)})
        }).collect::<Vec<_>>());
    let mut context=json!({"schema_version":1,"scope":"diagnostic_context_not_restart_save",
        "full_snapshot":super::checkpoint_controller::diagnostic_context(world),
        "unbound_actor_pose_slots":world.get_resource::<super::super::actor_pose_pool::ActorPosePool>().map(|pool|(0..8u8).filter_map(|slot|pool.retained(ActorSlot(slot)).map(|cache|json!({"slot":slot,"angles":cache.latent_angles().as_slice()}))).collect::<Vec<_>>()),
        "action_metadata":world.get_resource::<crate::character_visual::CharacterAssets>().map(|assets|assets.saved_action_metadata()),
        "stage_id":world.get_resource::<StageBlueprint>().map(|s|s.stage_id.as_str()),
        "phase":world.get_resource::<State<super::GamePhase>>().map(|s|format!("{:?}",s.get())),
        "scene_update_order":world.get_resource::<crate::game::scene_update_order::SceneUpdateOrder>().map(|order|json!({
            "stage":order.stage().as_str(),"live_slots":order.len(),"bindings":order.bindings().iter().map(|binding|json!({
                "slot":binding.slot.index(),"origin":format!("{:?}",binding.origin),"owner":binding.owner.map(|owner|format!("{owner:?}")),
            })).collect::<Vec<_>>() })),
        "stage":stage,"actors":actors,"props":props,
        "items":world.get_resource::<WorldItems>().map(|p|p.slots.iter().enumerate().map(|(slot,item)|item_context(slot,item)).collect::<Vec<_>>()),
        "audio":audio_context(world),
        "effects":world.get_resource::<crate::game::world_effects::WorldEffects>().map(|effects|json!({
            "impact_points":effects.impact_points().iter().map(|point|json!({
                "slot":point.slot,"kind":point.kind,"position_fixed":point.position,"age":point.age
            })).collect::<Vec<_>>(),
            "explosions":effects.explosion_sprites().iter().map(|e|json!({
                "slot":e.slot,"model":e.model_id,"position_fixed":e.position,"age":e.age
            })).collect::<Vec<_>>(),
            "point_sprites":effects.debris_sprites().iter().map(|e|json!({
                "slot":e.slot,"model":e.model_id,"position_fixed":e.position,"age":e.age
            })).collect::<Vec<_>>(),
            "ground_blasts":effects.blasts().iter().map(|e|json!({
                "slot":e.slot,"position_fixed":e.position,"age":e.age
            })).collect::<Vec<_>>()
        })),
        "sky_presentation":world.get_resource::<crate::sky_visual::SkyPresentationState>().map(|s|json!({"aircraft_scroll":s.aircraft_scroll,"optional_distance_fog":"native_unfogged"})),
        "camera":world.get_resource::<CameraHeading>().map(|c|{let p=c.pose();json!({"offset_fixed":p.offset,"yaw":p.yaw,"pitch":p.pitch,"movement_heading":c.current,"distance_input":c.distance_input})}),
        "shared_stage_audio":world.get_resource::<super::super::vulkan_bootstrap::SharedStageAudio>().map(|s|json!({
            "stage_index":s.started_for,"engine":s.audio.engine,"intensity":s.audio.intensity,
            "contact":s.audio.contact,"charge":s.audio.charge})),
        "combat":world.get_resource::<CombatDirector>().map(|c|json!({"rng_state":c.rng_state(),"claim_capacity":c.claim_capacity()})),
        "menu":crate::modern_menu::diagnostic(world),
        "report_input":super::super::issue_reporting::input_context(world),
        "god_mode":world.get_resource::<DevStart>().map(|d|d.god_mode),
        "modern_controls":world.get_resource::<ModernControlsSettings>().map(|s|json!({"enabled":s.enabled,"walk_speed_scale":s.walk_speed_scale,"run_speed_scale":s.run_speed_scale})),
        "cryo_chambers":world.get_resource::<crate::cryo_chamber_host::CryoChamberRuntime>().map(|h|json!({
            "opening":h.opening.amount,"chambers":h.chambers.iter().map(|(slot,c)|json!({"source_slot":slot,"position":c.position,"primary_voice":c.primary_voice,"secondary_voice":c.secondary_voice,"retired":c.retired})).collect::<Vec<_>>() })),
        "stage72_motion":world.get_resource::<crate::stage72_motion::Stage72MotionHost>().map(|h|json!({
            "speed":h.motion.speed,"environment_offset":h.motion.environment_offset,
            "accumulated_travel":h.motion.accumulated_travel,"ambient_countdown":h.ambient_countdown})),
        "post_game":world.get_resource::<crate::post_game_host::PostGameHost>().map(|h|
            h.diagnostic_state(world.get_resource::<crate::post_game_host::PostGameScreen>())),
        "lives":world.get_resource::<PlayerLives>().map(|bank|{let l=bank.get(crate::game::PlayerSlot::FIRST);json!({"remaining":l.remaining,"score":l.score,"next_life_score":l.next_life_score,"dying":l.is_dying(),"actor_removed":l.actor_removed()})}),
        "intent":world.get_resource::<PlayerIntents>().map(|intents|intents.get(PlayerSlot::FIRST)).map(|i|json!({"movement":[i.movement.x,i.movement.y],"sprint":i.sprint,
            "camera_distance_held":i.camera_distance_held,"camera_distance_active":i.camera_distance_active,"primary_held":i.primary_held,"primary_buffer_expires_at":i.primary_buffer_expires_at,
            "queued_attack":i.queued_attack.map(|a|format!("{a:?}")),"queued_attack_expires_at":i.queued_attack_expires_at,
            "queued_jump":i.queued_jump,"queued_jump_expires_at":i.queued_jump_expires_at})),
        "grapple":grapple_context(world),
        "released_throws":world.get_resource::<super::PlayerGrapple>().map(|g|g.released.values().map(|t|
            json!({"holder_slot":t.holder.index(),"target_slot":t.slot.0,"kind":format!("{:?}",t.kind),"selected_tick":t.selected_tick,
                "callback_timer":t.callback_timer,"recovery_at":t.recovery_at})).collect::<Vec<_>>()),
        "enemy_grab":enemy_grab,
        "player_aim":world.get_resource::<crate::player_aim::PlayerAim>().map(|a|json!({
            "front":a.front,"rear":a.rear,"selected_actor":a.selected.map(|s|s.0),
            "front_error":a.front_error,"rear_error":a.rear_error,"front_distance":a.front_distance,
            "sampled_tick":a.sampled_tick,"scanning_player":a.scanning_player.map(|s|s.0),"source_action_known":a.source_action_known})),
        "action_trails":world.get_resource::<crate::action_trails::ActionTrails>().map(|trails|
            trails.actors.iter().map(|(slot, trail)| json!({"actor_slot":slot,
                "style":format!("{:?}",trail.style),"age":trail.age,"active":trail.active,
                "center_fixed":trail.actor_center_fixed,"vertices":trail.vertices})).collect::<Vec<_>>()),
        "target_selection":world.get_resource::<crate::game::PlayerTargetSelections>().map(|bank| bank.get(crate::game::PlayerSlot::FIRST)).map(|t|json!({"actor_slot":t.slot.map(|s|s.0),"remaining":t.remaining})),
        "collision":collision_context(world),
        "campaign_route":world.get_resource::<crate::campaign_route::CampaignRoute>().map(|r|r.source_byte())});
    context["enemy_grab_pairs"]=json!(enemy_grab_pairs);
    context["player_grapple_pairs"]=Value::Array((0..2).filter_map(|slot| {
        let owner=PlayerSlot::new(slot).expect("fixed diagnostic player slot");
        let mut pair=grapple_context_for_owner(world,owner);
        if pair.is_null(){return None;}
        pair["holder_slot"]=json!(slot);Some(pair)
    }).collect());
    if let Some(audio)=world.get_resource::<super::super::vulkan_bootstrap::SharedStageAudio>() {
        context["shared_stage_audio"]["departing_truck_channel"]=json!(audio.departing_truck_channel);
    }
    context["street_scene_motion"]=Value::Array(world.iter_entities().filter_map(|entity| {
        let prop=entity.get::<Prop>()?;let motion=prop.pimpcar_motion?;
        Some(json!({"entity":entity.id().to_bits(),"model":prop.model_id,"source_mpd_offset":prop.source_mpd_offset,"acceleration_frames":motion.acceleration_frames()}))
    }).collect());
    context["difficulty"] = serde_json::to_value(world.get_resource::<crate::damage::DamageRules>().map(|rules|rules.difficulty())).expect("serializable difficulty");
    context["simulation_pipeline"]=json!({
        "actor_stage":world.get_resource::<super::super::ordinary_actor_capability::ActorControllerPlan>().map(|p|p.stage().as_str()),
        "static_plan":world.get_resource::<super::super::static_frame_pipeline::StaticFramePlan>().map(|p|format!("{p:?}")),
        "stage14_control":world.get_resource::<super::super::stage14_explosion_control::Stage14ControlPlan>().map(|p|format!("{p:?}")),
        "stage15_control":world.get_resource::<super::super::stage15_opening_control::Stage15ControlPlan>().map(|p|format!("{p:?}")),
        "scene_clock_owner":super::super::scene_clock::owner(world).map(|owner|format!("{owner:?}")).unwrap_or_else(|error|format!("unavailable: {error}")),
    });
    context["retained_grapple_victims"]=world.get_resource::<super::PlayerGrapple>().map(|g|serde_json::Value::Array(g.retained_victims.values().map(|p|json!({"holder_slot":p.holder.index(),"target_slot":p.slot.0,"attachment":format!("{:?}",p.attachment),"selected_tick":p.selected_tick,"phase_tick":p.phase_tick,"completed_repeats":p.completed_repeats,"escape_remaining":p.escape_remaining,"escaping":p.escaping,"skip_follow_tick":p.skip_follow_tick})).collect())).unwrap_or(Value::Null);
    context["ordinary_decisions"] = world.get_resource::<crate::telemetry::Telemetry>()
        .map(|telemetry| telemetry.recent_ordinary_decisions()).unwrap_or(Value::Null);
    context["finale"]=crate::finale_host::diagnostic_state(world);
    context["environment_controls"]=serde_json::to_value(world.get_resource::<super::super::actor_environment_suffix::EnvironmentControls>().map(|controls|json!({"stage":controls.stage().as_str(),"sparse_rows":controls.sparse_rows().map(|(mpd,row)|json!({"mpd_offset":mpd,"model":row.model_id,"heading":row.orientation.yaw,"sound_latch":row.initializer.at_1e})).collect::<Vec<_>>()}))).expect("serializable environment_controls diagnostic");
    context["static_scene_rows"]=serde_json::to_value(world.get_resource::<super::super::static_scene_rows::StaticSceneRows>().map(|rows|json!({"stage":rows.stage().as_str(),"rows":rows.rows().map(|(slot,row)|json!({"slot":slot,"model":row.model_id,"position":[row.position.x,row.position.y,row.position.z],"orientation":[row.orientation.yaw,row.orientation.pitch,row.orientation.roll],"initializer":{"16":row.initializer.at_16,"18":row.initializer.at_18,"1a":row.initializer.at_1a,"1c":row.initializer.at_1c,"1e":row.initializer.at_1e,"20":row.initializer.at_20}})).collect::<Vec<_>>()}))).expect("serializable static_scene_rows diagnostic");
    context["actor_frame_geometry"]=serde_json::to_value(world.get_resource::<super::super::cached_actor_geometry::ActorFrameGeometry>().map(|cache|json!({"stage":cache.stage().map(|s|s.as_str()),"prepared_tick":cache.prepared_tick(),"bindings":cache.bindings().map(|(slot,entity,reason,sampled_tick)|json!({"slot":slot.0,"entity":entity.map(|e|e.to_bits()),"reason":format!("{reason:?}"),"sampled_tick":sampled_tick})).collect::<Vec<_>>()}))).expect("serializable actor_frame_geometry diagnostic");
    context["stage21_objects"]=world.get_resource::<crate::stage21_object_host::Stage21ObjectHost>().map(|host|{
        let rows=(0..host.objects.len()).map(|slot|{
            let entity=host.prop_owner(slot);
            let prop=entity.and_then(|entity|world.get::<Prop>(entity));
            match host.view(slot,prop){
                Ok(row)=>json!({"slot":slot,"prop_entity":entity.map(|entity|entity.to_bits()),"model":row.model,"position_fixed":row.position,"heading":row.heading,"pitch":row.pitch}),
                Err(error)=>json!({"slot":slot,"prop_entity":entity.map(|entity|entity.to_bits()),"owner_error":error}),
            }
        }).collect::<Vec<_>>();
        json!({"tick":host.tick,"stage_state":host.stage_state,"script_locked":host.script_locked,"camera_slot":host.camera_slot,"active_car_slot":host.active_car_slot,"rows":rows})
    }).unwrap_or(Value::Null);
    context["retired_guidance_targets"]=world.get_resource::<super::super::world_items::WorldItems>()
        .map(|items|json!(items.retired_guidance_targets().iter().map(|(slot,point)|json!({"slot":slot,"position_fixed":point})).collect::<Vec<_>>())).unwrap_or(Value::Null);
    context["player_content"]=player_content_context(world);
    context["input_devices"]=world.get_resource::<crate::game::InputAssignments>()
        .cloned().unwrap_or_default().diagnostic();
    context["camera_render_diagnostics"]=camera_render_diagnostics::capture(world);
    context
}





fn audio_context(world:&World)->Value{
    let Some(audio)=world.get_resource::<crate::game_audio::GameAudio>()else{return Value::Null};
    let mut state=audio.diagnostic_state();
    if let Some(master)=world.get_resource::<crate::game_audio::MasterAudioGain>(){
        state["master_linear_gain"]=json!(master.0);
        state["zero_master_gain"]=json!(master.0.clamp(0.0,1.0)==0.0);
    }
    if let Some(menu)=world.get_resource::<crate::modern_menu::MenuState>(){
        state["settings_mute"]=json!(menu.settings.mute);
        state["settings_master_volume"]=json!(menu.settings.master_volume);
    }
    state
}

