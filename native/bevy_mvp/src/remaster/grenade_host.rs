//! Borrowed native40AB20/40AC60 world. The existing item loop owns its slot;
//! map callbacks and actor reads happen synchronously, without a copied roster.
use super::*;
use crate::content::StageBlueprint;
use super::super::{grenade_runtime::{self,BlastWorld,Services},npc_action_selection::{self,NpcActionOwner}};
use fighting_force_pc_core::{pc_grenade_explosion::{BlastActor,ActorBurstHit},pc_attack_object_scan::AttackRecord};

pub(super) struct Host<'a,'w,'s>{
    pub collision:&'a mut WorldCollision,
    pub props:&'a mut Query<'w,'s,&'static mut Prop>,
    pub stage:&'a StageBlueprint,
    pub sequence:Option<&'a mut crate::scripted_object_runtime::SequenceObjects>,
    pub characters:&'a CharacterAssets,
    pub camera:&'a CameraHeading,
    pub player:&'a mut PlayerActors<'w,'s>,
    pub roster:&'a item_players::Roster,
    pub enemies:&'a mut EnemyActors<'w,'s>,
    pub npc_owners:&'a mut Query<'w,'s,ItemNpcOwners,With<Enemy>>,
    pub histories:&'a mut Query<'w,'s,&'static mut crate::actor_contact_history::ActorContactHistory>,
    pub player_projection:&'a PlayerProjection<'w,'s>,
    pub bike_projection:&'a mut BikeProjection<'w,'s>,
    pub bike_ids:&'a Query<'w,'s,(Entity,&'static ActorSlot),With<super::super::BikeActor>>,
    pub bikes:&'a mut Query<'w,'s,&'static mut super::super::BikeActor,Without<Enemy>>,
    pub grapple:&'a super::super::PlayerGrapple,
    pub lives:&'a crate::player_life::PlayerLives,
    pub god_mode:bool,
    pub tick:u64,
}
impl BlastWorld for Host<'_,'_,'_>{
    fn record_count(&self)->usize{self.collision.source_collision_count()}
    fn record(&self,index:usize,s:&Services<'_>)->Result<AttackRecord,String>{
        let order=self.collision.object_order_for_record(index);
        let prop=order.and_then(|order|self.props.iter().find(|p|p.collision_order==order));
        let shape=self.collision.runtime_record(index,s.run.exit_barrier_open(),s.run.section==StageSection::GateOpened,prop.map(|p|p.collision_code))?;
        let counter=if order.is_some(){
            if let Some(prop)=prop{
                if self.collision.has_unrepresented_object_counter(index){return Err("physical record has competing Prop/collision counter owners".into())}
                (prop.health-1)as i16
            }else{self.collision.unrepresented_object_counter(index)?}
        }else{self.collision.map_counter(index).ok_or("grenade MPD counter owner absent")?};
        Ok(AttackRecord{geometry:shape.geometry,collision_code:shape.collision_gate,hits_minus_one:counter,
            callback_index:0,has_object:self.collision.callback_target(index).is_some(),object_index:order})
    }
    fn set_record_counter(&mut self,index:usize,value:i16)->Result<(),String>{
        if let Some(order)=self.collision.object_order_for_record(index){
            if let Some(mut prop)=self.props.iter_mut().find(|p|p.collision_order==order){
                if self.collision.has_unrepresented_object_counter(index){return Err("physical record has competing Prop/collision counter owners".into())}
                prop.health=i32::from(value)+1;Ok(())
            }else{self.collision.set_unrepresented_object_counter(index,value)}
        }else{self.collision.set_map_counter(index,value)}
    }
    fn object_callback(&mut self,index:usize,point:[i32;3],s:&mut Services<'_>)->Result<(),String>{
        super::super::projectile_map_contact::apply_null_actor_record(self.collision,self.stage,s.run,s.items,s.effects,s.combat,s.sounds,
            self.props,index,point,self.camera.current,self.sequence.as_deref_mut()).map(|_|())
    }
    fn actor(&self,slot:u8,s:&Services<'_>)->Result<Option<BlastActor>,String>{
        if let Some(row) = self.roster.get(usize::from(slot)) {
            let (entity,fighter,body,_,stride,equipment,_) = self.player.get(row.entity)
                .map_err(|_| "Grenade player disappeared")?;
            let(character,_,grace)=self.player_projection.get(entity).map_err(|_|"grenade player identity owner absent")?;
            let kind=character.player_source_kind().ok_or("grenade player source kind absent")?;
            if super::super::actor_presence::project(ActorSlot(slot),true,kind,Some(self.lives))?.is_none(){return Ok(None)}
            let action=super::super::player_held_victim_action_for_owner(row.seat,*character,fighter,stride,equipment,self.grapple,self.characters,
                s.items)?;
            return Ok(Some(BlastActor{slot,kind:character.player_source_kind().ok_or("grenade player source kind absent")?,
                action,grace:grace.remaining() as i16,health:fighter.health as i16,x_fixed:body.source_position.x,z_fixed:body.source_position.z}))
        }
        if let Some((entity,fighter,body,brain,_,reaction))=self.enemies.iter().find(|(_,_,_,_,id,_)|id.0==slot){
            if super::super::actor_presence::project(ActorSlot(slot),false,brain.source_type,None)?.is_none(){return Ok(None)}
            let owned=self.npc_owners.get(entity).map_err(|_|"grenade NPC lacks canonical action owner")?;
            let action=if let Some(scripted)=owned.scripted.as_deref(){scripted.action()}
                else if let Some(playback)=owned.playback.as_deref(){playback.action()}
                else if owned.pending.new_reaction.is_some()||(!owned.pending.startup_cleared&&owned.startup.is_some())||reaction.is_some(){
                    super::super::npc_action_state::action_slot(brain,reaction,owned.startup,Some(&owned.pending))
                }else if let Some(attack)=fighter.attack{match attack.clip{
                    super::super::AttackClip::SourceSlot(slot)|super::super::AttackClip::SelectedHold(slot)=>i32::from(slot),
                    super::super::AttackClip::Named(name)=>self.characters.contact_clip_slot(*owned.character,name)?}}
                else{super::super::npc_action_state::action_slot(brain,reaction,owned.startup,Some(&owned.pending))};
            return Ok(Some(BlastActor{slot,kind:brain.source_type,action,grace:brain.spawn_grace_remaining as i16,
                health:fighter.health as i16,x_fixed:body.source_position.x,z_fixed:body.source_position.z}))
        }
        if let Some((entity,_))=self.bike_ids.iter().find(|(_,id)|id.0==slot){
            let(body,playback,_,integrity)=self.bike_projection.get(entity).map_err(|_|"grenade bike51 lacks actual integrity/playback")?;
            return Ok(Some(BlastActor{slot,kind:51,action:playback.action(),grace:0,
                health:integrity.current_integrity(),x_fixed:body.source_position.x,z_fixed:body.source_position.z}))
        }
        Ok(None)
    }
    fn actor_hit(&mut self,hit:ActorBurstHit,s:&mut Services<'_>)->Result<(),String>{
        self.hit_actor(hit,s)
    }
}
impl Host<'_,'_,'_>{
    fn hit_actor(&mut self,hit:ActorBurstHit,s:&mut Services<'_>)->Result<(),String>{
        if let Some(row) = self.roster.get(usize::from(hit.slot)) {
            //Explicit native God policy: suppress player HP/reaction work,
            //without attributing or rolling back any preceding object effects.
            if self.god_mode{return Ok(())}
            let(entity,mut fighter,body,mut heading,mut stride,mut equipment,pose)=self.player.get_mut(row.entity).map_err(|_|"Grenade player disappeared")?;
            let(character,elevation,_)=self.player_projection.get(entity).map_err(|_|"grenade player identity absent")?;
            let kind=character.player_source_kind().ok_or("grenade player source kind absent")?;
            if super::super::actor_presence::project(ActorSlot(hit.slot),true,kind,Some(self.lives))?.is_none(){return Ok(())}
            let old_heading=heading.index;
            fighter.health=i32::from(hit.health_after);heading.index=hit.heading;
            fighter.facing=crate::enemy_steering::facing(hit.heading);
            if equipment.right.is_some()||equipment.left.is_some(){
                let pose=pose.ok_or("grenade player hand release lacks cached pose")?;
                let origin=[body.source_position.x,elevation.source_fixed(),body.source_position.z];
                let right=self.characters.simulation_joint_point_fixed(*character,pose,3,origin,old_heading,self.camera.pose())?;
                let left=self.characters.simulation_joint_point_fixed(*character,pose,2,origin,old_heading,self.camera.pose())?;
                equipment.release_hands(s.items,right,left)?;
            }
            let action=super::super::player_held_victim_action_for_owner(row.seat,*character,&fighter,&stride,&equipment,self.grapple,self.characters,s.items)?;
            if super::super::vulkan_outgoing::player_selection_accepted_for(action,&stride,self.characters,*character)?{
                fighter.attack=None;equipment.held_action=None;equipment.animation=None;equipment.pending=None;
                stride.moving=false;stride.turn_frame=None;
                self.histories.get_mut(entity).map_err(|_|"grenade player lacks canonical contact history")?.clear();
                stride.reaction=Some(HitReaction{clip:ReactionClip::FallRear,owner_slot:None,frame:1,entered_tick:self.tick});
            }
            return Ok(())
        }
        if let Some((entity,_))=self.bike_ids.iter().find(|(_,id)|id.0==hit.slot){
            let(_,mut playback,_,mut integrity)=self.bike_projection.get_mut(entity).map_err(|_|"grenade bike51 actual owners absent")?;
            integrity.set_source_integrity(hit.health_after);
            self.bikes.get_mut(entity).map_err(|_|"grenade bike51 kinematic owner absent")?.motion.set_source_heading(hit.heading);
            //51 allocation has FF hand aliases and no equipment-writing AI.
            //No dismount or synthesized death is performed by40AC60.
            let mut contacts=self.histories.get_mut(entity).map_err(|_|"grenade bike51 canonical contacts absent")?;
            playback.select_source_action(self.characters,&mut contacts,0x93)?;
            return Ok(())
        }
        let(entity,mut fighter,body,mut brain,_,mut reaction)=self.enemies.iter_mut()
            .find(|(_,_,_,_,slot,_)|slot.0==hit.slot).ok_or("grenade NPC slot disappeared")?;
        let old_heading=brain.heading_index;
        fighter.health=i32::from(hit.health_after);brain.heading_index=hit.heading;
        fighter.facing=crate::enemy_steering::facing(hit.heading);
        let mut owned=self.npc_owners.get_mut(entity).map_err(|_|"grenade NPC actual action owners absent")?;
        if owned.equipment.right.is_some()||owned.equipment.left.is_some(){
            let pose=owned.pose.ok_or("grenade NPC hand release lacks cached pose")?;
            let origin=[body.source_position.x,owned.elevation.source_fixed(),body.source_position.z];
            let right=self.characters.simulation_joint_point_fixed(*owned.character,pose,3,origin,old_heading,self.camera.pose())?;
            let left=self.characters.simulation_joint_point_fixed(*owned.character,pose,2,origin,old_heading,self.camera.pose())?;
            owned.equipment.release_hands(s.items,right,left)?;
        }
        //Only reaction metadata is preserved; source81/Fighter credit is never
        //written and the ordinary NPC controller remains the death owner.
        let previous_owner=super::super::npc_action_state::current_reaction(reaction.as_deref(),Some(&owned.pending)).and_then(|r|r.owner);
        let character=*owned.character;
        let bound=self.characters.bound_action_clip(character,0x93).is_some();
        let owner=if let Some(playback)=owned.scripted.as_deref_mut(){
            if owned.playback.is_some(){return Err("grenade NPC has two playback owners".into())}
            NpcActionOwner::Scripted(playback)
        }else if let Some(playback)=owned.playback.as_deref_mut(){
            match(owned.vulkan.as_deref_mut(),owned.jet.as_deref_mut()){
                (Some(counters),None)=>NpcActionOwner::Vulkan{playback,counters},
                (None,Some(counters))=>NpcActionOwner::Jet{playback,counters},
                _=>return Err("grenade NPC playback lacks one controller owner".into()),
            }
        }else{NpcActionOwner::Generic(super::super::npc_action_state::GenericNpcAction{
            reaction:reaction.as_deref_mut(),startup:owned.startup,pending:&mut owned.pending})};
        let mut contacts=self.histories.get_mut(entity).map_err(|_|"grenade NPC canonical contacts absent")?;
        let accepted=npc_action_selection::select_reaction(owner,self.characters,character,
            EnemyReaction::with_owner(EnemyReactionClip::FallRear,previous_owner,self.tick,bound),&mut contacts)?;
        if accepted{fighter.attack=None;brain.weapon_phase=None;}
        Ok(())
    }
}
