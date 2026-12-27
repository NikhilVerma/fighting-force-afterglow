//! ECS bridge for436490→433780, after dismount publication and before late movement.
use crate::game::PlayerPosesBeforeUpdate;
use super::*;
use bevy::ecs::system::SystemParam;
use crate::{actor_elevation::ActorElevation,actor_swing_marker::ActorSwingMarker,
    source_action_playback::SourceActionPlayback,vulkan_runtime::{VulkanRuntime,PlayerContactCounter},
    jet_ground_movement::{JetActionState,JetMovementState},enemy_combat::ComboState};
use super::{scripted_movement_owner::ScriptedActorPlayback,npc_action_state::PendingNpcReaction,
    npc_hit_feedback::NpcHitFeedback,vulkan_outgoing::{OutgoingNpc,DedicatedNpcState}};

#[derive(bevy::ecs::query::QueryData)]#[query_data(mutable)]
struct OrdinaryOwners{
    entity:Entity,slot:&'static ActorSlot,character:&'static CharacterId,body:&'static mut Body,
    fighter:&'static mut Fighter,brain:&'static mut EnemyBrain,equipment:&'static mut EnemyEquipment,
    combo:Option<&'static mut ComboState>,elevation:&'static mut ActorElevation,contacts:&'static mut ActorContactHistory,
    pose:Option<&'static SimulationPose>,feedback:Option<&'static mut NpcHitFeedback>,death:Option<&'static mut EnemyDeath>,
    reaction:Option<&'static mut EnemyReaction>,startup:Option<&'static EnemyStartupAction>,pending:&'static mut PendingNpcReaction,
    mounted:Option<&'static MountedRider>,scripted:Option<&'static mut ScriptedActorPlayback>,marker:Option<&'static mut ActorSwingMarker>,
    carry_state:Option<&'static mut super::actor_carry_state::ActorCarryState>,
    drop_state:Option<&'static mut super::ordinary_airborne_drop::OrdinaryDropState>,
    playback:Option<&'static mut SourceActionPlayback>,vulkan:Option<&'static mut VulkanRuntime>,
    jet_counters:Option<&'static mut JetActionState>,jet_runtime:Option<&'static mut super::jet_native_controller::JetRuntime>,
}
#[derive(SystemParam)]
pub(super) struct OrdinaryInputs<'w,'s>{
    session:Option<Res<'w,super::player_session::SessionPlayers>>,
    diagnostics: Option<ResMut<'w,crate::telemetry::Telemetry>>,
    other_target_bodies:super::missile_target_lifetime::OtherActorBodies<'w,'s>,
    life:super::vulkan_life::VulkanLifeServices<'w,'s>,drops:ResMut<'w,CorpseDrops>,
    art:Res<'w,CharacterAssets>,camera:Res<'w,CameraHeading>,rules:Res<'w,DamageRules>,motion:Res<'w,MotionMath>,
    collision:ResMut<'w,WorldCollision>,effects:ResMut<'w,WorldEffects>,time:Res<'w,Time<Fixed>>,
    catalog:Res<'w,EnemyTargetCatalog>,tables:Option<Res<'w,crate::vulkan_close_attack::CloseAttackTables>>,dev:Res<'w,DevStart>,
    pre_players:Res<'w,PlayerPosesBeforeUpdate>,aim:Res<'w,crate::player_aim::PlayerAim>,
    target_selection:ResMut<'w, crate::game::PlayerTargetSelections>,props:Query<'w,'s,&'static mut Prop>,
    bikes:Query<'w,'s,&'static mut BikeActor,Without<Enemy>>,stage:Res<'w,StageBlueprint>,
    cryo:Option<Res<'w,crate::cryo_chamber_host::CryoChamberRuntime>>,
    frame_geometry:Option<Res<'w,super::cached_actor_geometry::ActorFrameGeometry>>,
    controller_plan:Option<Res<'w,super::ordinary_actor_capability::ActorControllerPlan>>,
    sequence:Option<ResMut<'w,crate::scripted_object_runtime::SequenceObjects>>,
    identities:Query<'w,'s,(Entity,&'static ActorSlot,Has<Fighter>,Has<BikeActor>,Has<Player>)>,
    bike_rows:super::ordinary_passive_bike_roster::BikeRows<'w,'s>,
    actors:Query<'w,'s,OrdinaryOwners,(With<Enemy>,Without<Player>)>,
    
    pose_motion:crate::character_pose::PoseMotionParams<'w>,

    player:Query<'w,'s,(&'static ActorSlot,&'static CharacterId,&'static mut Body,&'static SimulationPose,
        &'static mut Fighter,&'static mut PlayerStride,&'static mut PlayerHeading,&'static mut PlayerEquipment,
        &'static mut PlayerContactCounter,&'static mut ActorContactHistory,&'static mut crate::actor_contact_effect::ActorContactEffect,&'static mut super::actor_carry_state::ActorCarryState,&'static ActorElevation,&'static crate::player_contact_grace::PlayerContactGrace,&'static mut super::player_action_completion::PlayerActionCompletion),(With<Player>,Without<Enemy>)>,
}
pub(super) fn advance(inputs: OrdinaryInputs) {
    if let Err(error) = try_advance(inputs) {
        error!("native rider controller: {error}");
    }
}

pub(super) fn try_advance(i:OrdinaryInputs)->Result<(),String>{
    try_advance_kinds(i,&super::ordinary_actor_capability::controller_kinds())
}
///Explicit capability set keeps new table joins separate from factory admission.
pub(super) fn try_advance_kinds(i:OrdinaryInputs,kinds:&[i16])->Result<(),String>{
    try_advance_selected(i,kinds,None,CallPhase::Full).map(|_|())
}
///42C560 callback boundary. Regather the live ECS roster for each slot;
///caller supplies its verified common-family capability set explicitly.
pub(super) fn try_advance_slot_kinds(In((slot,kinds)):In<(u8,Vec<i16>)>,i:OrdinaryInputs)->Result<(),String>{
    if !(2..8).contains(&slot){return Err("ordinary controller slot outside2..7".into())}
    try_advance_selected(i,&kinds,Some(slot),CallPhase::Full).map(|_|())
}
#[derive(Clone,Copy)]enum CallPhase{Full,Prepare,Resume,}
fn prepare_slot(In((slot,kinds)):In<(u8,Vec<i16>)>,i:OrdinaryInputs)->Result<Option<Entity>,String>{try_advance_selected(i,&kinds,Some(slot),CallPhase::Prepare)}
fn resume_slot(In((slot,kinds)):In<(u8,Vec<i16>)>,i:OrdinaryInputs)->Result<Option<Entity>,String>{try_advance_selected(i,&kinds,Some(slot),CallPhase::Resume)}
///Same-stack source call: all borrowed queries end before live37CE0, then the
///same actor resumes contacts/events/action before the next dispatcher slot.
pub(super) fn advance_slot_exclusive(world:&mut World,slot:u8,kinds:&[i16])->Result<(),String>{
 use bevy::ecs::system::RunSystemOnce;
 if !(2..8).contains(&slot){return Err("ordinary continuation slot outside2..7".into())}
 let held=world.run_system_once_with(prepare_slot,(slot,kinds.to_vec())).map_err(|e|format!("ordinary prefix system: {e}"))??;
 if let Some(entity)=held{
  super::ordinary_held_follow_world::advance(world,entity)?;
  if super::actor_presence::slot(world,slot)?!=Some(entity){return Err("ordinary held continuation actor identity changed".into())}
  let unexpected=world.run_system_once_with(resume_slot,(slot,kinds.to_vec())).map_err(|e|format!("ordinary resume system: {e}"))??;
  if unexpected.is_some(){return Err("ordinary resume attempted to repeat held prefix".into())}
 }
 Ok(())
}



fn try_advance_selected(mut i:OrdinaryInputs,kinds:&[i16],only_slot:Option<u8>,phase:CallPhase)->Result<Option<Entity>,String>{
    let wanted=i.actors.iter().filter(|actor|kinds.contains(&actor.brain.source_type)&&only_slot.is_none_or(|slot|actor.slot.0==slot)).count();
    if wanted==0{return Ok(None)}
    for actor in i.actors.iter(){
        if kinds.contains(&actor.brain.source_type)&&only_slot.is_none_or(|slot|actor.slot.0==slot){
            let source_stage=i.stage.stage_id.campaign_index().ok_or("ordinary source stage absent")?as i32;
            let source_tick=i32::try_from(i.life.run.ticks.checked_add(1).ok_or("ordinary clock overflow")?).map_err(|_|"ordinary source tick exceeds signed clock")?;
            if !fighting_force_pc_core::pc_actor_controller_wrappers::delegates_ordinary(actor.brain.source_type,source_stage,source_tick){
                return Err("special controller must execute its source wrapper before ordinary continuation".into())
            }
            if actor.scripted.is_none()||actor.combo.is_none()||actor.marker.is_none()||actor.feedback.is_none(){
                return Err("allocated rider lacks complete canonical ordinary owner bundle".into())
            }
            if actor.playback.is_some()||actor.vulkan.is_some()||actor.jet_counters.is_some()||actor.jet_runtime.is_some(){
                return Err("ordinary rider has contradictory dedicated action owners".into())
            }
        }
    }
    if i.controller_plan.is_some()&&i.frame_geometry.is_none(){return Err("source controller plan requires pre-player frame geometry preparation".into())}
    if let Some(cache)=i.frame_geometry.as_deref(){if cache.stage()!=Some(&i.stage.stage_id){return Err("ordinary frame geometry stage mismatch".into())}}
    let tables=i.tables.as_deref().ok_or("ordinary rider present without actual MVS tables")?;
    let tick=i.life.run.ticks.checked_add(1).ok_or("ordinary clock overflow")?;
    let source_tick=i32::try_from(tick).map_err(|_|"ordinary clock outside signed source integer")?;
    let dt=i.time.delta_secs();if !dt.is_finite()||dt<=0.0{return Err("ordinary fixed interval invalid".into())}
    let mut players:Vec<_>=i.player.iter_mut().collect();players.sort_by_key(|p|p.0.0);
    if players.is_empty()||players.len()>2||players.iter().enumerate().any(|(index,p)|usize::from(p.0.0)!=index){return Err("ordinary players must be unique contiguous source slots0..1".into())}
    if i.identities.iter().filter(|(_,_,_,_,player)|*player).count()!=players.len(){return Err("ordinary actual Player lacks complete controller receiver owners".into())}
    super::npc_player_roster::validate_rows(i.session.as_deref(),i.identities.iter().filter(|(_,_,_,_,p)|*p).map(|(e,s,..)|(e,s.0)).collect(),&players.iter().map(|p|p.0.0).collect::<Vec<_>>())?;
    //Validate every actual selected bank before any controller mutation.
    for(pslot,pcharacter,..)in &players{i.pose_motion.for_actor(true,**pslot,**pcharacter).map_err(|error|format!("ordinary player bank: {error:?}"))?;}
    let mut actors:Vec<_>=i.actors.iter_mut().collect();actors.sort_by_key(|actor|actor.slot.0);
    let mut pending_deaths=vec![None;actors.len()];
    for index in 0..actors.len(){
        if !kinds.contains(&actors[index].brain.source_type)||only_slot.is_some_and(|slot|actors[index].slot.0!=slot){continue}
        let slot=actors[index].slot.0 as usize;
        if slot>=8||!i.life.slots.occupied[slot]{continue}
        let mut ray=[fighting_force_pc_core::pc_item_projectile_selectors::ActorHitCandidate{
            animation_slot:0x93,root_y:0,height:0,x_fixed:0,z_fixed:0,byte_78:-1,byte_7a:-1,health:0};8];
        let mut impact=[fighting_force_pc_core::pc_item_projectile_impacts::ActorImpactCandidate{
            kind:-1,action:0x93,health:0,x_fixed:0,z_fixed:0,projectile_immunity:0};8];
        for(pslot,pcharacter,pbody,ppose,pfighter,stride,_heading,equipment,_counter,_contacts,_electrical,_carry,elevation,grace,completion)in &players{
            let at=usize::from(pslot.0);let owner=PlayerSlot::new(pslot.0)?;
            let selected=i.pose_motion.for_actor(true,**pslot,**pcharacter).map_err(|error|format!("ordinary ray player bank: {error:?}"))?;
            let retain=super::player_action_completion::preserves_decoded(Some(completion),**pslot)?;
            let pose=if retain{(**ppose).clone()}else{crate::character_pose::select_simulation_pose(&i.art,selected,&i.life.run,&i.life.items,&i.life.grapple,**pslot,**pcharacter,pfighter,pbody,Some(stride),Some(equipment),None,None,None,None,None,None,Some(ppose))};
            ray[at].root_y=super::missile_runtime::pose_root_y(&i.art,**pcharacter,&pose)?;ray[at].height=elevation.source_fixed();
            let links=super::pair_link_projection::player_target(**pslot,&i.life.grapple,&i.life.enemy_grab);
            ray[at].byte_78=links.held_by.map_or(-1,|s|s.0 as i8);ray[at].byte_7a=links.holding.map_or(-1,|s|s.0 as i8);
            impact[at].projectile_immunity=grace.remaining() as i16;
            let _=owner;
        }
        
        for actor in actors.iter(){
            let at=usize::from(actor.slot.0);if at>=8{return Err("ordinary NPC slot outside source pool".into())}
            if !i.life.slots.occupied[at]{continue}
            let links=i.life.enemy_grab.links(*actor.slot);
            let held_by=i.life.grapple.links(*actor.slot).held_by.or(links.held_by);
            ray[at].root_y=actor.scripted.as_ref().map(|p|p.roots()[0]).or_else(||actor.playback.as_ref().map(|p|p.roots()[0]))
                .or_else(||actor.pose.and_then(|p|p.vertical_root)).unwrap_or(0);
            ray[at].height=actor.elevation.source_fixed();ray[at].byte_78=held_by.map_or(-1,|s|s.0 as i8);
            ray[at].byte_7a=links.holding.map_or(-1,|s|s.0 as i8);
            impact[at].projectile_immunity=actor.brain.spawn_grace_remaining as i16;
        }
        for (entity,slot,has_fighter,is_bike,_) in i.identities.iter(){
            if slot.0<2||slot.0>=8||!i.life.slots.occupied[usize::from(slot.0)]||has_fighter{continue}
            if !is_bike{return Err("allocated non-Fighter NPC lacks a source selector owner".into())}
            let(actual_slot,body,playback,elevation,integrity)=i.bike_rows.get(entity)
                .map_err(|_|"allocated Bike51 lacks actual Body/playback/elevation/integrity selector owner")?;
            if actual_slot!=slot||playback.source_identity().0!=51{return Err("bike selector identity mismatch".into())}
            let player_links=i.life.grapple.links(*slot);let npc_links=i.life.enemy_grab.links(*slot);
            ray[usize::from(slot.0)]=fighting_force_pc_core::pc_item_projectile_selectors::ActorHitCandidate{
                animation_slot:playback.action(),root_y:playback.roots()[0],height:elevation.source_fixed(),
                x_fixed:body.source_position.x,z_fixed:body.source_position.z,
                byte_78:player_links.held_by.or(npc_links.held_by).map_or(-1,|s|s.0 as i8),
                byte_7a:player_links.holding.or(npc_links.holding).map_or(-1,|s|s.0 as i8),health:integrity.current_integrity()};
            //40F7F0 excludes51 before its shared damage receiver, even when437800 selects it.
            impact[usize::from(slot.0)].kind=51;
        }
        let(before,rest)=actors.split_at_mut(index);let(owner,after)=rest.split_first_mut().ok_or("ordinary current actor disappeared")?;
        let(pb,pr)=pending_deaths.split_at_mut(index);let(owner_pending,pa)=pr.split_first_mut().ok_or("ordinary pending death cell absent")?;
        let mut npcs:Vec<_>=before.iter_mut().chain(after.iter_mut()).zip(pb.iter_mut().chain(pa.iter_mut()))
            .filter(|(npc,_)|i.life.slots.occupied[usize::from(npc.slot.0)]).map(|(npc,pending)|{
            let dedicated=if let Some(playback)=npc.scripted.as_deref_mut(){Some(DedicatedNpcState::Scripted{playback})}else{
                match(npc.playback.as_deref_mut(),npc.jet_counters.as_deref_mut(),npc.jet_runtime.as_deref_mut(),npc.vulkan.as_deref_mut()){
                    (Some(playback),Some(counters),Some(runtime),None)=>Some(DedicatedNpcState::Jet{playback,counters,runtime}),
                    (Some(playback),None,None,Some(runtime))=>Some(DedicatedNpcState::Vulkan{playback,runtime}),_=>None}};
            OutgoingNpc{elevation:&mut npc.elevation,contacts:&mut npc.contacts,entity:npc.entity,slot:*npc.slot,
                body:&npc.body,fighter:&mut npc.fighter,brain:&mut npc.brain,character:*npc.character,equipment:&mut npc.equipment,
                pose:npc.pose,reaction:npc.reaction.as_deref_mut(),startup:npc.startup,pending_reaction:Some(&mut npc.pending),dedicated,
                mounted:npc.mounted,death:npc.death.as_deref_mut(),hit_feedback:npc.feedback.as_deref_mut(),pending_death:Some(pending)}
        }).collect();
        let cached_pose=owner.pose;
        let origin=[owner.body.source_position.x,owner.elevation.source_fixed(),owner.body.source_position.z];let cached_heading=owner.brain.heading_index;
        //Standalone research fixtures without a plan keep their explicit
        //entry sampler. The production plan requires the427BC0 frame cache.
        let fallback_geometry=if i.frame_geometry.is_none(){Some(super::cached_actor_geometry::CachedActorGeometry::sample(&i.art,
            owner.scripted.as_deref().ok_or("ordinary actual retained skeleton absent")?,origin,cached_heading,i.camera.pose())?)}else{None};
        let geometry=if let Some(cache)=i.frame_geometry.as_deref(){cache.view(owner.entity,*owner.slot)}else{
            super::cached_actor_geometry::GeometryView::Retained(fallback_geometry.as_ref().expect("research entry geometry"))};
        let mut close_players=Vec::new();
        for(pslot,pcharacter,pbody,ppose,pfighter,stride,heading,equipment,counter,pcontacts,electrical,carry,elevation,grace,completion)in players.iter_mut(){
            let kind=super::scripted_npc_planner::player_kind(**pcharacter)?;
            let present=super::actor_presence::project(**pslot,true,kind,Some(&i.life.lives))?.is_some();
            let origin=[pbody.source_position.x,elevation.source_fixed(),pbody.source_position.z];
            let hands=if !present{
                //Removed rows cannot receive contacts and may have no frame-cache entry.
                //Keep real retained-pose geometry for any independent attribution callback.
                [i.art.simulation_joint_point_fixed(**pcharacter,ppose,3,origin,heading.index,i.camera.pose())?,
                 i.art.simulation_joint_point_fixed(**pcharacter,ppose,2,origin,heading.index,i.camera.pose())?]
            }else if let Some(cache)=i.frame_geometry.as_deref(){
                let entity=i.identities.iter().find(|(_,at,..)|*at==*pslot).map(|row|row.0).ok_or("ordinary player geometry identity absent")?;
                let view=cache.view(entity,**pslot);
                [view.joint(&i.art,3,i.camera.pose())?,view.joint(&i.art,2,i.camera.pose())?]
            }else{[i.art.simulation_joint_point_fixed(**pcharacter,ppose,3,origin,i.pre_players.for_actor(**pslot)?.heading,i.camera.pose())?,
                i.art.simulation_joint_point_fixed(**pcharacter,ppose,2,origin,i.pre_players.for_actor(**pslot)?.heading,i.camera.pose())?]};
            close_players.push(super::scripted_npc_planner::ClosePlayer{completion,pose:ppose,present,elevation:elevation.source_fixed(),grace:grace.remaining(),
                carry,electrical,slot:pslot.0,character:**pcharacter,fighter:pfighter,body:pbody,stride,heading,equipment,contacts:pcontacts,contact_counter:counter,cached_hands:hands});
        }
        let mounted=owner.mounted.is_some()&&!owner.pending.mounted_cleared;
        let continuation_entity=owner.entity;
        let mut frame=super::scripted_ordinary_host::OrdinaryFrame{
            actor:super::scripted_recovery::RecoveryActor{slot:*owner.slot,body:&mut owner.body,fighter:&mut owner.fighter,brain:&mut owner.brain,
                equipment:&mut owner.equipment,combo:owner.combo.as_deref_mut().ok_or("ordinary canonical combo owner absent")?,elevation:&mut owner.elevation,
                animation:owner.scripted.as_deref_mut().ok_or("ordinary actual playback absent")?,contacts:&mut owner.contacts},
            services:super::scripted_recovery::RecoveryServices{art:&i.art,executable:i.art.executable(),items:&mut i.life.items,
                combat:&mut i.life.combat,enemy_grab:&mut i.life.enemy_grab,geometry:Some(geometry),camera:i.camera.pose(),tick},
            world:super::scripted_ordinary_world::OrdinaryWorld{diagnostics:i.diagnostics.as_deref_mut(),other_target_bodies:&i.other_target_bodies,bike_rows:&i.bike_rows,
                rays:super::scripted_weapon_world::ScriptedRayWorld{owner_entity:owner.entity,cached_pose,geometry,frame_geometry:i.frame_geometry.as_deref(),
                    owner_feedback:owner.feedback.as_deref_mut().ok_or("ordinary owner feedback absent")?,owner_pending:&mut owner.pending,
                    owner_death:owner.death.as_deref_mut(),pending_death:owner_pending,npcs:&mut npcs,rules:&i.rules,god_mode:i.dev.god_mode,
                    camera:&i.camera,collision:&mut i.collision,run:&mut i.life.run,stage:&i.stage,sequence:i.sequence.as_deref_mut(),
                    props:&mut i.props,bikes:&mut i.bikes,commands:&mut i.life.commands,ray_candidates:ray,impact_candidates:impact},
                players:super::ordinary_players::OrdinaryPlayers{rows:close_players},
                grapple:&mut i.life.grapple,sounds:&mut i.life.sounds,effects:&mut i.effects,catalog:&i.catalog,tables,motion:&i.motion,dt,
                cached_heading,cached_origin:origin,rocket_lock:i.aim.front.then_some(i.aim.selected).flatten().map(|slot|i16::from(slot.0)),
                carry_state:owner.carry_state.as_deref_mut(),
                drop_state:owner.drop_state.as_deref_mut(),swing_marker:owner.marker.as_deref_mut().ok_or("ordinary source swing marker owner absent")?,target_selection:&mut i.target_selection},
            lives:&mut i.life.lives,slots:&mut i.life.slots,drops:&mut i.drops,global_flags:0,cryo:i.cryo.as_deref()};
        let result=match phase{
            CallPhase::Full=>super::scripted_ordinary_host::advance(&mut frame,mounted).map(|_|super::scripted_ordinary_host::Prepared::Complete),
            CallPhase::Prepare=>super::scripted_ordinary_host::prepare(&mut frame,mounted),
            CallPhase::Resume=>super::scripted_ordinary_host::resume(&mut frame),
            
            
            
        };drop(frame);drop(npcs);
        let suspended=matches!(&result,Ok(super::scripted_ordinary_host::Prepared::Held));
        if let Err(error)=result{
            for(actor,pending)in actors.iter_mut().zip(pending_deaths.iter_mut()){
                if let Some(death)=pending.take(){i.life.commands.entity(actor.entity).insert(death);}
                actor.pending.flush(&mut i.life.commands,actor.entity);
            }
            return Err(error)
        }
        if suspended{
            for(actor,pending)in actors.iter_mut().zip(pending_deaths.iter_mut()){
                if let Some(death)=pending.take(){i.life.commands.entity(actor.entity).insert(death);}
                actor.pending.flush(&mut i.life.commands,actor.entity);
            }
            return Ok(Some(continuation_entity))
        }
    }
    for(actor,pending)in actors.iter_mut().zip(pending_deaths.iter_mut()){
        if let Some(death)=pending.take(){i.life.commands.entity(actor.entity).insert(death);}
        actor.pending.flush(&mut i.life.commands,actor.entity);
    }
    let _=source_tick;Ok(None)
}
