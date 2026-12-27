//! ECS assembly for the direct Jet controller. Registered separately from
//! stage admission; fallible entry is also used by composed native fixtures.
use crate::game::PlayerPosesBeforeUpdate;
use super::*;
use super::{jet_native_controller::{self,JetActor,JetGroundActor,JetFrameServices,JetRuntime,JetFlightState},
    jet_native_host::JetLifecycle,jet_world::JetWorld,vulkan_life::VulkanLifeServices};
use crate::{jet_ground_movement::{JetActionState,JetMovementState},
    source_action_playback::SourceActionPlayback,vulkan_close_attack::{CloseAttackTables,CloseAttackState},
    vulkan_runtime::PlayerContactCounter};
use bevy::ecs::system::SystemParam;
use fighting_force_pc_core::{pc_enemy_target::ActorClaim,pc_enemy_movement::NearbyActor,pc_vehicle_audio::ListenerPose};

#[derive(bevy::ecs::query::QueryData)]
#[query_data(mutable)]
struct JetOwners{
    elevation:&'static mut crate::actor_elevation::ActorElevation,
    carry:Option<&'static super::actor_carry_state::ActorCarryState>,
    scripted:Option<&'static mut super::scripted_movement_owner::ScriptedActorPlayback>,
    contacts:&'static mut crate::actor_contact_history::ActorContactHistory,
    entity:Entity,slot:&'static ActorSlot,character:&'static CharacterId,body:&'static mut Body,
    fighter:&'static mut Fighter,brain:&'static mut EnemyBrain,equipment:&'static mut EnemyEquipment,
    feedback:Option<&'static mut super::npc_hit_feedback::NpcHitFeedback>,death:Option<&'static mut EnemyDeath>,
    pose:Option<&'static SimulationPose>,reaction:Option<&'static mut EnemyReaction>,
    startup:Option<&'static EnemyStartupAction>,pending_reaction:&'static mut super::npc_action_state::PendingNpcReaction,mounted:Option<&'static MountedRider>,
    playback:Option<&'static mut SourceActionPlayback>,counters:Option<&'static mut JetActionState>,
    planning:Option<&'static mut JetMovementState>,runtime:Option<&'static mut JetRuntime>,flight:Option<&'static mut JetFlightState>,
    close:Option<&'static mut CloseAttackState>,vulkan:Option<&'static mut crate::vulkan_runtime::VulkanRuntime>,
}
#[derive(SystemParam)]
pub(super) struct JetWorldInputs<'w,'s>{
    other_target_bodies:super::missile_target_lifetime::OtherActorBodies<'w,'s>,
    frame_geometry:Option<Res<'w,super::cached_actor_geometry::ActorFrameGeometry>>,
    life:VulkanLifeServices<'w,'s>,drops:ResMut<'w,CorpseDrops>,
    shared_audio:ResMut<'w,super::vulkan_bootstrap::SharedStageAudio>,
    art:Res<'w,CharacterAssets>,camera:Res<'w,CameraHeading>,rules:Res<'w,DamageRules>,motion:Res<'w,MotionMath>,
    collision:ResMut<'w,WorldCollision>,effects:ResMut<'w,WorldEffects>,time:Res<'w,Time<Fixed>>,
    catalog:Res<'w,EnemyTargetCatalog>,tables:Option<Res<'w,CloseAttackTables>>,dev:Res<'w,DevStart>,
    pre_players:Res<'w,PlayerPosesBeforeUpdate>,aim:Res<'w,crate::player_aim::PlayerAim>,
    target_selection:ResMut<'w, crate::game::PlayerTargetSelections>,props:Query<'w,'s,&'static mut Prop>,
    bikes:Query<'w,'s,&'static mut BikeActor,Without<Enemy>>,stage:Res<'w,StageBlueprint>,
    sequence:Option<ResMut<'w,crate::scripted_object_runtime::SequenceObjects>>,
    actors:Query<'w,'s,JetOwners,(With<Enemy>,Without<Player>)>,
    
    pose_motion:crate::character_pose::PoseMotionParams<'w>,
    session:Option<Res<'w,super::player_session::SessionPlayers>>,
    player_markers:super::npc_player_query::Markers<'w,'s>,
    player:super::npc_player_query::Rows<'w,'s>,
}
pub(super) fn advance_native_jet(inputs:JetWorldInputs){
    if let Err(error)=try_advance_native_jet(inputs){error!("native Jet: {error}");}
}
pub(super) fn try_advance_native_jet(i:JetWorldInputs)->Result<(),String>{try_advance_selected(i,None)}
pub(super) fn try_advance_native_jet_slot(In(slot):In<u8>,i:JetWorldInputs)->Result<(),String>{
    if !(2..8).contains(&slot){return Err("Jet controller slot outside2..7".into())}
    try_advance_selected(i,Some(slot))
}
fn try_advance_selected(mut i:JetWorldInputs,only_slot:Option<u8>)->Result<(),String>{
    let expected=i.actors.iter().filter(|a|a.brain.source_type==48&&only_slot.is_none_or(|slot|a.slot.0==slot)).count();
    let actual=i.actors.iter().filter(|a|a.runtime.is_some()&&only_slot.is_none_or(|slot|a.slot.0==slot)).count();
    if expected==0&&actual==0{return Ok(())}
    if expected!=actual{return Err("source Jet actor lacks its complete dedicated component bundle".into())}
    for actor in i.actors.iter(){
        if actor.feedback.is_none(){return Err("Jet projectile roster NPC lacks persistent hit feedback".into())}
        if actor.brain.source_type==48&&actor.carry.is_none(){return Err("source Jet lacks canonical carry state".into())}
        if actor.brain.source_type==48&&(actor.pose.is_none()||actor.playback.is_none()||actor.counters.is_none()
            ||actor.planning.is_none()||actor.runtime.is_none()||actor.flight.is_none()||actor.close.is_none()){
            return Err("source Jet actor lacks its complete dedicated component bundle".into())
        }
    }
    let tables=i.tables.as_deref().ok_or("native Jet present without source close-attack tables")?;
    let tick=i32::try_from(i.life.run.ticks.checked_add(1).ok_or("Jet clock overflow")?)
        .map_err(|_|"Jet clock exceeds source integer")?;
    let dt=i.time.delta_secs();if !dt.is_finite()||dt<=0.0{return Err("Jet fixed update interval invalid".into())}
    super::npc_player_query::validate(&i.player,&i.player_markers,i.session.as_deref(),&i.pose_motion)?;
    let mut actors:Vec<_>=i.actors.iter_mut().collect();actors.sort_by_key(|a|a.slot.0);
    //Only newly introduced components live in these cells. Existing death
    //state is borrowed/mutated directly, never copied into a shadow roster.
    let mut pending_deaths:Vec<Option<EnemyDeath>>=vec![None;actors.len()];
    for index in 0..actors.len(){
        if actors[index].runtime.is_none()||only_slot.is_some_and(|slot|actors[index].slot.0!=slot){continue}
        let mut claims=[ActorClaim{character_type:-1,health:0,target_mode:0,target_index:-1,held_item:-1};6];
        let mut neighbors=[NearbyActor::absent();6];
        let empty_ray=fighting_force_pc_core::pc_item_projectile_selectors::ActorHitCandidate{
            animation_slot:0x93,root_y:0,height:0,x_fixed:0,z_fixed:0,byte_78:-1,byte_7a:-1,health:0};
        let(mut ray_candidates,mut impact_candidates)=super::npc_player_query::project_rays(&i.player,&i.pose_motion,&i.art,&i.life.run,&i.life.items,&i.life.grapple,&i.life.enemy_grab,&i.life.lives)?;
        
        for owner in &actors{
            let n=usize::from(owner.slot.0);let c=n.checked_sub(2).filter(|&n|n<6).ok_or("Jet roster source slot outside NPC pool")?;
            let mode=match owner.brain.target{Some(EnemyTarget::Item(_))=>4,Some(EnemyTarget::Player(_))=>
                owner.brain.claim.player_mode(),None=>0};
            let target=match owner.brain.target{Some(EnemyTarget::Item(v))=>i32::try_from(v).map_err(|_|"Jet item target exceeds source")?,
                Some(EnemyTarget::Player(v))=>i32::from(v),None=>-1};
            let health=i16::try_from(owner.fighter.health).map_err(|_|"Jet roster HP exceeds source short")?;
            claims[c]=ActorClaim{character_type:owner.brain.source_type,health,target_mode:mode,target_index:target,
                held_item:owner.equipment.right.map_or(-1,|v|v as i8)};
            neighbors[c]=NearbyActor{character_type:owner.brain.source_type,health,x_fixed_16_16:owner.body.source_position.x,
                z_fixed_16_16:owner.body.source_position.z,target_mode:mode,target_index:target};
            let links=i.life.enemy_grab.links(*owner.slot);
            let player_hold=i.life.grapple.links(*owner.slot);
            let held_by=player_hold.held_by.or(links.held_by);
            ray_candidates[n]=fighting_force_pc_core::pc_item_projectile_selectors::ActorHitCandidate{
                root_y:owner.scripted.as_ref().map(|p|p.roots()[0]).or_else(||owner.playback.as_ref().map(|p|p.roots()[0])).or_else(||owner.pose.and_then(|p|p.vertical_root)).unwrap_or(0),
                height:owner.elevation.source_fixed(),
                byte_78:held_by.map_or(-1,|s|s.0 as i8),byte_7a:player_hold.holding.or(links.holding).map_or(-1,|s|s.0 as i8),..empty_ray};
            impact_candidates[n].projectile_immunity=owner.brain.spawn_grace_remaining as i16;
        }
        let active=i.collision.active_shapes(i.life.run.exit_barrier_open(),i.life.run.section==StageSection::GateOpened,
            i.props.iter().map(|p|(p.collision_order,p.collision_code)))?;
        let(before,rest)=actors.split_at_mut(index);let(owner,after)=rest.split_first_mut().ok_or("Jet current roster owner disappeared")?;
        let(pending_before,pending_rest)=pending_deaths.split_at_mut(index);
        let(_,pending_after)=pending_rest.split_first_mut().ok_or("Jet pending component cell absent")?;
        let mut npcs:Vec<_>=before.iter_mut().chain(after.iter_mut())
            .zip(pending_before.iter_mut().chain(pending_after.iter_mut())).map(|(npc,pending)|{
            let dedicated=if let Some(playback)=npc.scripted.as_deref_mut(){
                Some(super::vulkan_outgoing::DedicatedNpcState::Scripted{playback})
            }else{match(npc.playback.as_deref_mut(),npc.counters.as_deref_mut(),npc.runtime.as_deref_mut(),npc.vulkan.as_deref_mut()){
                (Some(playback),Some(counters),Some(runtime),None)=>Some(super::vulkan_outgoing::DedicatedNpcState::Jet{playback,counters,runtime}),
                (Some(playback),None,None,Some(runtime))=>Some(super::vulkan_outgoing::DedicatedNpcState::Vulkan{playback,runtime}),
                _=>None}};
            super::vulkan_outgoing::OutgoingNpc{elevation:&mut npc.elevation,contacts:&mut npc.contacts,entity:npc.entity,slot:*npc.slot,body:&npc.body,fighter:&mut npc.fighter,
                brain:&mut npc.brain,character:*npc.character,equipment:&mut npc.equipment,pose:npc.pose,
                reaction:npc.reaction.as_deref_mut(),startup:npc.startup,pending_reaction:Some(&mut npc.pending_reaction),dedicated,mounted:npc.mounted,death:npc.death.as_deref_mut(),
                hit_feedback:npc.feedback.as_deref_mut(),pending_death:Some(pending)}
        }).collect();
        let(Some(playback),Some(counters),Some(planning),Some(runtime),Some(flight),Some(close),Some(pose))=
            (owner.playback.as_deref_mut(),owner.counters.as_deref_mut(),owner.planning.as_deref_mut(),
            owner.runtime.as_deref_mut(),owner.flight.as_deref_mut(),owner.close.as_deref_mut(),owner.pose)else{
                return Err("source Jet actor lacks its complete dedicated component bundle".into())};
        if owner.brain.source_type!=48||*owner.character!=CharacterId::Jet{return Err("native Jet identity mismatch".into())}
        let origin=[owner.body.source_position.x,owner.elevation.source_fixed(),owner.body.source_position.z];let cached_heading=owner.brain.heading_index;
        let transform=if let Some(cache)=i.frame_geometry.as_deref(){cache.thruster_transform(&i.art,owner.entity,*owner.slot,i.camera.pose())?}else{i.art.jet_thruster_transform(pose,origin,cached_heading,i.camera.pose())?};
        let players=super::npc_player_query::borrow(&mut i.player,&i.art,&i.life.lives,i.frame_geometry.as_deref(),&i.pre_players,&i.camera)?;
        let mut actor=JetActor{ground:JetGroundActor{contacts:&mut owner.contacts,entity:owner.entity,slot:*owner.slot,fighter:&mut owner.fighter,
            body:&mut owner.body,brain:&mut owner.brain,equipment:&mut owner.equipment,playback,
            counters,planning,runtime,pose},flight};
        let mut services=JetFrameServices{art:&i.art,executable:i.art.executable(),items:&mut i.life.items,
            effects:&mut i.effects,combat:&mut i.life.combat,sounds:&mut i.life.sounds,audio:&mut i.shared_audio,
            cached_thrusters:&transform,listener:ListenerPose{x:i.camera.pose().offset[0],z:i.camera.pose().offset[2],
                heading:i.camera.pose().yaw as u16},tick};
        let mut world=JetWorld{owner_carry:owner.carry.ok_or("source Jet lacks canonical carry state")?,other_target_bodies:&i.other_target_bodies,frame_geometry:i.frame_geometry.as_deref(),owner_elevation:&mut owner.elevation,npcs:&mut npcs,collision:&mut i.collision,stage:&i.stage,props:&mut i.props,bikes:&mut i.bikes,
            sequence_objects:i.sequence.as_deref_mut(),camera_heading:&i.camera,target_selection:&mut i.target_selection,
            hit_feedback:owner.feedback.as_deref_mut().ok_or("Jet current actor lacks hit feedback")?,
            ray_candidates,impact_candidates,life:JetLifecycle{frame_geometry:i.frame_geometry.as_deref(),commands:&mut i.life.commands,run:&mut i.life.run,lives:&mut i.life.lives,
            slots:&mut i.life.slots,grapple:&mut i.life.grapple,enemy_grab:&mut i.life.enemy_grab,drops:&mut i.drops,camera:i.camera.pose()},
            players,
            catalog:&i.catalog,tables,claims:&claims,neighbors:&neighbors,shapes:active.runtime_shapes(),
            motion:&i.motion,dt,cached_origin:origin,cached_heading,
            rocket_lock:i.aim.front.then_some(i.aim.selected).flatten().map(|slot|i16::from(slot.0)),close,rules:&i.rules,god_mode:i.dev.god_mode,global_flags:0};
        let result=jet_native_controller::advance(&mut actor,&mut services,&mut world);
        drop(world);drop(services);drop(actor);drop(npcs);
        if let Err(error)=result{
            //Source prefix/contact changes survive a later callback failure.
            //Publish already-created components before returning that failure.
            for(npc,pending)in actors.iter().zip(pending_deaths.iter_mut()){
                if let Some(death)=pending.take(){i.life.commands.entity(npc.entity).insert(death);}
            }return Err(error)
        }
    }
    //All same-stack callbacks have observed the same pending cell. Insert
    //each newly created component only at this explicit actor-phase barrier.
    for(npc,pending)in actors.iter().zip(pending_deaths.iter_mut()){
        if let Some(death)=pending.take(){i.life.commands.entity(npc.entity).insert(death);}
    }Ok(())
}


