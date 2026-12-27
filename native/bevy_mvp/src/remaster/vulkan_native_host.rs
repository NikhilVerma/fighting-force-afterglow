//! Concrete world services for the dedicated native controller. One lifecycle
//! resource set also supplies combat/items/sounds; no duplicated ResMut owners.
use crate::game::PlayerPosesBeforeUpdate;
use super::*;
use super::vulkan_life::{LifeStep,VulkanLifeServices};
use super::vulkan_native_controller::{NativeActor,NativeServices,ControllerInputs};
use crate::{vulkan_planning::{self,PlanningInputs},vulkan_defense::{self,DefenseInputs,DefenseTarget},
    vulkan_contact::{self,ContactBoss,ContactPlayer,ContactServices},
    vulkan_runtime::{ElectricalContactState,PlayerContactCounter},vulkan_close_attack::{CloseAttackState,CloseAttackTables}};
use fighting_force_pc_core::{pc_vulkan_controller::AudioHost,pc_vulkan_actions::TargetGeometry,
    pc_collision::RuntimeShape,pc_enemy_movement::NearbyActor as PlanningNeighbor};
use bevy::ecs::system::SystemParam;



struct WorldHost<'a,'actors,'w,'s> {
    
    other_target_bodies:&'a super::missile_target_lifetime::OtherActorBodies<'w,'s>,
    frame_geometry:Option<&'a super::cached_actor_geometry::ActorFrameGeometry>,
    owner_elevation:&'a mut crate::actor_elevation::ActorElevation,
    life:&'a mut VulkanLifeServices<'w,'s>,players:super::npc_player_roster::NpcPlayerRoster<'a>,
    npcs:&'a mut [super::vulkan_outgoing::OutgoingNpc<'actors>],
    collision:&'a mut WorldCollision,stage:&'a StageBlueprint,
    props:&'a mut Query<'w,'s,&'static mut Prop>,bikes:&'a mut Query<'w,'s,&'static mut BikeActor,Without<Enemy>>,
    sequence:Option<&'a mut crate::scripted_object_runtime::SequenceObjects>,
    camera_heading:&'a CameraHeading,
    charge_transform:super::super::character_visual::ChargePointTransform<'a>,
    cached_boss_joint3:[i32;3],
    cached_boss_origin:[i32;3],cached_boss_heading:u16,
    map_records:Vec<fighting_force_pc_core::pc_item_projectile_selectors::MapHitRecord>,
    ray_candidates:[fighting_force_pc_core::pc_item_projectile_selectors::ActorHitCandidate;8],
    impact_candidates:[fighting_force_pc_core::pc_item_projectile_impacts::ActorImpactCandidate;8],
    art:&'a CharacterAssets,exe:&'a [u8],rules:&'a DamageRules,
    camera:super::super::camera_heading::CameraPose,effects:&'a mut WorldEffects,
    catalog:&'a EnemyTargetCatalog,shapes:&'a [RuntimeShape],claims:&'a [ActorClaim;6],
    neighbors:&'a [PlanningNeighbor;6],close:&'a mut CloseAttackState,tables:&'a CloseAttackTables,
    tick:i32,god_mode:bool,global_flags:u8,rocket_lock:Option<i16>,
}
enum WorldCall { Fan, Charge, Ray(fighting_force_pc_core::pc_item_projectile::Projectile) }
enum WorldReturn { Fan(bool), Charge, Ray(crate::vulkan_close_attack::RayResult) }
impl WorldHost<'_,'_,'_,'_> {
    fn outgoing(&mut self,a:&mut NativeActor<'_>,call:WorldCall)->Result<WorldReturn,String>{
        let mut players=self.players.outgoing(&self.life.grapple,&self.life.enemy_grab,self.art,&self.life.items)?;
        let position=[a.body.source_position.x,self.owner_elevation.source_fixed(),a.body.source_position.z];let heading=a.brain.heading_index;
        let active=self.collision.active_shapes(self.life.run.exit_barrier_open(),
            self.life.run.section==StageSection::GateOpened,
            self.props.iter().map(|p|(p.collision_order,p.collision_code)))?;
        let map_records=self.collision.projectile_records(&active);
        let owner=super::vulkan_outgoing::OutgoingNpc{elevation:self.owner_elevation,contacts:a.contacts,entity:a.entity,slot:a.slot,body:a.body,fighter:a.fighter,
            brain:a.brain,character:a.character,equipment:a.equipment,pose:Some(a.pose),reaction:None,startup:None,pending_reaction:None,
            dedicated:Some(super::vulkan_outgoing::DedicatedNpcState::Vulkan{playback:a.playback,runtime:a.runtime}),death:None,hit_feedback:None,pending_death:None,mounted:None};
        let mut victims:Vec<_>=self.npcs.iter_mut().map(|npc|super::vulkan_outgoing::OutgoingNpc{elevation:&mut *npc.elevation,contacts:&mut *npc.contacts,
            entity:npc.entity,slot:npc.slot,body:npc.body,fighter:&mut *npc.fighter,brain:&mut *npc.brain,
            character:npc.character,equipment:&mut *npc.equipment,pose:npc.pose,reaction:npc.reaction.as_deref_mut(),startup:npc.startup,pending_reaction:npc.pending_reaction.as_deref_mut(),
            dedicated:npc.dedicated.as_mut().map(super::vulkan_outgoing::DedicatedNpcState::reborrow),death:npc.death.as_deref_mut(),hit_feedback:npc.hit_feedback.as_deref_mut(),pending_death:npc.pending_death.as_deref_mut(),mounted:npc.mounted}).collect();
        let mut world=super::vulkan_outgoing::OutgoingWorld{owner,npcs:&mut victims,players:&mut players,
            services:super::vulkan_outgoing::OutgoingServices{grapple:Some(&mut self.life.grapple),frame_geometry:self.frame_geometry,art:self.art,exe:self.exe,rules:self.rules,camera:self.camera,
                items:&mut self.life.items,effects:self.effects,combat:&mut self.life.combat,sounds:&mut self.life.sounds,
                god_mode:self.god_mode},camera:self.camera_heading,map_records,
            ray_candidates:self.ray_candidates,impact_candidates:self.impact_candidates,
            commands:&mut self.life.commands,enemy_grab:&mut self.life.enemy_grab,bikes:self.bikes,
            map:super::vulkan_outgoing::NativeMap{collision:self.collision,stage:self.stage,run:&mut self.life.run,
                props:self.props,sequence_objects:self.sequence.as_deref_mut()},tick:self.tick as u64};
        match call {
            WorldCall::Fan=>world.fire_fan(position,heading as i16).map(|trace|WorldReturn::Fan(trace.hit)),
            WorldCall::Charge=>{world.charge_event(&self.charge_transform)?;Ok(WorldReturn::Charge)},
            WorldCall::Ray(projectile)=>world.trace_ray(projectile).map(WorldReturn::Ray),
        }
    }
    fn secondary_hit_at(&mut self,a:&mut NativeActor<'_>,point:[i32;3])->Result<bool,String>{
        let item_slot=a.equipment.right.ok_or("Vulkan secondary contact has no right alias")?;
        let mut players=self.players.outgoing(&self.life.grapple,&self.life.enemy_grab,self.art,&self.life.items)?;
        super::ordinary_enemy_events::secondary_hit(super::vulkan_outgoing::ContactAttacker{slot:a.slot.0,stats:a.fighter.stats,
            position:[a.body.source_position.x,self.owner_elevation.source_fixed(),a.body.source_position.z],heading:a.brain.heading_index,
            action:a.playback.action(),character:a.character,actor_type:50},a.contacts,item_slot,point,&mut players,
            super::vulkan_outgoing::OutgoingServices{grapple:Some(&mut self.life.grapple),frame_geometry:self.frame_geometry,art:self.art,exe:self.exe,rules:self.rules,camera:self.camera,
                items:&mut self.life.items,effects:self.effects,combat:&mut self.life.combat,sounds:&mut self.life.sounds,god_mode:self.god_mode},self.tick as u64)
    }
    fn player_action(&self,slot:u8)->Result<i32,String>{self.players.action(slot,&self.life.grapple,&self.life.enemy_grab,self.art,&self.life.items)}
    fn player_targets(&self)->Result<Vec<PlayerTarget>,String>{self.players.targets()}
    fn consume_close(&mut self,actor:&mut NativeActor<'_>)->Result<(),String>{
        if !actor.planning.close_attack_pending {return Ok(())}
        let Some(EnemyTarget::Player(slot))=actor.planning.target else{return Err("Vulkan pending close lacks player target".into())};
        let action=self.player_action(slot)?;let player=self.players.get(slot)?;
        let links=super::pair_link_projection::player_target(ActorSlot(slot),&self.life.grapple,&self.life.enemy_grab);
        let cached=self.cached_boss_joint3;
        let result=crate::vulkan_close_attack::consume_pending_native(self.art,self.exe,self.tables,self.catalog,
            crate::vulkan_close_attack::CloseAttackInput{actor_slot:actor.slot.0,position:actor.body.source_position,
                tick:self.tick,target:crate::vulkan_close_attack::CloseTarget{slot,
                    position:player.body.source_position,action,links},
                cached_joint3:Some(cached),rocket_lock:self.rocket_lock,
                rocket_target_position:super::missile_target_lifetime::launch_position(self.rocket_lock,
                    std::iter::once((actor.slot.0,actor.body.source_position))
                        .chain(self.players.rows.iter().map(|p|(p.slot,p.body.source_position)))
                        .chain(self.npcs.iter().map(|npc|(npc.slot.0,npc.body.source_position)))
                        .chain(self.other_target_bodies.iter().map(|(slot,body)|(slot.0,body.source_position))))?},self.close,actor.planning,
            actor.playback,actor.runtime,actor.contacts,&mut actor.brain.heading_index,actor.equipment,
            &mut self.life.items,&mut self.life.combat,&mut self.life.sounds,&mut UninstalledCloseCallbacks)?;
        if let Some(crate::vulkan_close_attack::CloseAttackResult {
            action:crate::vulkan_close_attack::CloseAttackAction::LeftRayCall{projectile,cooldown_until},..
        })=result {
            let WorldReturn::Ray(_result)=self.outgoing(actor,WorldCall::Ray(projectile))? else {
                return Err("invalid left-ray continuation".into());
            };
            //Source writes this after its synchronous impact callback. That
            //callback may select the owner/reset counters; keep those writes.
            actor.planning.next_attack_at=cooldown_until;
        }
        Ok(())
    }
}
//These branches fail at their precise missing synchronous boundary; the
//ordinary native MVS/melee/rocket chooser paths already execute normally.
struct UninstalledCloseCallbacks;
impl crate::vulkan_close_attack::CloseAttackHost for UninstalledCloseCallbacks {
    fn left_ray(&mut self,_:fighting_force_pc_core::pc_item_projectile::Projectile,_:&mut WorldItems)
        ->Result<crate::vulkan_close_attack::RayResult,String>{Err("native close left-ray callback not joined".into())}
    fn try_grab(&mut self,_:u8,_:u8)->Result<bool,String>{Err("native close grab callback not joined".into())}
}
impl AudioHost for WorldHost<'_,'_,'_,'_> {
    fn play(&mut self,id:i32,volume:i32,pitch:i32)->i32{self.life.sounds.push(id,volume,pitch);id}
    fn pitch(&mut self,id:i32,pitch:i32){self.life.sounds.set_frequency(id,pitch);}
    fn volume(&mut self,id:i32,volume:i32){self.life.sounds.set_volume(id,volume);}
}
impl NativeServices for WorldHost<'_,'_,'_,'_> {
    fn close_contact(&mut self,a:&mut NativeActor<'_>)->Result<(),String>{
        let mut players=self.players.vulkan_contacts(&self.life.grapple,&self.life.enemy_grab,self.art,&self.life.items)?;
        let result=vulkan_contact::resolve_contacts(ContactBoss{contacts:a.contacts,slot:a.slot.0,stats:a.fighter.stats,
            position:[a.body.source_position.x,0,a.body.source_position.z],pose:a.pose,
            heading:&mut a.brain.heading_index,height:a.playback.roots()[0],
            height_offset:0,runtime:a.runtime,planning:a.planning,
            playback:a.playback,equipment:a.equipment},&mut players,
            ContactServices{grapple:&mut self.life.grapple,frame_geometry:self.frame_geometry,art:self.art,executable:self.exe,rules:self.rules,god_mode:self.god_mode,camera:self.camera,
                items:&self.life.items,effects:self.effects,combat:&mut self.life.combat,sounds:&mut self.life.sounds},
            self.tick as u64);
        result
    }
    fn electrical_effect(&mut self,a:&mut NativeActor<'_>)->Result<(),String>{
        let flags=a.runtime.flags;let position=[a.body.source_position.x,0,a.body.source_position.z];
        self.effects.electrical_contact_effect(self.exe,flags,&mut a.runtime.joint_mask,&mut self.life.combat,
            |joint|{let joint=u8::try_from(joint).map_err(|_|"invalid electrical joint")?;if let Some(cache)=self.frame_geometry{cache.view(a.entity,a.slot).joint(self.art,joint,self.camera)}else{self.art.simulation_joint_point_fixed(a.character,a.pose,joint,position,a.brain.heading_index,self.camera)}})?;
        Ok(())
    }
    fn life(&mut self,a:&mut NativeActor<'_>)->Result<LifeStep,String>{
        let result=self.life.advance(a.entity,a.slot,a.character,a.body,a.brain,Some(a.pose),
            a.fighter,a.runtime,a.equipment,self.art,self.camera)?;
        if result==LifeStep::Entered {a.planning.target=None;a.planning.close_attack_pending=false;
            a.brain.target=None;a.brain.pickup=None;a.brain.weapon_phase=None;}
        Ok(result)
    }
    fn plan(&mut self,a:&mut NativeActor<'_>)->Result<(),String>{
        let players=self.player_targets()?;
        let out=vulkan_planning::plan(a.planning,a.playback,a.runtime,a.contacts,&mut a.brain.heading_index,
            PlanningInputs{art:self.art,catalog:self.catalog,items:&self.life.items,equipment:a.equipment,
                shapes:self.shapes,players:&players,claims:self.claims,neighbors:self.neighbors,executable:self.exe,
                slot:a.slot.0,position:a.body.source_position,tick:self.tick,
                claim_limit:i32::try_from(self.life.combat.claim_capacity()).map_err(|_|"Vulkan claim capacity exceeds source")?,
                run_available:self.art.bound_action_clip(a.character,0x57).is_some()})?;
        for (id,volume,pitch) in out.sounds {self.life.sounds.push(id,volume,pitch);}
        //00437480 writes shared00c735e4 even from navigation probes.
        //StageRun already owns that source side for object-hit callbacks.
        if let Some(face)=out.oriented_face {self.life.run.last_object_contact_side=i32::from(face);}
        a.brain.target=a.planning.target;
        a.brain.claim=if a.planning.target.is_none(){ClaimMode::Unassigned}else if a.planning.secondary_claim{ClaimMode::Secondary}else{ClaimMode::Primary};
        self.consume_close(a)
    }
    fn request_action(&mut self,a:&mut NativeActor<'_>,slot:u16)->Result<(),String>{
        vulkan_planning::request_action(self.art,&self.life.items,a.equipment,a.planning,a.playback,
            a.runtime,a.contacts,self.tick,i32::from(slot))?;self.consume_close(a)
    }
    fn joint_hit(&mut self,a:&mut NativeActor<'_>,selector:u8)->Result<bool,String>{
        let mut players=self.players.outgoing(&self.life.grapple,&self.life.enemy_grab,self.art,&self.life.items)?;
        let result=super::vulkan_outgoing::joint_hit(super::vulkan_outgoing::OutgoingBoss{slot:a.slot.0,stats:a.fighter.stats,
            position:[a.body.source_position.x,0,a.body.source_position.z],pose:a.pose,heading:a.brain.heading_index,
            action:a.playback.action()},selector,&mut players,super::vulkan_outgoing::OutgoingServices{grapple:Some(&mut self.life.grapple),frame_geometry:self.frame_geometry,art:self.art,exe:self.exe,
                rules:self.rules,camera:self.camera,items:&mut self.life.items,effects:self.effects,combat:&mut self.life.combat,
                sounds:&mut self.life.sounds,god_mode:self.god_mode},self.tick as u64)?;
        
        Ok(result.is_some())
    }
    fn hit_feedback(&mut self,a:&mut NativeActor<'_>)->Result<(),String>{
        super::vulkan_outgoing::hit_feedback(a.brain.source_type,&mut self.life.combat,&mut self.life.sounds);Ok(())
    }
    fn secondary_hit(&mut self,a:&mut NativeActor<'_>)->Result<bool,String>{
        //0042b4d0 uses right-hand alias+7e and the cached special point0.
        let item_slot=a.equipment.right.ok_or("Vulkan held event400 has no right-hand alias")?;
        let model=self.life.items.slots.get(item_slot).ok_or("Vulkan held alias outside pool")?.model_id;
        let point=if let Some(cache)=self.frame_geometry{cache.view(a.entity,a.slot).held(self.art,model,0,self.camera)?}else{self.art.simulation_held_contact_point_fixed(a.character,a.pose,model,0,
            self.cached_boss_origin,self.cached_boss_heading,self.camera)?};
        self.secondary_hit_at(a,point)
    }
    fn random(&mut self)->u32{self.life.combat.shared_random_word()}
    fn animation_event(&mut self,a:&mut NativeActor<'_>)->Result<(),String>{
        match a.playback.action(){0x111..=0x114=>self.outgoing(a,WorldCall::Charge).map(|_|()),
            _=>Err(format!("Vulkan event1000 action {:#x} has no verified installed callback",a.playback.action()))}
    }
    fn defensive_response(&mut self,a:&mut NativeActor<'_>)->Result<bool,String>{
        let target=if let Some(EnemyTarget::Player(slot))=a.planning.target{let action=self.player_action(slot)?;let player=self.players.get(slot)?;
            Some(DefenseTarget::from_player_history(slot,action,player.body.source_position,player.heading.index as i16,&player.stride.attack_history))}else{None};
        vulkan_defense::respond(self.art,DefenseInputs{geometry:self.frame_geometry.map(|c|c.view(a.entity,a.slot)),executable:self.exe,position:a.body.source_position,
            heading:a.brain.heading_index as i16,pose:a.pose,camera:self.camera,global_flags:self.global_flags,
            chance:a.brain.attack_chance,tick:self.tick as u64,target},a.planning,a.playback,a.runtime,a.contacts,a.equipment,
            &mut self.life.items,&mut self.life.combat)
    }
    fn target_geometry(&mut self,a:&mut NativeActor<'_>)->Result<TargetGeometry,String>{
        let Some(EnemyTarget::Player(slot))=a.planning.target else{return Err("Vulkan aim lacks player target".into())};
        let player=self.players.get(slot)?;
        let geometry=fighting_force_pc_core::pc_collision_math::enemy_angle_and_distance(self.exe,
            a.body.source_position.x>>16,a.body.source_position.z>>16,player.body.source_position.x>>16,player.body.source_position.z>>16)?;
        let turned=fighting_force_pc_core::pc_enemy_target::turn_toward_target(self.exe,
            a.body.source_position.x,a.body.source_position.z,a.brain.heading_index as i16,
            player.body.source_position.x,player.body.source_position.z)?;
        a.brain.heading_index=turned.heading_index as u16;
        Ok(TargetGeometry{turn:turned.angular_error,distance:geometry.approximate_distance})
    }
    fn charge_target(&mut self,a:&NativeActor<'_>)->Result<Option<(FixedPoint,ClaimMode)>,String>{
        match a.planning.target{Some(EnemyTarget::Player(slot))=>Ok(Some((self.players.get(slot)?.body.source_position,
            if a.planning.secondary_claim{ClaimMode::Secondary}else{ClaimMode::Primary}))),_=>Ok(None)}
    }
    fn volley(&mut self,a:&mut NativeActor<'_>)->Result<(),String>{
        //00403840 re-reads events for each fan, after synchronous impacts.
        for (bit,descriptor,x,z) in [(0x2000,0x6c,0,0xe0000),(0x4000,0x6a,-0xd0000,-0x70000),(0x8000,0x6b,0xd0000,-0x70000)] {
            if a.playback.events()&bit==0 {continue}
            if a.runtime.flags&2==0 {
                let first=self.charge_transform.point([x,-0xc00000,z])?;
                let second=self.charge_transform.point([x,-0x600000,z])?;
                self.effects.source_line_effect(fighting_force_pc_core::pc_line_effect::LineEffect{
                    descriptor,start:first,end:second,render_word:0x1000080,color:0xc0c0c0});
            }
            self.life.sounds.push(0x18,128,0x1800);
            let WorldReturn::Fan(hit)=self.outgoing(a,WorldCall::Fan)? else {return Err("invalid fan continuation".into())};
            a.runtime.volley_hits=a.runtime.volley_hits.wrapping_add(i32::from(hit));
        }
        if a.runtime.volley_hits<6 {
            if !a.playback.finished(){return Ok(())}
            self.life.combat.shared_random_word();
            if matches!(a.planning.target,Some(EnemyTarget::Player(_)))&&!a.planning.secondary_claim {
                let geometry=self.target_geometry(a)?;
                if geometry.turn> -0x800&&geometry.turn<0x800 {return self.request_action(a,0x10f)}
            }
        } else {a.runtime.volley_hits=0;}
        self.request_action(a,0x110)
    }
}

#[derive(bevy::ecs::query::QueryData)]
#[query_data(mutable)]
struct NpcOwners {
    elevation:&'static mut crate::actor_elevation::ActorElevation,
    scripted:Option<&'static mut super::scripted_movement_owner::ScriptedActorPlayback>,
    jet_counters:Option<&'static mut crate::jet_ground_movement::JetActionState>,
    jet_runtime:Option<&'static mut super::jet_native_controller::JetRuntime>,
    contacts:&'static mut crate::actor_contact_history::ActorContactHistory,
    entity:Entity,slot:&'static ActorSlot,body:&'static mut Body,fighter:&'static mut Fighter,
    brain:&'static mut EnemyBrain,character:&'static CharacterId,equipment:&'static mut EnemyEquipment,
    pose:Option<&'static SimulationPose>,reaction:Option<&'static mut EnemyReaction>,
    startup:Option<&'static EnemyStartupAction>,pending_reaction:&'static mut super::npc_action_state::PendingNpcReaction,
    playback:Option<&'static mut crate::source_action_playback::SourceActionPlayback>,
    runtime:Option<&'static mut crate::vulkan_runtime::VulkanRuntime>,
    planning:Option<&'static mut crate::vulkan_planning::VulkanPlanningState>,
    close:Option<&'static mut CloseAttackState>,mounted:Option<&'static MountedRider>,
}
#[derive(SystemParam)]
pub(super) struct NativeWorldInputs<'w,'s> {
    other_target_bodies:super::missile_target_lifetime::OtherActorBodies<'w,'s>,
    frame_geometry:Option<Res<'w,super::cached_actor_geometry::ActorFrameGeometry>>,
    life:VulkanLifeServices<'w,'s>,
    shared_audio:ResMut<'w,super::vulkan_bootstrap::SharedStageAudio>,
    art:Res<'w,CharacterAssets>,camera:Res<'w,CameraHeading>,rules:Res<'w,DamageRules>,
    collision:ResMut<'w,WorldCollision>,effects:ResMut<'w,WorldEffects>,
    pre_players:Res<'w,PlayerPosesBeforeUpdate>,catalog:Res<'w,EnemyTargetCatalog>,tables:Option<Res<'w,CloseAttackTables>>,dev:Res<'w,DevStart>,
    props:Query<'w,'s,&'static mut Prop>,
    bikes:Query<'w,'s,&'static mut BikeActor,Without<Enemy>>,stage:Res<'w,StageBlueprint>,
    sequence:Option<ResMut<'w,crate::scripted_object_runtime::SequenceObjects>>,aim:Res<'w,crate::player_aim::PlayerAim>,
    actors:Query<'w,'s,NpcOwners,(With<Enemy>,Without<Player>)>,
    
    
    pose_motion:crate::character_pose::PoseMotionParams<'w>,
    session:Option<Res<'w,super::player_session::SessionPlayers>>,
    player_markers:super::npc_player_query::Markers<'w,'s>,
    player:super::npc_player_query::Rows<'w,'s>,
}

/// Normal scheduled entry reports one precise boundary failure. Focused
/// composed fixtures use the fallible entry below so failures cannot pass.
pub(super) fn advance_native_vulkan(inputs:NativeWorldInputs) {
    if let Err(error)=try_advance_native_vulkan(inputs){error!("native Vulkan: {error}");}
}
pub(super) fn try_advance_native_vulkan(inputs:NativeWorldInputs)->Result<(),String> {try_advance_selected(inputs,None)}
pub(super) fn try_advance_native_vulkan_slot(In(slot):In<u8>,inputs:NativeWorldInputs)->Result<(),String>{
    if !(2..8).contains(&slot){return Err("Vulkan controller slot outside2..7".into())}
    try_advance_selected(inputs,Some(slot))
}
fn try_advance_selected(mut inputs:NativeWorldInputs,only_slot:Option<u8>)->Result<(),String> {
    //The system is registered in the common NPC phase. Ordinary stages do
    //not load Vulkan MVS tables and need neither a player nor map work here.
    if !inputs.actors.iter().any(|actor|actor.runtime.is_some()&&only_slot.is_none_or(|slot|actor.slot.0==slot)){return Ok(());}
    let Some(tables)=inputs.tables.as_deref() else {
        return Err("native Vulkan actor present without loaded close-attack tables".into());
    };
    let tick=i32::try_from(inputs.life.run.ticks.checked_add(1).ok_or("Vulkan clock overflow")?)
        .map_err(|_|"Vulkan clock exceeds source integer")?;
    let active=inputs.collision.active_shapes(inputs.life.run.exit_barrier_open(),
        inputs.life.run.section==StageSection::GateOpened,
        inputs.props.iter().map(|p|(p.collision_order,p.collision_code)))
        .map_err(|error|format!("Vulkan collision: {error}"))?;
    super::npc_player_query::validate(&inputs.player,&inputs.player_markers,inputs.session.as_deref(),&inputs.pose_motion)?;
    let map_records=inputs.collision.projectile_records(&active);
    let mut owners:Vec<_>=inputs.actors.iter_mut().collect();owners.sort_by_key(|a|a.slot.0);
    for index in 0..owners.len() {
        if owners[index].runtime.is_none()||only_slot.is_some_and(|slot|owners[index].slot.0!=slot){continue}
        let mut claims=[ActorClaim{character_type:-1,health:0,target_mode:0,target_index:-1,held_item:-1};6];
        let mut neighbors=[PlanningNeighbor::absent();6];
        for owner in &owners {
            let i=owner.slot.0.checked_sub(2).map(usize::from).filter(|&i|i<6)
                .ok_or_else(||format!("Vulkan NPC roster slot{} outside2..7",owner.slot.0))?;
            let target=owner.planning.as_ref().map_or(owner.brain.target,|p|p.target);
            let secondary=owner.planning.as_ref().map_or(owner.brain.claim==ClaimMode::Secondary,|p|p.secondary_claim);
            let mode=match target{Some(EnemyTarget::Item(_))=>4,Some(EnemyTarget::Player(_))=>if secondary{2}else{1},None=>0};
            let target_index=match target{Some(EnemyTarget::Player(s))=>i32::from(s),Some(EnemyTarget::Item(s))=>s as i32,None=>-1};
            let health=i16::try_from(owner.fighter.health).map_err(|_|"Vulkan roster HP exceeds source short")?;
            claims[i]=ActorClaim{character_type:owner.brain.source_type,health,target_mode:mode,target_index,
                held_item:owner.equipment.right.map_or(-1,|s|s as i8)};
            neighbors[i]=PlanningNeighbor{character_type:owner.brain.source_type,health,
                x_fixed_16_16:owner.body.source_position.x,z_fixed_16_16:owner.body.source_position.z,
                target_mode:mode,target_index};
        }
        let empty_ray=fighting_force_pc_core::pc_item_projectile_selectors::ActorHitCandidate{
            animation_slot:0x93,root_y:0,height:0,x_fixed:0,z_fixed:0,byte_78:-1,byte_7a:-1,health:0};
        let(mut ray_candidates,mut impact_candidates)=super::npc_player_query::project_rays(&inputs.player,&inputs.pose_motion,&inputs.art,&inputs.life.run,&inputs.life.items,&inputs.life.grapple,&inputs.life.enemy_grab,&inputs.life.lives)?;
        
        for npc in &owners {
            let i=usize::from(npc.slot.0);if i>=8 {return Err("native actor slot outside pool".into());}
            let links=inputs.life.enemy_grab.links(*npc.slot);
            let player_hold=inputs.life.grapple.links(*npc.slot);
            let held_by=player_hold.held_by.or(links.held_by);
            ray_candidates[i]=fighting_force_pc_core::pc_item_projectile_selectors::ActorHitCandidate{
                root_y:npc.scripted.as_ref().map(|p|p.roots()[0]).or_else(||npc.playback.as_ref().map(|p|p.roots()[0])).or_else(||npc.pose.and_then(|p|p.vertical_root)).unwrap_or(0),
                height:npc.elevation.source_fixed(),
                byte_78:held_by.map_or(-1,|s|s.0 as i8),byte_7a:player_hold.holding.or(links.holding).map_or(-1,|s|s.0 as i8),..empty_ray};
            impact_candidates[i].projectile_immunity=i16::try_from(npc.brain.spawn_grace_remaining)
                .unwrap_or_else(|_|npc.brain.spawn_grace_remaining as i16);
        }
        let (before,rest)=owners.split_at_mut(index);let (owner,after)=rest.split_first_mut().ok_or("Vulkan owner disappeared from roster")?;
        //Borrow each other NPC once. The current boss remains split out, so
        //synchronous impacts never alias its component query or omit victims.
        let mut npcs:Vec<_>=before.iter_mut().chain(after.iter_mut()).map(|npc|{
            let dedicated=if let Some(playback)=npc.scripted.as_deref_mut(){
                Some(super::vulkan_outgoing::DedicatedNpcState::Scripted{playback})
            }else{match (npc.playback.as_deref_mut(),npc.runtime.as_deref_mut(),npc.jet_counters.as_deref_mut(),npc.jet_runtime.as_deref_mut()){
                (Some(playback),Some(runtime),None,None)=>Some(super::vulkan_outgoing::DedicatedNpcState::Vulkan{playback,runtime}),
                (Some(playback),None,Some(counters),Some(runtime))=>Some(super::vulkan_outgoing::DedicatedNpcState::Jet{playback,counters,runtime}),
                _=>None}};
            super::vulkan_outgoing::OutgoingNpc{elevation:&mut npc.elevation,contacts:&mut npc.contacts,entity:npc.entity,slot:*npc.slot,body:&npc.body,
                fighter:&mut npc.fighter,brain:&mut npc.brain,character:*npc.character,equipment:&mut npc.equipment,
                pose:npc.pose,reaction:npc.reaction.as_deref_mut(),startup:npc.startup,pending_reaction:Some(&mut npc.pending_reaction),dedicated,death:None,hit_feedback:None,pending_death:None,mounted:npc.mounted}
        }).collect();
        let (Some(playback),Some(runtime),Some(planning),Some(close),Some(pose))=(owner.playback.as_deref_mut(),
            owner.runtime.as_deref_mut(),owner.planning.as_deref_mut(),owner.close.as_deref_mut(),owner.pose) else {
            return Err(format!("Vulkan slot{} missing dedicated state/pose",owner.slot.0));
        };
        let charge_transform=if let Some(cache)=inputs.frame_geometry.as_deref(){cache.charge_transform(&inputs.art,owner.entity,*owner.slot,inputs.camera.pose())?}else{inputs.art.vulkan_charge_point_transform(pose,
            [owner.body.source_position.x,owner.elevation.source_fixed(),owner.body.source_position.z],owner.brain.heading_index,inputs.camera.pose())
            .map_err(|error|format!("native Vulkan cached transform: {error}"))?};
        let cached_boss_joint3=if let Some(cache)=inputs.frame_geometry.as_deref(){cache.view(owner.entity,*owner.slot).joint(&inputs.art,3,inputs.camera.pose())?}else{inputs.art.simulation_joint_point_fixed(*owner.character,pose,3,
            [owner.body.source_position.x,owner.elevation.source_fixed(),owner.body.source_position.z],owner.brain.heading_index,inputs.camera.pose())
            .map_err(|error|format!("native Vulkan cached hand: {error}"))?};
        let players=super::npc_player_query::borrow(&mut inputs.player,&inputs.art,&inputs.life.lives,inputs.frame_geometry.as_deref(),&inputs.pre_players,&inputs.camera)?;
        let cached_boss_origin=[owner.body.source_position.x,owner.elevation.source_fixed(),owner.body.source_position.z];
        let cached_boss_heading=owner.brain.heading_index;
        runtime.audio=inputs.shared_audio.vulkan();
        let mut actor=NativeActor{contacts:&mut owner.contacts,entity:owner.entity,slot:*owner.slot,character:*owner.character,fighter:&mut owner.fighter,
            body:&mut owner.body,brain:&mut owner.brain,playback,runtime,planning,equipment:&mut owner.equipment,pose};
        let mut host=WorldHost{other_target_bodies:&inputs.other_target_bodies,frame_geometry:inputs.frame_geometry.as_deref(),owner_elevation:&mut owner.elevation,life:&mut inputs.life,npcs:&mut npcs,collision:&mut inputs.collision,
            stage:&inputs.stage,props:&mut inputs.props,bikes:&mut inputs.bikes,sequence:inputs.sequence.as_deref_mut(),
            camera_heading:&inputs.camera,charge_transform,cached_boss_joint3,
            cached_boss_origin,cached_boss_heading,map_records:map_records.clone(),ray_candidates,impact_candidates,players,art:&inputs.art,exe:inputs.art.executable(),
            rules:&inputs.rules,camera:inputs.camera.pose(),effects:&mut inputs.effects,catalog:&inputs.catalog,
            shapes:active.runtime_shapes(),claims:&claims,neighbors:&neighbors,close,tables,tick,
            god_mode:inputs.dev.god_mode,global_flags:0,
            rocket_lock:inputs.aim.front.then_some(inputs.aim.selected).flatten().map(|slot|i16::from(slot.0))};
        let result=super::vulkan_native_controller::advance(&mut actor,
            ControllerInputs{art:&inputs.art,executable:inputs.art.executable(),tick},&mut host);
        //Source globals are shared even when a later synchronous callback
        //fails. Never roll back an already-issued audio prefix/channel write.
        inputs.shared_audio.apply_vulkan(&actor.runtime.audio);
        result.map_err(|error|format!("Vulkan slot{} boundary: {error}",owner.slot.0))?;
    }
    Ok(())
}




