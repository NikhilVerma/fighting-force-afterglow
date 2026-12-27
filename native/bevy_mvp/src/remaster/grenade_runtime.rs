//!40AC60 same-stack burst continuation. Called inside the existing64-slot
//! item dispatcher; callbacks borrow live map/actor owners, never a queued hit.
use super::{StageRun,world_items::WorldItems,world_effects::WorldEffects};
use crate::{enemy_combat::CombatDirector,game_audio::SoundCueQueue};
use fighting_force_pc_core::{pc_grenade_explosion::{self,Burst,BlastActor,ActorBurstHit},pc_attack_object_scan::AttackRecord};
pub(super) struct Services<'a>{pub exe:&'a[u8],pub items:&'a mut WorldItems,pub effects:&'a mut WorldEffects,
    pub combat:&'a mut CombatDirector,pub sounds:&'a mut SoundCueQueue,pub run:&'a mut StageRun}
///All services are mandatory. Map selection re-reads count/records following
///callbacks; actor snapshots are read per source slot AFTER all object work.
pub(super) trait BlastWorld{
    fn record_count(&self)->usize;
    fn record(&self,index:usize,s:&Services<'_>)->Result<AttackRecord,String>;
    ///Source40AB20 writes−1 before calling the selected current map callback.
    fn set_record_counter(&mut self,index:usize,value:i16)->Result<(),String>;
    fn object_callback(&mut self,index:usize,point:[i32;3],s:&mut Services<'_>)->Result<(),String>;
    fn actor(&self,slot:u8,s:&Services<'_>)->Result<Option<BlastActor>,String>;
    ///Commit HP+heading, then432330 hands, then37A60 raw93. Preserve81credit.
    ///Native God policy belongs here beforeHP assignment, not via rollback.
    fn actor_hit(&mut self,hit:ActorBurstHit,s:&mut Services<'_>)->Result<(),String>;
}
pub(super) fn finish(slot:usize,burst:&Burst,world:&mut impl BlastWorld,mut s:Services<'_>)->Result<(),String>{
    s.sounds.push(burst.sound.id as i32,burst.sound.volume as i32,burst.sound.pitch as i32);
    //Each spawn scans the live111-pool independently; failed allocation does
    //not skip either feedback write or world callback.
    for effect in &burst.effects{s.effects.prop_break_effect(effect.model,effect.position);}
    s.run.prop_effect_frames=burst.timer_global;s.run.prop_shake=burst.effect_global;
    let mut index=0;
    while index<world.record_count(){
        if pc_grenade_explosion::reaches_object(burst.position,burst.object_radius,&world.record(index,&s)?){
            world.set_record_counter(index,-1)?;
            world.object_callback(index,burst.position,&mut s)?;
        }
        index+=1;
    }
    for actor_slot in 0..8{
        if let Some(actor)=world.actor(actor_slot,&s)?{
            if let Some(hit)=pc_grenade_explosion::actor_hit(s.exe,{
                let item=s.items.slots.get(slot).ok_or("live grenade slot missing during actor scan")?;
                [item.position.x,item.source_state(),item.position.z]
            },actor)?{world.actor_hit(hit,&mut s)?;}
        }
    }
    s.items.finish_grenade_burst(slot)
}

