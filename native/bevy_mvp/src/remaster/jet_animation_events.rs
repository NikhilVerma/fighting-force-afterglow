//! Actor-typed event1000 joins. Casing/sound callbacks do not fire a new
//! projectile: actual weapon rays remain the synchronous close-attack owner.
use crate::actor_contact_history::ActorContactHistory;
use super::{jet_native_controller::{JetGroundActor,JetFrameServices},jet_native_host};
use crate::{content::CharacterId,camera_heading::CameraPose};

///The concrete world owns actual attacker bookkeeping and screen timers.
///These operations must finish before the callback returns; no damage queue.
pub(super) trait ReactionWorld {
    fn damage(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>;
    fn account_owner(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>;
    fn owner_kind(&mut self,a:&JetGroundActor<'_>)->Result<i16,String>;
    fn feedback(&mut self,shake:Option<i32>,flash:Option<i32>)->Result<(),String>;
}
struct NativeReaction<'a,'actor,'service,'pose,'world,W>{
    actor:&'a mut JetGroundActor<'actor>,services:&'a mut JetFrameServices<'service,'pose>,
    camera:CameraPose,world:&'world mut W,
}
impl<W:ReactionWorld> NativeReaction<'_,'_,'_,'_,'_,W>{
    fn point(&self)->Result<[i32;3],String>{let a=&self.actor;
        self.services.art.simulation_joint_point_fixed(CharacterId::Jet,a.pose,1,
            [a.body.source_position.x,0,a.body.source_position.z],a.brain.heading_index,self.camera)
    }
}
impl<W:ReactionWorld> super::jet_reaction_events::Host for NativeReaction<'_,'_,'_,'_,'_,W>{
    fn ground(&mut self)->Result<(),String>{let a=&self.actor;
        self.services.effects.reaction_ground([a.body.source_position.x,a.body.source_position.z]);Ok(())}
    fn drip(&mut self)->Result<(),String>{let point=self.point()?;let a=&self.actor;
        self.services.effects.grabbed_throw_blood(48,point,a.brain.heading_index,self.services.combat);Ok(())}
    fn burst(&mut self,joint:bool,narrow:usize,wide:usize)->Result<(),String>{let a=&self.actor;
        let point=if joint{self.point()?}else{[a.body.source_position.x,0,a.body.source_position.z]};
        self.services.effects.reaction_blood(48,point,a.brain.heading_index,narrow,wide,self.services.combat)
    }
    fn flash(&mut self)->Result<(),String>{let point=self.point()?;
        self.services.items.spawn_impact_flash(0x361,point,self.camera.yaw)?;Ok(())}
    fn sound(&mut self,id:i32,pitch:i32)->Result<(),String>{self.services.sounds.push(id,255,pitch);Ok(())}
    fn reaction_voice(&mut self)->Result<(),String>{
        let word=self.services.combat.shared_random_word();
        let request=fighting_force_pc_core::pc_combat_audio::actor_reaction_sound(48,word)
            .ok_or("Jet reaction voice selector unexpectedly absent")?;
        self.services.sounds.push(request.id as i32,request.volume as i32,request.pitch as i32);Ok(())}
    fn impact_voice(&mut self)->Result<(),String>{
        let request=fighting_force_pc_core::pc_combat_audio::actor_impact_sound(48,||self.services.combat.shared_random_word());
        self.services.sounds.push(request.id as i32,request.volume as i32,request.pitch as i32);Ok(())}
    fn throw_voice(&mut self)->Result<(),String>{let pitch=0x1800-(self.services.combat.shared_random_word()&255) as i32;
        self.services.sounds.push(0x43,255,pitch);Ok(())}
    fn damage(&mut self)->Result<(),String>{self.world.damage(self.actor,self.services)}
    fn account(&mut self)->Result<(),String>{self.world.account_owner(self.actor,self.services)}
    fn owner_kind(&mut self)->Result<i16,String>{self.world.owner_kind(self.actor)}
    fn feedback(&mut self,shake:Option<i32>,flash:Option<i32>)->Result<(),String>{self.world.feedback(shake,flash)}
}
pub(super) fn dispatch_with_world(a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>,camera:CameraPose,
    world:&mut impl ReactionWorld)->Result<(),String>{
    if a.brain.source_type!=48{return Err("Jet event callback requires source actor48".into())}
    let action=a.playback.action();
    if matches!(action,0x8c..=0x8e|0x93|0xb1|0xb4..=0xbd){
        let event=super::jet_reaction_events::Event{action:action as u16,count:a.counters.event_count,flags:u32::from(a.playback.events())};
        return super::jet_reaction_events::run(event,&mut NativeReaction{actor:a,services:s,camera,world});
    }
    dispatch(a,s,camera)
}

///Counter increment belongs to433780 after this returns. Do not increment
///here: a synchronous selection may reset the live counter before its caller.
pub(super) fn dispatch(a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>,camera:CameraPose)->Result<(),String>{
    if a.brain.source_type!=48 {return Err("Jet event callback requires source actor48".into())}
    match a.playback.action(){
        0xc0=>{
            //411750 checks actor+54 before sampling the cached hand or
            //allocating its overwrite-ring record, consuming zero if blocked.
            if a.counters.event_count!=0 {return Ok(())}
            let position=[a.body.source_position.x,0,a.body.source_position.z];
            let point=s.art.simulation_joint_point_fixed(CharacterId::Jet,a.pose,2,position,a.brain.heading_index,camera)?;
            s.effects.shot_action_effect(48,a.brain.heading_index,point,s.combat)?;Ok(())
        }
        0xb1=>{ //411530→4090A0, actor48 has no actor3-only second-event effects
            if a.counters.event_count==0 {
                let pitch=0x1800-(s.combat.shared_random_word()&255) as i32;
                s.sounds.push(0x43,255,pitch);
            }Ok(())
        }
        0xc4=>{ //411820, not another casing or a damage ray
            if a.counters.event_count==0 {s.sounds.push(0x1d,255,0x1800);}Ok(())
        }
        _=>jet_native_host::animation_event(a,s),
    }
}




