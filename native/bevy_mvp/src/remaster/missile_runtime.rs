//! Live Bevy host for the PC item-pool missile callback 0040db60.
//! The source-derived core owns motion and request order; ECS owns actors,
//! stage objects, and the shared item pool.

use crate::character_pose::SimulationPose;
use super::{
    ActorSlot, Body, DevStart, Enemy, EnemyBrain, Fighter, Player, PlayerStride, Prop, StageRun,
    TargetHitFeedback,
    projectile_map_contact::{ProjectileMapOutcome, apply_projectile_map_hit},
    hit_reaction::{HitReaction, ReactionClip},
    world_effects::WorldEffects,
    world_items::{EnemyEquipment, ItemLocation, PlayerEquipment, WorldItems},
};
use crate::{
    camera_heading::CameraHeading,
    character_visual::CharacterAssets,
    content::{CharacterId, EnemyKind, MotionProfile},
    enemy_combat::CombatDirector,
    enemy_reaction::{EnemyReaction, EnemyReactionClip},
    enemy_steering,
    player_heading::PlayerHeading,
    stage_flow::StageSection,
    world_collision::WorldCollision,
};
use bevy::prelude::*;
use bevy::ecs::query::QueryData;
use super::vulkan_outgoing::{OutgoingNpc,OutgoingServices,DedicatedNpcState};
use fighting_force_pc_core::{
    pc_attack_object_scan::{self, AttackRecord},
    pc_damage::{DamageInput, apply_damage},
    pc_free_item_actor_contact::{self, FreeItemActor},
    pc_item_projectile_selectors::{ActorHitCandidate, MapHitRecord, select_actor, select_map},
    pc_missile_motion::{MissileCollisionWorld, MissileRequest, MissileState, advance},
    pc_missile_splash::{SplashActor, SplashRequest, splash_contacts},
    pc_object_interactions::WORLD_ITEM_SLOTS,
};

#[path="thrown_object_contact.rs"]
mod thrown_object_contact;

///Same vertical-root interpretation as the canonical pose/joint boundary.
///Dedicated owners below bypass this cache and expose their live roots.
pub(crate) fn pose_root_y(art:&CharacterAssets,character:CharacterId,pose:&SimulationPose)->Result<i32,String>{
    if let Some(root)=pose.vertical_root{return Ok(root)}
    art.clip(character,&pose.clip)?.frames.get(pose.frame).map(|frame|frame.root[0])
        .ok_or_else(||format!("{character:?} missile candidate pose frame is outside its actual ADT"))
}
pub(super) fn projectile_pair_links(slot:ActorSlot,player:&super::player_grapple::PlayerGrapple,enemy:&super::enemy_grab::EnemyGrab)->(i8,i8){
    let p=player.links(slot);let n=enemy.links(slot);
    (p.held_by.or(n.held_by).map_or(-1,|s|s.0 as i8),p.holding.or(n.holding).map_or(-1,|s|s.0 as i8))
}

struct StageMissileCollision<'a> {
    executable: &'a [u8],
    map: &'a [MapHitRecord],
    actors: &'a [ActorHitCandidate; 8],
}

impl MissileCollisionWorld for StageMissileCollision<'_> {
    fn map_record(&mut self, x: i32, z: i32) -> Result<i32, String> {
        select_map(self.executable, x, z, self.map)
    }

    fn actor_slot(&mut self, x: i32, z: i32, missile: &MissileState) -> Result<i32, String> {
        Ok(select_actor(x, z, Some(missile.owner), self.actors))
    }
}

fn empty_actor() -> ActorHitCandidate {
    ActorHitCandidate {
        animation_slot: 0x93,
        root_y: 0,
        height: 0,
        x_fixed: 0,
        z_fixed: 0,
        byte_78: -1,
        byte_7a: -1,
        health: 0,
    }
}

#[derive(QueryData)]
#[query_data(mutable)]
pub struct ItemNpcOwners{
    character:&'static CharacterId,
    pose:Option<&'static SimulationPose>,
    equipment:&'static mut EnemyEquipment,
    startup:Option<&'static super::EnemyStartupAction>,
    pending:&'static mut super::npc_action_state::PendingNpcReaction,
    playback:Option<&'static mut crate::source_action_playback::SourceActionPlayback>,
    vulkan:Option<&'static mut crate::vulkan_runtime::VulkanRuntime>,
    jet:Option<&'static mut crate::jet_ground_movement::JetActionState>,
    jet_runtime:Option<&'static mut super::jet_native_controller::JetRuntime>,
    scripted:Option<&'static mut super::scripted_movement_owner::ScriptedActorPlayback>,
    death:Option<&'static mut crate::enemy_life::EnemyDeath>,
    hit_feedback:&'static mut super::npc_hit_feedback::NpcHitFeedback,
    elevation:&'static mut crate::actor_elevation::ActorElevation,
    mounted:Option<&'static super::MountedRider>,
}
///Borrow each real component once. New structural death state stays in its
///same-frame cell; existing reaction/death components are mutated in place.
#[derive(bevy::ecs::system::SystemParam)]
pub struct ItemWorldServices<'w,'s>{
    player:PlayerActors<'w,'s>,
    enemies:EnemyActors<'w,'s>,
    props:Query<'w,'s,&'static mut Prop>,
    npc_owners:Query<'w,'s,ItemNpcOwners,With<Enemy>>,
    histories:Query<'w,'s,&'static mut crate::actor_contact_history::ActorContactHistory>,
    bikes:Query<'w,'s,&'static mut super::BikeActor,Without<Enemy>>,
    player_projection:PlayerProjection<'w,'s>,
    bike_ids:Query<'w,'s,(Entity,&'static ActorSlot),With<super::BikeActor>>,
    bike_projection:BikeProjection<'w,'s>,
    frame_geometry:Option<Res<'w,super::cached_actor_geometry::ActorFrameGeometry>>,
    target_bodies:Query<'w,'s,(&'static ActorSlot,&'static Body)>,
    rules:Res<'w,crate::damage::DamageRules>,
    lives:ResMut<'w,crate::player_life::PlayerLives>,
    grapple:ResMut<'w,super::player_grapple::PlayerGrapple>,
    enemy_grab:ResMut<'w,super::enemy_grab::EnemyGrab>,
}

type PlayerActors<'w,'s>=Query<'w,'s,(Entity,&'static mut Fighter,&'static Body,&'static mut PlayerHeading,
    &'static mut PlayerStride,&'static mut PlayerEquipment,Option<&'static SimulationPose>),With<Player>>;
type EnemyActors<'w,'s>=Query<'w,'s,(Entity,&'static mut Fighter,&'static Body,&'static mut EnemyBrain,
    &'static ActorSlot,Option<&'static mut EnemyReaction>),(With<Enemy>,Without<Player>)>;
type BikeProjection<'w,'s>=Query<'w,'s,(&'static Body,&'static mut super::scripted_movement_owner::ScriptedActorPlayback,
    &'static crate::actor_elevation::ActorElevation,&'static mut super::bike_integrity::BikeIntegrity),
    (With<super::BikeActor>,Without<Enemy>,Without<Player>)>;
type PlayerProjection<'w,'s>=Query<'w,'s,(&'static CharacterId,&'static crate::actor_elevation::ActorElevation,&'static crate::player_contact_grace::PlayerContactGrace),
    (With<Player>,Without<Enemy>)>;
#[path="item_players.rs"]
mod item_players;
#[path="grenade_host.rs"]
mod grenade_host;

/// Runs joined item callbacks in original item-pool slot order.
/// Splash damage and stage-object mutation follow the verified callback
/// order. Several visual/audio effects remain.
pub fn advance_item_pool(
    mut commands: Commands,
    mut run: ResMut<StageRun>,
    runtime: (Res<DevStart>, Option<ResMut<crate::scripted_object_runtime::SequenceObjects>>,
        Option<Res<crate::stage_encounter_content::HoverBikeRiderContent>>,
        ResMut<super::ActorSlots>, ResMut<super::ActorNameRegistry>,
        Query<&ActorSlot, With<Player>>),
    stage: Res<super::super::content::StageBlueprint>,
    mut collision: ResMut<WorldCollision>,
    camera: Res<CameraHeading>,
    characters: Res<CharacterAssets>,
    motion: crate::character_pose::PoseMotionParams,
    mut items: ResMut<WorldItems>,
    mut effects: ResMut<WorldEffects>,
    mut combat: ResMut<CombatDirector>,
    mut feedback: TargetHitFeedback,
    actors:ItemWorldServices,
) {
    let ItemWorldServices{mut player,mut enemies,mut props,mut npc_owners,mut histories,mut bikes,player_projection,bike_ids,mut bike_projection,frame_geometry,target_bodies,rules,mut lives,mut grapple,mut enemy_grab}=actors;
    let mut pending_deaths=std::collections::HashMap::<Entity,Option<crate::enemy_life::EnemyDeath>>::new();
    let (dev, mut sequence_objects, rider_content, mut actor_slots, mut actor_names, player_slots) = runtime;
    if !items.slots.iter().any(|item| {
        item.is_ground_consumable() || matches!(item.model_id,0x1f0|0x1f1|0x200..=0x202) || matches!(
            item.location,
            ItemLocation::Held | ItemLocation::Dropped | ItemLocation::LoosePart | ItemLocation::InFlight | ItemLocation::Smoke
                | ItemLocation::ImpactFlash { .. } | ItemLocation::ScorePopup { .. } | ItemLocation::HoverBike { .. }
        )
    }) {
        return;
    }
    // 0043c090 scans all 64 item records in ascending slot order. A smoke
    // record allocated into a later free slot during this pass updates now;
    // one allocated into an earlier slot waits for the next pass.
    for item_slot in 0..WORLD_ITEM_SLOTS {
        match items.advance_callback_item(item_slot,collision.executable(),camera.current,&mut combat){
            Ok(true)=>continue,
            Ok(false)=>{},
            Err(error)=>{error!("PC registered item callback {item_slot}: {error}");return;}
        }
        let Some(item)=items.slots.get(item_slot)else{continue};
        if let ItemLocation::HoverBike { flight: prior_flight, rider_slot, engine_started } = item.location {
            use fighting_force_pc_core::pc_hover_bike_motion::RiderPose;
            let before = *item;
            let listener = camera.pose();
            let audio_before = fighting_force_pc_core::pc_hover_bike_audio::before_motion(
                collision.executable(),prior_flight.phase,engine_started,
                fighting_force_pc_core::pc_vehicle_audio::ListenerPose {
                    x:listener.offset[0],z:listener.offset[2],heading:listener.yaw as u16,
                },prior_flight.position).expect("source hover-bike spatial audio tables");
            let rider = rider_slot.map(|slot| enemies.iter()
                .find(|(_,_,_,_,actor,_)|actor.0==slot)
                .and_then(|(entity,..)|npc_owners.get(entity).ok())
                .and_then(|owner|owner.scripted)
                .filter(|action|action.action()==0x10d)
                .map_or(RiderPose::OtherAnimation,|action|RiderPose::Deploying{next_frame:action.next_frame()}));
            let flight = items.advance_hover_bike(item_slot, collision.executable(), run.ticks as i32, rider)
                .expect("source hover-bike motion tables");
            if let Some(request) = flight.deploy {
                let Some(content) = rider_content.as_ref() else {
                    items.slots[item_slot] = before;
                    error!("hover-bike deployment has no stage-loaded actor47 content");
                    continue;
                };
                let spawn = content.at(request);
                let point = super::super::world_collision::FixedPoint { x: request.position[0], z: request.position[1] };
                //0042bbb0 chooses the nearest living player; source ties keep
                //the lower slot. Actor-slot order is explicit in the key.
                let target = player.iter().filter(|(_, fighter, ..)| fighter.health > 0)
                    .filter_map(|(entity, _, body, ..)| player_slots.get(entity).ok().map(|slot| (
                        fighting_force_pc_core::pc_collision_math::approximate_distance(
                            point.x, point.z, body.source_position.x, body.source_position.z), slot.0)))
                    .min().map(|(_, slot)| super::enemy_targeting::EnemyTarget::Player(slot));
                if let Some(entity) = super::spawn_arriving_enemy(&mut commands, &spawn, point,
                    target, crate::enemy_claims::ClaimMode::Primary, super::scripted_movement_owner::ArrivalEntry::HoverDeployment, motion.npc_catalog(), &mut actor_slots,
                    &mut items, &mut actor_names) {
                    commands.queue(move |world: &mut World| {
                        let slot = world.get::<ActorSlot>(entity).expect("deployed actor slot").0;
                        world.resource_mut::<WorldItems>().attach_hover_bike_rider(item_slot, slot)
                            .expect("deployed bike remains in shared pool");
                    });
                    run.scripted_sequence.state.script_locked = false;
                    info!("hover-bike item{item_slot} deployed actor47 at {:?}", request.position);
                } else {
                    // Source allocation failure is unchecked. Preserve native
                    //state and retry without silently losing the encounter.
                    items.slots[item_slot] = before;
                    warn!("hover-bike item{item_slot} deployment waits for an actor slot");
                    continue;
                }
            }
            let started = engine_started || prior_flight.phase == fighting_force_pc_core::pc_hover_bike_motion::FlightPhase::Approaching;
            if let ItemLocation::HoverBike { engine_started, .. } = &mut items.slots[item_slot].location {
                *engine_started = started;
            }
            for command in audio_before.into_iter().chain(
                fighting_force_pc_core::pc_hover_bike_audio::after_motion(flight.deploy.is_some(),flight.retired,started)) {
                feedback.sounds.push_vehicle_command(command);
            }
            if let (Some(slot), Some(position)) = (rider_slot, flight.rider_position) {
                let entity = enemies.iter().find(|(_,_,_,_,actor,_)| actor.0 == slot)
                    .map(|(entity,..)| entity);
                if let Some(entity) = entity {
                    commands.queue(move |world: &mut World| {
                        if let Some(mut body) = world.get_mut::<Body>(entity) {
                            body.source_position = super::super::world_collision::FixedPoint { x: position[0], z: position[1] };
                            body.position = body.source_position.world();
                        }
                    });
                }
            }
            continue;
        }
        if item.location == ItemLocation::LoosePart {
            if matches!(item.model_id, 0x48 | 0x49) {
                items.advance_exploded_gate_part(item_slot, collision.executable())
                    .expect("verified gate-fragment callback");
                continue;
            }
            if matches!(item.model_id,0x45 | 0x69 | 0x2d4) {
                items.advance_loose_wheel(item_slot,collision.executable())
                    .expect("verified wheel-part callback");
                continue;
            }
            if !fighting_force_pc_core::pc_item_update_registry::needs_specific_callback(item.model_id)
                .expect("part model has a verified PC callback slot") {
                items.activate_loose_generic(item_slot).expect("source generic part allocation");
            } else { continue; }

        }
        // Activation changes the pool row; read its current location before dispatch.
        let Some(item) = items.slots.get(item_slot) else { continue; };
        let is_grenade=matches!(item.model_id,0x1f0|0x1f1);
        let is_bouncer=matches!(item.model_id,0x200..=0x202)&&matches!(item.location,ItemLocation::Ground|ItemLocation::Dropped|ItemLocation::Held);
        //43C090 dispatches occupied rows regardless of their actor hand alias.
        //Only registry-generic Held rows join this existing slot callback;
        //grenades/bouncers keep their separate single source callback below.
        let is_held_generic=item.location==ItemLocation::Held
            && !fighting_force_pc_core::pc_item_update_registry::needs_specific_callback(item.model_id)
                .expect("held item model has a verified source callback slot");
        if item.location == ItemLocation::Dropped || is_grenade || is_bouncer || is_held_generic {
            if matches!(item.model_id, 0x200..=0x202) {
                // 0043c090 dispatches 0040c4c0 at this exact pool slot.
                // Its bounce sound consumes the shared RNG before the next
                // item or actor callback, so resolve it here, not later.
                let effects = items.advance_bouncer_slot(item_slot, collision.executable())
                    .unwrap_or_else(|error| panic!("PC bottle item {item_slot}: {error}"))
                    .expect("dropped bouncer slot disappeared");
                if let Some(sound) = effects.sound {
                    feedback.sounds.push(sound.id as i32, sound.volume as i32, sound.pitch as i32);
                }
                if let Some(random) = effects.random_bottle_sound {
                    let sound = random.resolve(combat.shared_random_word());
                    feedback.sounds.push(sound.id as i32, sound.volume as i32, sound.pitch as i32);
                }
                continue;
            }
            let active = collision
                .active_shapes(
                    run.exit_barrier_open(),
                    run.section == StageSection::GateOpened,
                    props
                        .iter()
                        .map(|prop| (prop.collision_order, prop.collision_code)),
                )
                .unwrap_or_else(|error| panic!("free-item collision state failed: {error}"));
            let roster = match item_players::Roster::project(&player, &player_slots, &player_projection,
                &motion, &characters, &run, &items, &grapple, &lives)
            {
                Ok(roster) => roster,
                Err(error) => { error!("Item {item_slot} player projection: {error}"); return; }
            };
            let mut possible_actors = Vec::with_capacity(8);
            possible_actors.extend(roster.iter().map(|row| row.actor));
            for (entity, fighter, body, brain, slot, reaction) in enemies.iter() {
                let owned=npc_owners.get(entity).expect("free-item NPC owner components");
                let (action,vertical_root)=if let Some(scripted)=owned.scripted{(scripted.action(),scripted.roots()[0])}
                    else if let Some(playback)=owned.playback{(playback.action(),playback.roots()[0])}
                    else{(super::npc_action_state::action_slot(brain,reaction,owned.startup,Some(owned.pending)),owned.pose.and_then(|pose|pose.vertical_root).unwrap_or(0))};
                possible_actors.push(FreeItemActor {
                    slot: slot.0, kind: brain.source_type,
                    action,
                    grace: brain.spawn_grace_remaining as i16,
                    health: fighter.health as i16,
                    position: [body.source_position.x, body.source_position.z],
                    vertical_sum: vertical_root.wrapping_add(owned.elevation.source_fixed()), loaded: true,
                });
            }
            let contact_executable=collision.executable_handle();
            let mut contact=|event:fighting_force_pc_core::pc_free_item_physics::FreeItemCallback,pool:&mut WorldItems|->Result<i32,String>{
                    let(owner,point,model)=match event{
                        fighting_force_pc_core::pc_free_item_physics::FreeItemCallback::Contact{owner,point,model}=>(owner,point,model),
                        fighting_force_pc_core::pc_free_item_physics::FreeItemCallback::Sound(sound)=>{
                            feedback.sounds.push(sound.id as i32,sound.volume as i32,sound.pitch as i32);
                            return Ok(0);
                        }
                        fighting_force_pc_core::pc_free_item_physics::FreeItemCallback::BottleBreak{fragment_model,position,heading}=>{
                            effects.free_bottle_fragments(fragment_model,position,heading,&mut combat)?;
                            return Ok(0);
                        }
                    };
                    let owner_entity=if let Some(row)=roster.owner(owner){row.entity}else{
                        enemies.iter().find(|(_,_,_,_,slot,_)|i16::from(slot.0)==owner).map(|(entity,..)|entity)
                            .ok_or("dropped item has no live actor contact-history owner")?};
                    let contact={let mut contacts=histories.get_mut(owner_entity).map_err(|_|"dropped-item owner lacks canonical contact history")?;
                        let rows=sequence_objects.as_deref_mut().map(|rows|rows.ordered_rows_mut()).unwrap_or(&mut[]);
                        super::canonical_scene_melee::scan(point,&mut contacts,&collision,&run,rows,props.iter())?};
                    if let Some(hit) = contact {
                        //39440 supplies source point-kind0.391C0 already set
                        //the actual thrower's8000 before this synchronous call.
                        let code=i8::try_from(hit.collision_code).map_err(|_|"thrown callback code exceeds source byte")?;
                        if let Some(side)=hit.oriented_side{run.last_object_contact_side=side;}
                        let result=if matches!(code,0|2|3){0}else{
                            let target=collision.callback_target(hit.record_index).ok_or("selected thrown record lost its actual target")?;
                            let executable=collision.executable_handle();
                            let physical=if let crate::world_collision::CollisionCallbackTarget::AppendedObject{order}=target{
                                props.iter_mut().find(|prop|prop.collision_order==order)
                            }else{None};
                            if let Some(mut prop)=physical {
                                let(mut fighter,heading)=if roster.owner(owner).is_some(){
                                    let(_,fighter,_,heading,_,_,_)=player.get_mut(owner_entity).map_err(|_|"thrown physical callback player absent")?;
                                    (fighter,heading.index)
                                }else{
                                    let(_,fighter,_,brain,_,_)=enemies.iter_mut().find(|(_,_,_,_,slot,_)|i16::from(slot.0)==owner)
                                        .ok_or("thrown physical callback actor absent")?;
                                    (fighter,brain.heading_index)
                                };
                                let stage_index=stage.stage_id.campaign_index().ok_or("thrown callback stage index absent")? as i32;
                                let sequence=sequence_objects.is_some();
                                let special=if prop.model_id==0x30d{
                                    sequence_objects.as_deref().ok_or("thrown truck requires actual initialized scene identity")?
                                        .is_retained_truck(prop.source_mpd_offset)
                                }else{sequence_objects.as_deref().is_some_and(|rows|rows.is_retained_truck(prop.source_mpd_offset))};
                                let fixture=stage.props.iter().find(|source|source.collision_order==prop.collision_order)
                                    .and_then(|source|source.fixture.as_ref());
                                let striker=super::native_map_contact::MapStriker{bonus:&mut fighter.bonus_tokens,heading:heading as i16};
                                let mut services=super::native_map_contact::MapContactServices{
                                    collision:&mut collision,run:&mut run,items:pool,effects:&mut effects,combat:&mut combat,
                                    sounds:&mut feedback.sounds,exe:&executable,camera:camera.current,heading,stage_index,sequence,special,fixture,scene_rows:None};
                                if code==9&&prop.model_id==0x310{
                                    let slot=services.collision.linked_scene_slot(hit.record_index).ok_or("thrown310 selected record lacks actual scene identity")?;
                                    let following=sequence_objects.as_deref_mut().ok_or("thrown310 requires actual ordered scene owner")?
                                        .model310_following_model(slot,prop.source_mpd_offset)?;
                                    super::native_map_contact::dispatch_model310_contact(&mut prop,Some(striker),
                                        [point[0],point[1],point[2],0],following,services)?
                                }else{
                                    if code==22{services.scene_rows=sequence_objects.as_deref_mut().map(|rows|rows.ordered_rows_mut());}
                                    super::native_map_contact::dispatch_contact_with_actor(code,
                                        super::native_map_contact::RecordBinding::PhysicalProp,&mut prop,striker,
                                        [point[0],point[1],point[2],0],services)?
                                }
                            }else{
                                //An independent record or scene-only appended
                                //record must use its own counter/gate/row owner,
                                //never a linked Prop's normalized health.
                                let(position,heading)=if roster.owner(owner).is_some(){
                                    let(_,_,body,heading,_,_,_)=player.get(owner_entity).map_err(|_|"thrown scene callback player absent")?;
                                    (body.source_position,heading.index)
                                }else{
                                    let(_,_,body,brain,_,_)=enemies.iter().find(|(_,_,_,_,slot,_)|i16::from(slot.0)==owner)
                                        .ok_or("thrown scene callback actor absent")?;
                                    (body.source_position,brain.heading_index)
                                };
                                let slot=collision.linked_scene_slot(hit.record_index).ok_or("thrown scene callback lacks actual expanded slot")?;
                                let rows=sequence_objects.as_deref_mut().ok_or("thrown scene callback lacks canonical SequenceObjects")?;
                                if matches!(code,23|24)&&rows.shared_motion_row(slot).is_none(){
                                    return Err("thrown scene callback has competing/unclaimed scene owner".into())
                                }
                                super::native_map_contact::dispatch_scene_rows(code,rows.ordered_rows_mut(),slot,
                                    hit.record_index,&mut collision,[point[0],point[1],point[2],0],
                                    u8::try_from(owner).map_err(|_|"thrown source actor slot exceeds byte")?,position,heading,
                                    super::breakable_panel_response::Services{exe:&executable,camera:camera.current,
                                        run:&mut run,items:pool,effects:&mut effects,combat:&mut combat,sounds:&mut feedback.sounds})?
                            }
                        };
                        if result!=0{return Ok(2)}
                        //A selected zero-return callback still retains8000 and
                        //continues39440's actor scan at this SAME item point.
                    }
                    match pc_free_item_actor_contact::first_actor_contact(owner, point, 1, &possible_actors) {
                        None => Ok(0),
                        Some(slot) => {
                            let (attacker_entity, attacker_stats) = if let Some(row) = roster.owner(owner) {
                                (row.entity, row.stats)
                            } else if owner >= 2 {
                                enemies.iter().find(|(_, _, _, _, actor_slot, _)|
                                    i16::from(actor_slot.0) == owner)
                                    .map(|(entity, fighter, _, _, _, _)| (entity, fighter.stats))
                                    .ok_or_else(|| format!("free item owner {owner} has no actor"))?
                            } else {
                                return Err(format!("PC 00439440 item {model:#x} owner {owner} needs an attacker"));
                            };
                            if let Some(row) = roster.get(usize::from(slot)) {
                                let player_entity = row.entity;
                                let (_,mut fighter,body,mut heading,mut stride,mut equipment,visual)=player.get_mut(player_entity).map_err(|_|"free-item contact lost player")?;
                                let(character,elevation,_)=player_projection.get(player_entity).map_err(|_|"39440 player lacks identity/elevation")?;
                                let kind=character.player_source_kind().ok_or("39440 player bank identity invalid")?;
                                let position=[body.source_position.x,elevation.source_fixed(),body.source_position.z];
                                let hands=super::native_area_contact::player_contact_hands(frame_geometry.as_deref(),player_entity,ActorSlot(slot),*character,kind,visual,position,heading.index,&characters,camera.pose())?;
                                let target=possible_actors.iter_mut().find(|actor|actor.slot==slot).ok_or("39440 selected player absent")?;
                                let mut contacts=histories.get_mut(player_entity).map_err(|_|"39440 player lacks canonical contacts")?;
                                let mut services=OutgoingServices{grapple:None,frame_geometry:frame_geometry.as_deref(),art:&characters,exe:collision.executable(),rules:&rules,camera:camera.pose(),
                                    items:pool,effects:&mut effects,combat:&mut combat,sounds:&mut feedback.sounds,god_mode:dev.god_mode};
                                // 39440 excludes only the thrower. A loose weapon may
                                // strike the other fighter even with unarmed team hits off.
                                let mut npc_attacker = if owner >= 2 {
                                    Some(npc_owners.get_mut(attacker_entity).map_err(|_|"39440 NPC owner feedback absent")?)
                                } else { None };
                                let selected=super::native_area_contact::hit_player_parts(&mut super::native_area_contact::PlayerAreaVictim{
                                    character:*character,slot,action:target.action,
                                    attacker_feedback:npc_attacker.as_mut().map(|npc| &mut *npc.hit_feedback),
                                    player_feedback:roster.owner(owner).map(|p| feedback.target.get_mut(p.seat)),
                                    fighter:&mut fighter,stride:&mut stride,heading:&mut heading,
                                    equipment:&mut equipment,grapple:&mut grapple,contacts:&mut contacts,cached_hands:hands},
                                    owner as u8,attacker_stats,model,point,&mut services,run.ticks,&mut enemy_grab)?;
                                target.health=fighter.health as i16;
                                if let Some(slot)=selected{target.action=slot;}
                                info!("free item slot {item_slot} model {model:#x} hit player kind{kind} from owner {owner}: hp={}",fighter.health);
                                return Ok(1);
                            }
                            if slot < 2 {
                                return Err(format!("PC 00439440 victim slot {slot} has no joined actor"));
                            }
                            let Some((entity,mut fighter,body,mut brain,actor_slot,live_reaction))=enemies.iter_mut().find(|(_,_,_,_,s,_)|s.0==slot)else{return Err(format!("free-item contact lost actor{slot}"))};
                            let mut owned=npc_owners.get_mut(entity).map_err(|_|"free-item victim lacks actual action/equipment owners")?;
                            let mut contacts=histories.get_mut(entity).map_err(|_|"free-item victim lacks canonical contact history")?;
                            let dedicated=if let Some(scripted)=owned.scripted.as_deref_mut(){
                                if owned.playback.is_some(){return Err("free-item victim has two playback owners".into())}
                                Some(DedicatedNpcState::Scripted{playback:scripted})
                            }else if let Some(playback)=owned.playback.as_deref_mut(){
                                match(owned.vulkan.as_deref_mut(),owned.jet.as_deref_mut()){
                                    (Some(runtime),None)=>Some(DedicatedNpcState::Vulkan{playback,runtime}),
                                    (None,Some(counters))=>Some(DedicatedNpcState::Jet{playback,counters,runtime:owned.jet_runtime.as_deref_mut().ok_or("free-item Jet victim lacks actual lifecycle owner")?}),
                                    _=>return Err("free-item victim playback lacks its typed controller owner".into()),
                                }
                            }else{None};
                            let mut npc=OutgoingNpc{entity,slot:*actor_slot,body,fighter:&mut fighter,brain:&mut brain,
                                character:*owned.character,equipment:&mut owned.equipment,pose:owned.pose,
                                reaction:live_reaction.map(|reaction|reaction.into_inner()),startup:owned.startup,pending_reaction:Some(&mut owned.pending),
                                contacts:&mut contacts,elevation:&mut owned.elevation,dedicated,death:owned.death.as_deref_mut(),
                                hit_feedback:Some(&mut owned.hit_feedback),pending_death:Some(pending_deaths.entry(entity).or_insert(None)),mounted:owned.mounted};
                            let owner_stats=attacker_stats;
                            let mut services=OutgoingServices{grapple:None,frame_geometry:frame_geometry.as_deref(),art:&characters,exe:collision.executable(),rules:&rules,camera:camera.pose(),
                                items:pool,effects:&mut effects,combat:&mut combat,sounds:&mut feedback.sounds,god_mode:dev.god_mode};
                            let tick=run.ticks;
                            let mut pairs=super::native_area_contact::PairOwners{player:&mut grapple,enemy:&mut enemy_grab};
                            let hit=super::native_area_contact::hit_npc(&mut npc,attacker_entity,owner as u8,owner_stats,model,point,
                                &mut services,&mut run,&mut lives,tick,&mut super::native_area_contact::BikeMounts{bikes:&mut bikes},&mut pairs);
                            if let Some(target)=possible_actors.iter_mut().find(|actor|actor.slot==slot){
                                target.health=npc.fighter.health as i16;
                                target.action=npc.dedicated.as_ref().map_or_else(||super::npc_action_state::action_slot(npc.brain,npc.reaction.as_deref(),npc.startup,npc.pending_reaction.as_deref()),|state|state.playback().action());
                            }
                            if let Some(pending)=npc.pending_reaction.as_deref_mut(){pending.flush(&mut commands,entity);}
                            if let Some(death)=npc.pending_death.as_ref().and_then(|cell|**cell){commands.entity(entity).insert(death);}
                            //Finish structural publications even when a later source
                            //service fails; pending overlays remain authoritative.
                            hit?;
                            drop(npc);drop(contacts);drop(owned);drop(fighter);drop(brain);
                            if let Some(row) = roster.owner(owner) {
                                let player_entity = row.entity;
                                let (_,mut fighter,body,heading,_,mut equipment,visual)=player.get_mut(player_entity).map_err(|_|"39440 player owner disappeared")?;
                                let(character,elevation,_)=player_projection.get(player_entity).map_err(|_|"39440 player owner lacks selected identity/elevation")?;
                                let source_kind=character.player_source_kind().ok_or("39440 player owner bank invalid")?;
                                let source_kind=super::actor_presence::projected_kind(ActorSlot(row.actor.slot),true,source_kind,Some(&lives))?;
                                let hands=if fighter.health<1&&(equipment.right.is_some()||equipment.left.is_some()){
                                    Some(super::native_area_contact::player_contact_hands(frame_geometry.as_deref(),player_entity,ActorSlot(row.actor.slot),*character,source_kind,visual,
                                        [body.source_position.x,elevation.source_fixed(),body.source_position.z],heading.index,&characters,camera.pose())?)
                                }else{None};
                                super::native_area_contact::account_player_owner_parts(source_kind,&mut fighter,&mut equipment,hands,ActorSlot(slot),&mut services,feedback.target.get_mut(row.seat))?;
                            }else{
                                let(_,mut fighter,body,mut brain,owner_slot,live_reaction)=enemies.get_mut(attacker_entity).map_err(|_|"39440 NPC owner disappeared")?;
                                let mut owned=npc_owners.get_mut(attacker_entity).map_err(|_|"39440 NPC owner lacks actual components")?;
                                let mut contacts=histories.get_mut(attacker_entity).map_err(|_|"39440 NPC owner lacks canonical contact history")?;
                                let dedicated=if let Some(scripted)=owned.scripted.as_deref_mut(){
                                    if owned.playback.is_some(){return Err("39440 NPC owner has two playback owners".into())}
                                    Some(DedicatedNpcState::Scripted{playback:scripted})
                                }else if let Some(playback)=owned.playback.as_deref_mut(){
                                    match(owned.vulkan.as_deref_mut(),owned.jet.as_deref_mut()){
                                        (Some(runtime),None)=>Some(DedicatedNpcState::Vulkan{playback,runtime}),
                                        (None,Some(counters))=>Some(DedicatedNpcState::Jet{playback,counters,runtime:owned.jet_runtime.as_deref_mut().ok_or("39440 Jet owner lacks lifecycle owner")?}),
                                        _=>return Err("39440 NPC owner lacks typed playback state".into()),
                                    }
                                }else{None};
                                let mut actor=OutgoingNpc{entity:attacker_entity,slot:*owner_slot,body,fighter:&mut fighter,brain:&mut brain,
                                    character:*owned.character,equipment:&mut owned.equipment,pose:owned.pose,
                                    reaction:live_reaction.map(|reaction|reaction.into_inner()),startup:owned.startup,pending_reaction:Some(&mut owned.pending),
                                    contacts:&mut contacts,elevation:&mut owned.elevation,dedicated,death:owned.death.as_deref_mut(),
                                    hit_feedback:Some(&mut owned.hit_feedback),pending_death:Some(pending_deaths.entry(attacker_entity).or_insert(None)),mounted:owned.mounted};
                                let accounted=super::native_area_contact::account_npc_owner(&mut actor,ActorSlot(slot),&mut services,&mut run,&mut lives,tick,&mut pairs);
                                if let Some(pending)=actor.pending_reaction.as_deref_mut(){pending.flush(&mut commands,attacker_entity);}
                                if let Some(death)=actor.pending_death.as_ref().and_then(|cell|**cell){commands.entity(attacker_entity).insert(death);}
                                accounted?;
                            }
                            Ok(1)
                        }
                    }
                };
            let mut grenade_burst=None;
            let step=if is_grenade{
                items.advance_grenade_slot_with_world_contact(item_slot,&contact_executable,active.runtime_shapes(),
                    |owner,point,model,pool|contact(fighting_force_pc_core::pc_free_item_physics::FreeItemCallback::Contact{owner,point,model},pool))
                    .map(|(sounds,burst)|{grenade_burst=burst;Some((item_slot,0,0,false,sounds))})
            }else{items.advance_dropped_slot_with_callback(item_slot,&contact_executable,active.runtime_shapes(),&mut contact)};
            drop(contact);
            match step {
                Ok(Some((slot, old_speed, speed, removed, item_sounds))) => {
                    if old_speed != speed || removed {
                        info!(
                            "free item slot {slot} tick {}: speed {old_speed}->{speed}, removed {removed}",
                            run.ticks + 1
                        );
                    }
                    for sound in item_sounds {
                        feedback.sounds.push(sound.id as i32, sound.volume as i32, sound.pitch as i32);
                    }
                }
                Ok(_) => {}
                Err(error) => panic!("PC free-item update failed: {error}"),
            }
            if let Some(burst)=grenade_burst{
                let exe=collision.executable_handle();
                let mut host=grenade_host::Host{collision:&mut collision,props:&mut props,stage:&stage,
                    sequence:sequence_objects.as_deref_mut(),characters:&characters,camera:&camera,
                    player:&mut player,roster:&roster,enemies:&mut enemies,npc_owners:&mut npc_owners,histories:&mut histories,
                    player_projection:&player_projection,bike_projection:&mut bike_projection,bike_ids:&bike_ids,bikes:&mut bikes,
                    grapple:&grapple,lives:&lives,god_mode:dev.god_mode,tick:run.ticks};
                let result=super::grenade_runtime::finish(item_slot,&burst,&mut host,super::grenade_runtime::Services{
                    exe:&exe,items:&mut items,effects:&mut effects,combat:&mut combat,sounds:&mut feedback.sounds,run:&mut run});
                //One outer callback barrier; same-stack pending selections remain
                //live across every victim and later grenade in this item pass.
                for(entity,..)in enemies.iter(){if let Ok(mut owned)=npc_owners.get_mut(entity){owned.pending.flush(&mut commands,entity);}}
                if let Err(error)=result{error!("PC grenade item {item_slot}: {error}");return;}
            }
            continue;
        }
        if matches!(item.location, ItemLocation::ScorePopup { .. }) {
            items.advance_score_popup(item_slot);
            continue;
        }
        if matches!(item.location, ItemLocation::ImpactFlash { .. }) {
            if let Err(error) = items.advance_impact_flash(item_slot) {
                error!("impact flash item {item_slot}: {error}");
            } else if items.slots[item_slot].location == ItemLocation::Removed {
                info!("PC 0x361 impact sprite item {item_slot} retired");
            }
            continue;
        }
        if item.location != ItemLocation::InFlight {
            continue;
        }
        let Some(missile) = item.missile else {
            continue;
        };
        let roster = match item_players::Roster::project(&player, &player_slots, &player_projection,
            &motion, &characters, &run, &items, &grapple, &lives)
        {
            Ok(roster) => roster,
            Err(error) => { error!("Item {item_slot} player projection: {error}"); return; }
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
                error!("missile collision world: {error}");
                return;
            }
        };
        let map = collision.projectile_records(&active);
        let mut candidates = [empty_actor(); 8];
        let mut candidate_present=[false;8];
        let mut splash_actors = [SplashActor::EMPTY; 8];
        let mut enemy_source_headings = [0u16; 8];
        for row in roster.iter() {
            let actor = row.actor;
            let index = row.seat.index();
            let links = projectile_pair_links(ActorSlot(actor.slot), &grapple, &enemy_grab);
            candidate_present[index] = true;
            candidates[index] = ActorHitCandidate {
                animation_slot: actor.action, root_y: row.root, height: row.height,
                x_fixed: actor.position[0], z_fixed: actor.position[1],
                byte_78: links.0, byte_7a: links.1, health: actor.health,
            };
            splash_actors[index] = SplashActor {
                kind: actor.kind, action: actor.action, health: actor.health,
                projectile_immunity: actor.grace, position: actor.position,
            };
        }
        for (entity, fighter, body, brain, slot, reaction) in enemies.iter() {
            let index = usize::from(slot.0);
            enemy_source_headings[index] = brain.heading_index;
            let Ok(owned)=npc_owners.get(entity)else{error!("missile actor lacks actual action owners");return;};
            let action=if let Some(scripted)=owned.scripted.as_ref(){scripted.action()}else if let Some(playback)=owned.playback.as_ref(){playback.action()}else{
                super::npc_action_state::action_slot(brain,reaction,owned.startup,Some(&owned.pending))
            };
            let root=match (||->Result<i32,String>{
                if let Some(scripted)=owned.scripted.as_ref(){
                    if owned.playback.is_some()||scripted.source_identity().0!=brain.source_type{return Err("missile NPC has contradictory playback identity".into())}
                    return Ok(scripted.roots()[0])
                }
                if let Some(playback)=owned.playback.as_ref(){
                    if brain.source_type!= -1&&playback.source_identity().0!=brain.source_type{return Err("missile source playback identity mismatch".into())}
                    return Ok(playback.roots()[0])
                }
                //42CAB0's type17 has a null action/frame-1 and root0;
                //43B000 excludes it from38670, unlike animated actors.
                if brain.source_type==17{return Ok(0)}
                let startup=owned.startup.filter(|_|!owned.pending.startup_cleared);
                let reaction=super::npc_action_state::current_reaction(reaction,Some(&owned.pending));
                let projected=crate::character_pose::select_simulation_pose(&characters,motion.npc_catalog(),&run,&items,&grapple,*slot,*owned.character,
                    fighter,body,None,None,Some(brain),startup,reaction,owned.death,None,owned.mounted,owned.pose);
                pose_root_y(&characters,*owned.character,&projected)
            })(){Ok(root)=>root,Err(error)=>{error!("PC437800 NPC{} projection: {error}",slot.0);return}};
            let(held_by,holding)=projectile_pair_links(*slot,&grapple,&enemy_grab);
            candidate_present[index]=true;
            candidates[index] = ActorHitCandidate {
                animation_slot: action,
                root_y: root,
                height: owned.elevation.source_fixed(),
                x_fixed: body.source_position.x,
                z_fixed: body.source_position.z,
                byte_78: held_by,
                byte_7a: holding,
                health: fighter.health as i16,
            };
            splash_actors[index] = SplashActor {
                kind: brain.source_type,
                action,
                health: fighter.health as i16,
                projectile_immunity: brain.spawn_grace_remaining as i16,
                position: [body.source_position.x, body.source_position.z],
            };
        }
        for(entity,slot)in bike_ids.iter(){
            let(body,playback,elevation,integrity)=match bike_projection.get(entity){
                Ok(row)=>row,Err(error)=>{error!("PC437800 allocated Bike{} lacks canonical selector owners: {error}",slot.0);return}
            };
            if playback.source_identity().0!=51||!(2..8).contains(&slot.0){error!("PC437800 invalid bike source identity");return}
            let(held_by,holding)=projectile_pair_links(*slot,&grapple,&enemy_grab);
            candidate_present[usize::from(slot.0)]=true;
            candidates[usize::from(slot.0)]=ActorHitCandidate{animation_slot:playback.action(),root_y:playback.roots()[0],
                height:elevation.source_fixed(),x_fixed:body.source_position.x,z_fixed:body.source_position.z,
                byte_78:held_by,byte_7a:holding,health:integrity.current_integrity()};
            //40F400 explicitly excludes51 before its shared damage receiver; a437800 occluder is
            //not thereby a splash victim or a new Fighter/controller.
        }
        //Homing reads raw target-slot storage, not437800 impact eligibility.
        //HP0/removed-but-retained Player Body remains a valid guidance point;
        //a despawned target uses the retired-coordinate owner in WorldItems.
        let target = u8::try_from(missile.target_actor).ok().and_then(|slot| {
            target_bodies.iter().find(|(candidate,_)|candidate.0==slot)
                .map(|(_,body)|[body.source_position.x,body.source_position.z])
        }).or_else(||items.retired_guidance_target(missile.target_actor));
        let mut world = StageMissileCollision {
            executable: collision.executable(),
            map: &map,
            actors: &candidates,
        };
        let tick = match advance(collision.executable(), missile, target, &mut world) {
            Ok(tick) => tick,
            Err(error) => {
                error!("missile item {item_slot} tick {}: {error}", run.ticks + 1);
                continue;
            }
        };
        info!(
            "missile item {item_slot} tick {}: {:?} -> {:?}, heading {}, impact {:?}",
            run.ticks + 1,
            missile.position,
            tick.state.position,
            tick.state.heading,
            tick.impact,
        );
        for request in &tick.requests {
            match *request {
                MissileRequest::MapCallback(record) => {
                    // 0040dd3f always calls 0043c1c0 before splash damage. The
                    // shared dispatcher owns the counter write even when the
                    // target is already a wreck or has no physical Prop.
                    let result = apply_projectile_map_hit(
                        &mut collision,
                        &stage,
                        &mut run,
                        &mut items,
                        &mut effects,
                        &mut combat,
                        &mut feedback.sounds,
                        &mut props,
                        record,
                        missile.model_id,
                        tick.state.position,
                        camera.current,
                        sequence_objects.as_deref_mut(),
                    );
                    match result {
                        Ok(ProjectileMapOutcome::CallbackPending { code, mpd_offset }) => {
                            warn!("missile item {item_slot} record {record} MPD {mpd_offset:#x} callback {code} pending");
                        }
                        Ok(outcome) => info!("missile item {item_slot} shared map response: {outcome:?}"),
                        Err(error) => error!("missile item {item_slot} map record {record}: {error}"),
                    }
                }
                MissileRequest::SplashDamage(point) => {
                    let requests = match splash_contacts(
                        collision.executable(),
                        missile.model_id,
                        [point[0], point[2]],
                        missile.owner,
                        &splash_actors,
                    ) {
                        Ok(requests) => requests,
                        Err(error) => {
                            error!("missile splash: {error}");
                            continue;
                        }
                    };
                    for contact in requests {
                        let contact=match contact{
                            SplashRequest::DamageFromModel{owner,victim,model_id}=>{
                                let amount=match fighting_force_pc_core::pc_held_item_actor_contact::base_damage(collision.executable(),model_id){
                                    Ok(amount)=>amount,Err(error)=>{error!("PC40F400 damage table: {error}");return;}
                                };
                                SplashRequest::Damage{owner,victim,amount}
                            },
                            other=>other,
                        };
                        match contact {
                            SplashRequest::HitAccounting { owner, victim } => {
                                let accounting=(||->Result<(),String>{
                                    let attacker_entity=if let Some(row)=roster.owner(owner){row.entity}else{
                                        enemies.iter().find(|(_,_,_,_,slot,_)|i16::from(slot.0)==owner)
                                            .map(|(entity,_,_,_,_,_)|entity).ok_or("40F400 owner disappeared")?
                                    };
                                    let run_tick=run.ticks;
                                    let mut services=OutgoingServices{grapple:None,frame_geometry:frame_geometry.as_deref(),art:&characters,exe:collision.executable(),rules:&rules,camera:camera.pose(),
                                        items:&mut items,effects:&mut effects,combat:&mut combat,sounds:&mut feedback.sounds,god_mode:dev.god_mode};
                                    let mut pairs=super::native_area_contact::PairOwners{player:&mut grapple,enemy:&mut enemy_grab};
                            if let Some(row) = roster.owner(owner) {
                                let player_entity = row.entity;
                                let (_,mut fighter,body,heading,_,mut equipment,visual)=player.get_mut(player_entity).map_err(|_|"40F400 player owner disappeared")?;
                                let(character,elevation,_)=player_projection.get(player_entity).map_err(|_|"40F400 player owner lacks selected identity/elevation")?;
                                let source_kind=character.player_source_kind().ok_or("40F400 player owner bank invalid")?;
                                let source_kind=super::actor_presence::projected_kind(ActorSlot(row.actor.slot),true,source_kind,Some(&lives))?;
                                let hands=if fighter.health<1&&(equipment.right.is_some()||equipment.left.is_some()){
                                    Some(super::native_area_contact::player_contact_hands(frame_geometry.as_deref(),player_entity,ActorSlot(row.actor.slot),*character,source_kind,visual,
                                        [body.source_position.x,elevation.source_fixed(),body.source_position.z],heading.index,&characters,camera.pose())?)
                                }else{None};
                                super::native_area_contact::account_player_owner_parts(source_kind,&mut fighter,&mut equipment,hands,ActorSlot(victim as u8),&mut services,feedback.target.get_mut(row.seat))?;
                            }else{
                                let(_,mut fighter,body,mut brain,owner_slot,live_reaction)=enemies.get_mut(attacker_entity).map_err(|_|"40F400 NPC owner disappeared")?;
                                let mut owned=npc_owners.get_mut(attacker_entity).map_err(|_|"40F400 NPC owner lacks actual components")?;
                                let mut contacts=histories.get_mut(attacker_entity).map_err(|_|"40F400 NPC owner lacks canonical contact history")?;
                                let dedicated=if let Some(scripted)=owned.scripted.as_deref_mut(){
                                    if owned.playback.is_some(){return Err("40F400 NPC owner has two playback owners".into())}
                                    Some(DedicatedNpcState::Scripted{playback:scripted})
                                }else if let Some(playback)=owned.playback.as_deref_mut(){
                                    match(owned.vulkan.as_deref_mut(),owned.jet.as_deref_mut()){
                                        (Some(runtime),None)=>Some(DedicatedNpcState::Vulkan{playback,runtime}),
                                        (None,Some(counters))=>Some(DedicatedNpcState::Jet{playback,counters,runtime:owned.jet_runtime.as_deref_mut().ok_or("40F400 Jet owner lacks lifecycle owner")?}),
                                        _=>return Err("40F400 NPC owner lacks typed playback state".into()),
                                    }
                                }else{None};
                                let mut actor=OutgoingNpc{entity:attacker_entity,slot:*owner_slot,body,fighter:&mut fighter,brain:&mut brain,
                                    character:*owned.character,equipment:&mut owned.equipment,pose:owned.pose,
                                    reaction:live_reaction.map(|reaction|reaction.into_inner()),startup:owned.startup,pending_reaction:Some(&mut owned.pending),
                                    contacts:&mut contacts,elevation:&mut owned.elevation,dedicated,death:owned.death.as_deref_mut(),
                                    hit_feedback:Some(&mut owned.hit_feedback),pending_death:Some(pending_deaths.entry(attacker_entity).or_insert(None)),mounted:owned.mounted};
                                let accounted=super::native_area_contact::account_npc_owner(&mut actor,ActorSlot(victim as u8),&mut services,&mut run,&mut lives,run_tick,&mut pairs);
                                if let Some(pending)=actor.pending_reaction.as_deref_mut(){pending.flush(&mut commands,attacker_entity);}
                                if let Some(death)=actor.pending_death.as_ref().and_then(|cell|**cell){commands.entity(attacker_entity).insert(death);}
                                accounted?;
                            }
                                    Ok(())
                                })();
                                if let Err(error)=accounting{error!("PC40F400 owner accounting failed: {error}");return;}
                            }
                            SplashRequest::Damage {
                                owner,
                                victim, amount,
                            } if victim < 2 => {
                                if dev.god_mode { continue; }
                                let Some(row) = roster.get(victim) else { continue; };
                                let Ok((_, mut fighter, _, _, _, _, _)) = player.get_mut(row.entity)
                                else {
                                    continue;
                                };
                                let attacker_stat = roster.owner(owner).map(|p| p.stats.attack).or_else(||
                                    enemies.iter().find(|(_, _, _, _, slot, _)| i16::from(slot.0) == owner)
                                        .map(|(_, fighter, _, _, _, _)| fighter.stats.attack));
                                let result = apply_damage(DamageInput {
                                    attacker_index: i32::from(owner),
                                    victim_index: victim as i32,
                                    base_damage: amount,
                                    difficulty: rules.difficulty().source_level(),
                                    game_mode: 1,
                                    game_flags: 0,
                                    attacker_attack_stat: attacker_stat,
                                    victim_defense_stat: Some(fighter.stats.defense),
                                    victim_health: fighter.health as i16,
                                    victim_hit_total: fighter.hit_total,
                                });
                                if let Some(victim_slot)=result.attacker_last_victim{
                                    if let Some(p)=roster.owner(owner){feedback.target.get_mut(p.seat).slot=Some(ActorSlot(victim_slot));}
                                    else if let Some((entity,_,_,_,_,_))=enemies.iter().find(|(_,_,_,_,slot,_)|i16::from(slot.0)==owner){
                                        match npc_owners.get_mut(entity){Ok(mut actor)=>actor.hit_feedback.record_damage(ActorSlot(victim_slot)),
                                            Err(error)=>{error!("40F400 damage owner feedback: {error}");return;}}
                                    }else{error!("40F400 damage owner {owner} disappeared");return;}
                                }
                                fighter.health = i32::from(result.health);
                                fighter.last_damage_from = u8::try_from(owner).ok();
                                fighter.hit_total = result.hit_total;
                                grapple.damage_holder_link(ActorSlot(row.actor.slot));
                                info!("missile item {item_slot} hit player: hp={}", fighter.health);
                            }
                            SplashRequest::Damage {
                                owner,
                                victim,
                                amount,
                            } if victim >= 2 => {
                                let attacker_stat=if let Some(row)=roster.owner(owner){Some(row.stats.attack)}else{
                                    enemies.iter().find(|(_,_,_,_,slot,_)|i16::from(slot.0)==owner)
                                        .map(|(_,fighter,_,_,_,_)|fighter.stats.attack)
                                };
                                let feedback_owner=if roster.owner(owner).is_some(){None}else{match enemies.iter().find(|(_,_,_,_,slot,_)|i16::from(slot.0)==owner){
                                    Some((entity,_,_,_,_,_))=>Some(entity),None=>{error!("40F400 damage owner {owner} disappeared");return;}
                                }};
                                if let Some((_, mut fighter, _, _, _, _)) = enemies
                                    .iter_mut()
                                    .find(|(_, _, _, _, slot, _)| usize::from(slot.0) == victim)
                                {
                                    let result = apply_damage(DamageInput {
                                        attacker_index: i32::from(owner),
                                        victim_index: victim as i32,
                                        base_damage: amount,
                                        difficulty: rules.difficulty().source_level(),
                                        game_mode: 1,
                                        game_flags: 0,
                                        attacker_attack_stat: attacker_stat,
                                        victim_defense_stat: Some(fighter.stats.defense),
                                        victim_health: fighter.health as i16,
                                        victim_hit_total: fighter.hit_total,
                                    });
                                    if let Some(victim_slot)=result.attacker_last_victim{
                                        if let Some(entity)=feedback_owner{
                                            match npc_owners.get_mut(entity){Ok(mut actor)=>actor.hit_feedback.record_damage(ActorSlot(victim_slot)),
                                                Err(error)=>{error!("40F400 damage owner feedback: {error}");return;}}
                                        }else if let Some(p)=roster.owner(owner){feedback.target.get_mut(p.seat).slot=Some(ActorSlot(victim_slot));}
                                    }
                                    fighter.health = i32::from(result.health);
                                    fighter.last_damage_from = u8::try_from(owner).ok();
                                    fighter.hit_total = result.hit_total;
                                    grapple.damage_holder_link(ActorSlot(victim as u8));
                                    info!(
                                        "missile item {item_slot} hit actor {victim}: hp={}",
                                        fighter.health
                                    );
                                }
                            }
                            SplashRequest::FaceAway { victim, heading } if victim >= 2 => {
                                if let Some((_, mut fighter, _, mut brain, _, _)) = enemies
                                    .iter_mut()
                                    .find(|(_, _, _, _, slot, _)| usize::from(slot.0) == victim)
                                {
                                    brain.heading_index = heading;
                                    fighter.facing = enemy_steering::facing(heading);
                                }
                            }
                            SplashRequest::FaceAway { victim, heading } if victim < 2 && !dev.god_mode => {
                                if let Some(row) = roster.get(victim)
                                    && let Ok((_, mut fighter, _, mut player_heading, _, _, _)) =
                                        player.get_mut(row.entity)
                                {
                                    player_heading.index = heading;
                                    fighter.facing = enemy_steering::facing(heading);
                                }
                            }
                            SplashRequest::ReleaseHands { victim } if victim < 2 && !dev.god_mode => {
                                let Some(row) = roster.get(victim) else { continue; };
                                let player_entity = row.entity;
                                let Ok((_, _, body, _, _, mut equipment, visual)) =
                                    player.get_mut(player_entity)
                                else {
                                    continue;
                                };
                                if equipment.right.is_none() && equipment.left.is_none() {
                                    continue;
                                }
                                let points=(||->Result<[[i32;3];2],String>{
                                    let(character,elevation,_)=player_projection.get(player_entity).map_err(|_|"40F400 player victim lacks selected identity/elevation")?;
                                    super::native_area_contact::player_contact_hands(frame_geometry.as_deref(),player_entity,ActorSlot(row.actor.slot),*character,row.actor.kind,visual,
                                        [body.source_position.x,elevation.source_fixed(),body.source_position.z],row.heading,&characters,camera.pose())
                                })();
                                match points {
                                    Ok([right, left]) => {
                                        if let Err(error) =
                                            equipment.release_hands(&mut items, right, left)
                                        {
                                            error!("missile player release: {error}");
                                        }
                                    }
                                    Err(error) => error!("missile player hand points: {error}"),
                                }
                            }
                            SplashRequest::Fall {
                                victim, source_slot: 0x93,
                            } if victim < 2 && !dev.god_mode => {
                                let Some(row) = roster.get(victim) else { continue; };
                                let player_entity = row.entity;
                                if let Ok((_, mut fighter, _, _, mut stride, mut equipment, _)) =
                                    player.get_mut(player_entity)
                                {
                                    let character=match player_projection.get(player_entity){Ok((character,_,_))=>*character,Err(error)=>{error!("PC40F400 player selection identity: {error}");return;}};
                                    match super::vulkan_outgoing::player_selection_accepted_for(row.actor.action,&stride,&characters,character){
                                        Ok(true)=>{},Ok(false)=>continue,
                                        Err(error)=>{error!("PC40F400 player119 clock: {error}");return;}
                                    }
                                    fighter.attack = None;
                                    equipment.held_action = None;
                                    equipment.animation = None;
                                    equipment.pending = None;
                                    stride.moving = false;
                                    stride.turn_frame = None;
                                    histories.get_mut(player_entity).expect("splash victim canonical contact history").clear();
                                    stride.reaction = Some(HitReaction {
                                        clip: ReactionClip::FallRear,
                                        owner_slot: None,
                                        frame: 1,
                                        entered_tick: run.ticks,
                                    });
                                }
                            }
                            SplashRequest::Fall {
                                victim,
                                source_slot: 0x93,
                            } if victim >= 2 => {
                                let selected=(||->Result<(),String>{
                                    let owner_entity=if let Some(row)=roster.owner(missile.owner){row.entity}else{
                                        enemies.iter().find(|(_,_,_,_,slot,_)|i16::from(slot.0)==missile.owner)
                                            .map(|(entity,_,_,_,_,_)|entity).ok_or("40F400 owner disappeared")?
                                    };
                                    let (entity,mut fighter,body,mut brain,actor_slot,live_reaction)=enemies.iter_mut()
                                        .find(|(_,_,_,_,slot,_)|usize::from(slot.0)==victim).ok_or("40F400 victim disappeared")?;
                                    let mut owned=npc_owners.get_mut(entity).map_err(|_|"40F400 victim lacks actual action owners")?;
                                    let mut contacts=histories.get_mut(entity).map_err(|_|"40F400 victim lacks canonical history")?;
                                    let dedicated=if let Some(scripted)=owned.scripted.as_deref_mut(){
                                        if owned.playback.is_some(){return Err("40F400 victim has two playback owners".into())}
                                        Some(DedicatedNpcState::Scripted{playback:scripted})
                                    }else if let Some(playback)=owned.playback.as_deref_mut(){
                                        match(owned.vulkan.as_deref_mut(),owned.jet.as_deref_mut()){
                                            (Some(runtime),None)=>Some(DedicatedNpcState::Vulkan{playback,runtime}),
                                            (None,Some(counters))=>Some(DedicatedNpcState::Jet{playback,counters,runtime:owned.jet_runtime.as_deref_mut().ok_or("40F400 Jet lifecycle missing")?}),
                                            _=>return Err("40F400 victim playback lacks typed controller".into()),
                                        }
                                    }else{None};
                                    let mut npc=OutgoingNpc{entity,slot:*actor_slot,body,fighter:&mut fighter,brain:&mut brain,
                                        character:*owned.character,equipment:&mut owned.equipment,pose:owned.pose,
                                        reaction:live_reaction.map(|r|r.into_inner()),startup:owned.startup,pending_reaction:Some(&mut owned.pending),
                                        contacts:&mut contacts,elevation:&mut owned.elevation,dedicated,death:owned.death.as_deref_mut(),
                                        hit_feedback:Some(&mut owned.hit_feedback),pending_death:Some(pending_deaths.entry(entity).or_insert(None)),mounted:owned.mounted};
                                    let result=super::native_area_contact::select_npc_then_dismount(&mut npc,0x93,owner_entity,run.ticks,
                                        &characters,&mut super::native_area_contact::BikeMounts{bikes:&mut bikes});
                                    //Publish even when a later mount service errors. Existing reaction
                                    //mutates in place; the new-component overlay remains live until flush.
                                    if let Some(pending)=npc.pending_reaction.as_deref_mut(){pending.flush(&mut commands,entity);}
                                    result
                                })();
                                if let Err(error)=selected{error!("PC40F400 selection failed: {error}");return;}
                            }
                            SplashRequest::ReleaseHands { victim } if victim >= 2 => {
                                let Some((entity, _, body, _, _, _)) = enemies.iter()
                                    .find(|(_, _, _, _, slot, _)| usize::from(slot.0) == victim)
                                else { continue; };
                                let Ok(mut owned) = npc_owners.get_mut(entity)else{continue};
                                if owned.equipment.right.is_none() && owned.equipment.left.is_none() { continue; }
                                let Some(visual)=owned.pose else{error!("PC40F400 held victim lacks authoritative cached pose");return;};
                                let origin=[body.source_position.x,owned.elevation.source_fixed(),body.source_position.z];
                                let points=(||->Result<[[i32;3];2],String>{Ok([
                                    characters.simulation_joint_point_fixed(*owned.character,visual,3,origin,enemy_source_headings[victim],camera.pose())?,
                                    characters.simulation_joint_point_fixed(*owned.character,visual,2,origin,enemy_source_headings[victim],camera.pose())?,
                                ])})();
                                let [right,left]=match points{Ok(points)=>points,Err(error)=>{error!("PC40F400 cached NPC hand points: {error}");return;}};
                                if let Err(error)=owned.equipment.release_hands(&mut items,right,left){error!("PC40F400 hand release: {error}");return;}
                            }
                            SplashRequest::DamageFromModel { .. } => {
                                error!("unexpected model-derived damage in rocket callback")
                            }
                            _ => {}
                        }
                    }
                }
                MissileRequest::ExplosionSound => {
                    feedback.sounds.push(0x13, 0xff, 0x1800);
                    info!("missile item {item_slot} requested PC explosion sound 0x13");
                }
                MissileRequest::ExplosionSprite(point) => {
                    let slot = effects.missile_explosion(point);
                    // 0040dd2b/0040ddc9: every impact writes these globals
                    // after the allocation attempt, before map/splash callbacks.
                    // A full effect pool must not suppress the impact state.
                    run.prop_effect_frames = 16;
                    run.prop_shake = 8;
                    debug!("missile item {item_slot} PC explosion effect slot {slot:?}; impact timers=16/8");
                }
                MissileRequest::Smoke(point) => {
                    let slot = items.spawn_missile_smoke(point, camera.current);
                    debug!("missile item {item_slot} spawned smoke item {slot:?}");
                }
                MissileRequest::GroundMark(point) => {
                    let slot = effects.missile_ground_mark(point);
                    debug!("missile item {item_slot} PC BLAST1 effect slot {slot:?}");
                }
            }
        }
        if let Err(error) = items.apply_missile_tick(item_slot, &tick) {
            error!("missile item {item_slot} state update: {error}");
        }
    }
}










