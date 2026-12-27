//! Actual borrowed433780 host for a detached rider. This is intentionally not
//! scheduled until all reachable synchronous continuations are joined.
use super::*;
use super::{ordinary_enemy_controller::{self,Host,Step},ordinary_enemy_actions::World as ActionWorld,
    scripted_recovery::{RecoveryActor,RecoveryServices},scripted_ordinary_world::OrdinaryWorld,
    scripted_ordinary_services};

pub(super) struct OrdinaryFrame<'actor,'resource,'actors,'w,'s>{
    pub actor:RecoveryActor<'actor>,pub services:RecoveryServices<'resource>,
    pub world:OrdinaryWorld<'resource,'actors,'w,'s>,pub lives:&'resource mut PlayerLives,
    pub slots:&'resource mut ActorSlots,pub drops:&'resource mut CorpseDrops,
    pub global_flags:u8,
    pub cryo:Option<&'resource crate::cryo_chamber_host::CryoChamberRuntime>,
}
impl OrdinaryFrame<'_,'_,'_,'_,'_>{
    fn death(&self)->Option<&EnemyDeath>{self.world.rays.owner_death.as_deref().or(self.world.rays.pending_death.as_ref())}
    fn release_hands(&mut self)->Result<(),String>{
        let a=&mut self.actor;let s=&mut self.services;
        if a.equipment.right.is_none()&&a.equipment.left.is_none(){return Ok(())}
        let character=a.animation.character()?;
        let right=self.world.rays.geometry.joint(s.art,3,s.camera)?;
        let left=self.world.rays.geometry.joint(s.art,2,s.camera)?;
        a.equipment.release_hands(s.items,right,left)
    }
}
///436490's grace decrement happens even for a still-mounted rider. Mounted
///actors then return without running the detached ordinary controller.
fn enter_wrapper(frame:&mut OrdinaryFrame<'_,'_,'_,'_,'_>,mounted:bool)->Result<bool,String>{
    let kind=frame.actor.animation.source_identity().0;
    if !fighting_force_pc_core::pc_actor_controller_wrappers::has_ordinary_clock(kind)||frame.actor.brain.source_type!=kind{return Err("ordinary rider host requires actual matching44..46 ownership".into())}
    if fighting_force_pc_core::pc_ordinary_actor_family::family(kind)==Some(fighting_force_pc_core::pc_ordinary_actor_family::OrdinaryActorFamily::Mounted){
        if frame.actor.brain.spawn_grace_remaining!=0{frame.actor.brain.spawn_grace_remaining=frame.actor.brain.spawn_grace_remaining.wrapping_sub(1);}
        if mounted{return Ok(false)}
    }else if mounted{return Err("direct ordinary source actor cannot use rider mount wrapper".into())}
    Ok(true)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub(super) enum Prepared{Complete,Held}
pub(super) fn prepare(frame:&mut OrdinaryFrame<'_,'_,'_,'_,'_>,mounted:bool)->Result<Prepared,String>{
 if !enter_wrapper(frame,mounted)?{return Ok(Prepared::Complete)}
 if ordinary_enemy_controller::before_held(frame)?.is_some(){return Ok(Prepared::Complete)}
 if frame.world.grapple.still_linked(frame.actor.slot){return Ok(Prepared::Held)}
 ordinary_enemy_controller::after_held(frame)?;Ok(Prepared::Complete)
}
pub(super) fn resume(frame:&mut OrdinaryFrame<'_,'_,'_,'_,'_>)->Result<Prepared,String>{
 ordinary_enemy_controller::after_held(frame)?;Ok(Prepared::Complete)
}
pub(super) fn advance(frame:&mut OrdinaryFrame<'_,'_,'_,'_,'_>,mounted:bool)->Result<Option<Step>,String>{
    if !enter_wrapper(frame,mounted)?{return Ok(None)}
    ordinary_enemy_controller::advance(frame).map(Some)
}
impl Host for OrdinaryFrame<'_,'_,'_,'_,'_>{
    type Error=String;
    fn death_age(&self)->i8{self.death().map_or(0,|death|death.counter as i8)}
    fn set_death_age(&mut self,age:i8){
        if let Some(death)=self.world.rays.owner_death.as_deref_mut(){death.counter=age as u8;}
        else if let Some(death)=self.world.rays.pending_death.as_mut(){death.counter=age as u8;}
        else{unreachable!("433780 updates death age only after nonzero actual/pending death owner")}
    }
    fn retire(&mut self)->Result<(),String>{
        let actor = &self.actor;
        self.world.grapple.forget_actor(actor.slot);
        self.slots.retire_striker(
            actor.slot,
            RetiredStriker::capture(
                actor.fighter, actor.body, actor.brain, actor.contacts, self.world.rays.owner_feedback,
            ),
        );
        self.world.rays.commands.entity(self.world.rays.owner_entity).despawn();
        self.drops.retire(self.services.combat,self.services.items,self.actor.body.source_position,self.services.camera.yaw)?;Ok(())
    }
    fn health(&self)->i32{self.actor.fighter.health}
    fn begin_death(&mut self)->Result<(),String>{
        if self.death_age()!=0{return Ok(())}
        self.actor.fighter.health=0;
        //433780 clears holder+7A before438EF0 clears victim+78. These two
        //pair resources own the actual links; no guessed raw actor field.
        if let Some(pair)=self.services.enemy_grab.pair_for_holder_mut(self.actor.slot).filter(|pair|pair.holder==self.actor.slot&&pair.attachment.holder_holds_victim()){
            pair.attachment.clear_both();pair.holder_action=None;
        }
        self.world.grapple.clear_pair_containing_victim(self.actor.slot);
        let voice=self.services.combat.actor_death_sound(self.actor.brain.source_type);
        self.world.sounds.push(voice.id as i32,voice.volume as i32,voice.pitch as i32);
        self.release_hands()?;
        super::npc_death::credit_last_player(self.lives,self.actor.brain.source_type,self.actor.fighter.last_damage_from);
        self.world.rays.run.kills=self.world.rays.run.kills.wrapping_add(1);
        *self.world.rays.pending_death=Some(EnemyDeath::new(self.services.tick));
        self.actor.fighter.attack=None;Ok(())
    }
    fn regenerate_living(&mut self)->Result<(),String>{
        scripted_ordinary_services::regenerate_living(self.actor.brain.source_type,self.services.tick,
            &mut self.actor.fighter.health,self.actor.fighter.maximum_health)
    }
    fn grace_remaining(&self)->i16{self.actor.brain.spawn_grace_remaining as i16}
    fn grace(&mut self)->Result<(),String>{
        if scripted_ordinary_services::grace(&mut self.actor,&self.services)?{self.world.plan(&mut self.actor,&mut self.services)?;}Ok(())
    }
    fn held_victim(&mut self)->Result<(),String>{
        if !self.world.grapple.still_linked(self.actor.slot){return Ok(())}
        let active=self.world.rays.collision.active_shapes(self.world.rays.run.exit_barrier_open(),self.world.rays.run.section==StageSection::GateOpened,
            self.world.rays.props.iter().map(|prop|(prop.collision_order,prop.collision_code)))?;
        let holder=self.world.grapple.links(self.actor.slot).held_by.ok_or("ordinary held continuation lacks actual player holder")?;
        let player=self.world.players.get(holder.0)?;
        scripted_ordinary_services::held_victim(&mut self.actor,&mut self.services,self.world.grapple,player.character,
            player.body.source_position,player.heading.index,player.carry.mode,
            self.world.carry_state.as_deref().ok_or("held ordinary actor lacks canonical carry mode")?.mode,
            self.world.rays.geometry,active.runtime_shapes())
    }
    fn events(&self)->u16{self.actor.animation.source_playback().events()}
    fn clear_contacts(&mut self){self.actor.contacts.clear();}
    fn joint_hit(&mut self,joint:u8)->Result<bool,String>{
        let mut players=self.world.players.outgoing(self.world.grapple,self.services.enemy_grab,self.services.art,self.services.items)?;
        let a=&self.actor;let s=&mut self.services;
        let point=self.world.rays.geometry.joint(s.art,joint,s.camera)?;
        super::vulkan_outgoing::joint_hit_sampled_with_feedback(super::vulkan_outgoing::ContactAttacker{slot:a.slot.0,stats:a.fighter.stats,
            position:[a.body.source_position.x,a.elevation.source_fixed(),a.body.source_position.z],
            heading:a.brain.heading_index,action:a.animation.action(),character:a.animation.character()?,actor_type:a.brain.source_type},
            point,&mut players,super::vulkan_outgoing::OutgoingServices{grapple:Some(self.world.grapple),frame_geometry:self.world.rays.frame_geometry,art:s.art,exe:s.executable,rules:self.world.rays.rules,camera:s.camera,
                items:s.items,effects:self.world.effects,combat:s.combat,sounds:self.world.sounds,god_mode:self.world.rays.god_mode},s.tick,self.world.rays.owner_feedback,joint)
            .map(|hit|hit.is_some())
    }
    fn contact_voice(&mut self)->Result<(),String>{
        let voice=fighting_force_pc_core::pc_combat_audio::actor_contact_voice(self.actor.brain.source_type,||self.services.combat.shared_random_word());
        self.world.sounds.push(voice.id as i32,voice.volume as i32,voice.pitch as i32);Ok(())
    }
    fn secondary_hit(&mut self)->Result<bool,String>{
        let a=&mut self.actor;let s=&mut self.services;
        let slot=a.equipment.right.ok_or("ordinary0400 has no actual right alias")?;
        let model=s.items.slots.get(slot).ok_or("ordinary0400 alias outside pool")?.model_id;
        let point=self.world.rays.geometry.held(s.art,model,0,s.camera)?;
        let mut players=self.world.players.outgoing(self.world.grapple,s.enemy_grab,s.art,s.items)?;
        super::ordinary_enemy_events::secondary_hit(super::vulkan_outgoing::ContactAttacker{slot:a.slot.0,stats:a.fighter.stats,
            position:[a.body.source_position.x,a.elevation.source_fixed(),a.body.source_position.z],
            heading:a.brain.heading_index,action:a.animation.action(),character:a.animation.character()?,actor_type:a.brain.source_type},
            a.contacts,slot,point,&mut players,super::vulkan_outgoing::OutgoingServices{grapple:Some(self.world.grapple),frame_geometry:self.world.rays.frame_geometry,art:s.art,exe:s.executable,rules:self.world.rays.rules,
                camera:s.camera,items:s.items,effects:self.world.effects,combat:s.combat,sounds:self.world.sounds,god_mode:self.world.rays.god_mode},s.tick)
    }
    fn secondary_voice(&mut self)->Result<(),String>{
        let word=self.services.combat.shared_random_word();self.world.sounds.push((word&1) as i32+0x22,255,0x1800);Ok(())
    }
    fn animation_event(&mut self)->Result<(),String>{
        let r=&mut self.world.rays;
        let mut context=super::scripted_reaction_world::ReactionContext{players:&mut self.world.players,grapple:self.world.grapple,
            npcs:r.npcs,rules:r.rules,owner_feedback:r.owner_feedback,owner_death:r.owner_death.as_deref_mut(),
            owner_pending_death:r.pending_death,target_selection:self.world.target_selection,lives:self.lives,run:r.run,tick:self.services.tick};
        let mut events=super::ordinary_enemy_events::EventServices{art:self.services.art,items:self.services.items,
            effects:self.world.effects,combat:self.services.combat,sounds:self.world.sounds,camera:self.services.camera,
            geometry:r.geometry,cached_origin:self.world.cached_origin,cached_heading:self.world.cached_heading};
        super::ordinary_enemy_events::dispatch(&mut self.actor,&mut events,&mut context)
    }
    fn increment_event_count(&mut self){self.actor.animation.increment_action_event_count();}
    fn footstep(&mut self)->Result<(),String>{
        let voice=fighting_force_pc_core::pc_combat_audio::enemy_step_sound(self.actor.brain.source_type,self.services.combat.shared_random_word());
        self.world.sounds.push(voice.id as i32,voice.volume as i32,voice.pitch as i32);Ok(())
    }
    fn defend(&mut self)->Result<bool,String>{
        let target=if let Some(EnemyTarget::Player(slot))=self.actor.brain.target{
            let action=self.world.players.action(slot,self.world.grapple,self.services.enemy_grab,self.services.art,self.services.items)?;
            let p=self.world.players.get(slot)?;
            Some(crate::vulkan_defense::DefenseTarget::from_player_history(p.slot,action,p.body.source_position,p.heading.index as i16,&p.stride.attack_history))
        }else{None};
        let rng_before=self.services.combat.rng_state();
        let tick=self.services.tick;
        let slot=self.actor.slot.0;
        let entity=self.world.rays.owner_entity.to_bits();
        let diagnostics=&mut self.world.diagnostics;
        let result=scripted_ordinary_services::defend_with_observer(&mut self.actor,&mut self.services,self.global_flags,target,|reason,mut detail|{
            detail["session_entity"]=serde_json::json!(entity);
            detail["rng_before"]=serde_json::json!(rng_before);
            if let Some(telemetry)=diagnostics.as_deref_mut(){telemetry.record_ordinary_decision(tick,slot,if reason=="evaluated"{"defense_evaluation"}else{"defense_admission"},reason,detail);}
        });
        self.world.observe(&self.actor,&self.services,"defense_result",match &result{Ok(true)=>"intercepted",Ok(false)=>"continued",Err(_)=>"error"},
            serde_json::json!({"rng_before":rng_before,"error":result.as_ref().err().map(|e|e.chars().take(512).collect::<String>())}));
        result
    }
    fn dispatch_action(&mut self)->Result<(),String>{
        if self.actor.animation.action()==0x11e{
            let opening=self.cryo.ok_or("ordinary dormant11E requires the actual shared CryoChamberRuntime")?.opening;
            return scripted_ordinary_services::dormant(&mut self.actor,&self.services,opening)
        }
        super::ordinary_enemy_actions::advance(&mut self.actor,&mut self.services,&mut self.world)
    }
}
