//! Ordinary action-table business rules over the retained native playback.
//! Selection, planner and close continuations use the same live ECS owners.
use super::*;
use super::{scripted_recovery::{self,RecoveryActor,RecoveryServices,RecoveryOutcome},scripted_npc_planner::{self,SelectionInputs}};
use fighting_force_pc_core::{pc_enemy_action_table,pc_enemy_ai::{self,ActionFollowupInput},pc_enemy_attack::effective_slot};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum PairAction{Decision,StrikeChoice,StrikeFollowup}
pub(super) trait World {
    fn driver_pair(&mut self,a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>,action:fighting_force_pc_core::pc_driver_pair_actions::Action)->Result<(),String>;
    fn airborne_drop(&mut self,a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>)->Result<(),String>;
    fn plan(&mut self,a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>)->Result<(),String>;
    fn close(&mut self,a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>)->Result<(),String>;
    fn pickup(&mut self,a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>)->Result<i32,String>;
    fn pair(&mut self,a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>,kind:PairAction)->Result<(),String>;
    fn fire_pistol(&mut self,a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>)->Result<(),String>;
    fn throw_right(&mut self,a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>)->Result<(),String>;
    fn throw_left(&mut self,a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>)->Result<(),String>;
    fn track_primary(&mut self,a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>)->Result<(),String>;
    fn target_action(&mut self,player:u8,s:&RecoveryServices<'_>)->Result<i32,String>;
    fn mark_double_swing(&mut self,a:&mut RecoveryActor<'_>)->Result<(),String>;
    fn is_held(&self,a:&RecoveryActor<'_>)->bool;
}
fn select(a:&mut RecoveryActor<'_>,s:&RecoveryServices<'_>,slot:i32)->Result<(),String>{
    scripted_npc_planner::request(a,&SelectionInputs{art:s.art,executable:s.executable,items:s.items,
        tick:i32::try_from(s.tick).map_err(|_|"ordinary action tick exceeds source signed clock")?},slot)?;Ok(())
}
///No default successful callback: any unjoined table identity returns an error.
///World continuations execute immediately and can reselect this same owner.
pub(super) fn advance(a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>,world:&mut impl World)->Result<(),String>{
    let slot=a.animation.action();let finished=a.animation.finished();
    if a.brain.source_type==32 {
        let special=match slot{0xa6=>Some(fighting_force_pc_core::pc_driver_pair_actions::Action::Decide),
            0xa7=>Some(fighting_force_pc_core::pc_driver_pair_actions::Action::Lift),
            0xa9=>Some(fighting_force_pc_core::pc_driver_pair_actions::Action::Carry),_=>None};
        if let Some(action)=special{return world.driver_pair(a,s,action)}
    }
    let callback=pc_enemy_action_table::handler_for_slot(slot).ok_or("ordinary action outside initialized table")?;
    if matches!(callback,0x434990|0x434c80|0x434d10|0x434870|0x435b00){
        if matches!(scripted_recovery::advance(a,s)?,RecoveryOutcome::ResumeOrdinaryPlanner{..}){world.plan(a,s)?;}
        return Ok(())
    }
    match callback{
        0x434030|0x434220=>world.plan(a,s),
        0x435790=>world.airborne_drop(a,s),
        0x435060=>{
            //435060 reads decoded1C, not persistentE8. The bank predicate is
            //the same four actual tables used by434990, never a kind guess.
            if matches!(slot,0x33|0x35)&&a.animation.source_playback().events()&0x3000==0x3000{world.mark_double_swing(a)?;}
            if finished{
                if slot==0x1c&&fighting_force_pc_core::pc_animation_bank_registry::actor_table(a.brain.source_type as u16)?.low_kick_requires_get_up(){select(a,s,0x95)}
                else{world.close(a,s)}
            }else{Ok(())}
        }
        0x435000=>{if finished{if fighting_force_pc_core::pc_animation_bank_registry::actor_table(a.brain.source_type as u16)?.reverses_heading_after_forward_throw(){a.brain.heading_index^=0x400;}a.fighter.facing=enemy_steering::facing(a.brain.heading_index);world.close(a,s)?;}Ok(())}
        0x434d50=>{
            if matches!(a.brain.target,Some(EnemyTarget::Player(_)))&&a.brain.claim==ClaimMode::Primary{world.track_primary(a,s)?;}
            if finished{world.plan(a,s)?;}Ok(())
        }
        0x4355d0|0x435670=>{
            let[base,alternate]=fighting_force_pc_core::pc_actor_spawn::default_action_slots(s.executable,a.brain.source_type)?;
            let(target_index,target_mode)=match a.brain.target{
                Some(EnemyTarget::Player(p))=>(i32::from(p),a.brain.claim.player_mode()),
                Some(EnemyTarget::Item(i))=>(i32::try_from(i).map_err(|_|"ordinary target item overflow")?,4),None=>(-1,0)};
            let target_slot=if callback==0x435670&&finished&&effective_slot(slot,base,alternate)==0xd2{
                if let Some(EnemyTarget::Player(p))=a.brain.target{world.target_action(p,s)?}else{-1}
            }else{-1};
            let input=ActionFollowupInput{slot,slot_variant:base,slot_variant_cc:alternate,frame:a.animation.next_frame(),target_index,target_mode,target_slot};
            let out=if callback==0x4355d0{pc_enemy_ai::unarmed_attack_followup(input)}else{pc_enemy_ai::held_item_attack_followup(input)};
            if let Some(next)=out.requested_slot{select(a,s,next)?;}
            if out.call_target_planner{world.plan(a,s)?;}Ok(())
        }
        0x434dc0|0x434f40|0x434fb0=>{
            if finished{world.pair(a,s,match callback{0x434dc0=>PairAction::Decision,0x434f40=>PairAction::StrikeChoice,_=>PairAction::StrikeFollowup})?;}Ok(())
        }
        0x4345e0|0x4347e0|0x4346e0|0x434760=>{
            if finished{let next=world.pickup(a,s)?;select(a,s,next)?;}Ok(())
        }
        0x434580=>{if finished{select(a,s,0xc0)?;world.fire_pistol(a,s)?;a.combo.ready_at=s.tick.checked_add(120).ok_or("ordinary pistol deadline overflow")?;}Ok(())}
        0x4358b0=>{
            if finished{select(a,s,0xa0)?;if a.equipment.right.is_some(){world.throw_right(a,s)?;}
                //Explicit native repair shared with Jet: use actualleftalias,
                //not original clearedrightFF pool[-1] memory corruption.
                if a.equipment.left.is_some(){world.throw_left(a,s)?;}}
            Ok(())
        }
        0x433e50=>{if slot==0xab&&!world.is_held(a){let[base,_]=fighting_force_pc_core::pc_actor_spawn::default_action_slots(s.executable,a.brain.source_type)?;select(a,s,base)?;}Ok(())}
        0x434930=>{if finished{select(a,s,if slot==0x9c{0xfd}else{0xfc})?;}Ok(())}
        0x435860=>{if finished{a.combo.ready_at=s.tick.checked_add(u64::try_from(i32::from(a.fighter.hit_total)>>2).map_err(|_|"ordinary negative hit-total delay")?).ok_or("ordinary delay overflow")?;world.plan(a,s)?;}Ok(())}
        0x435740=>{if finished{let word=s.combat.shared_random_word();select(a,s,(word&3)as i32+0xf3)?;}Ok(())}
        0x4359c0=>{
            if !finished{return Ok(())}
            match slot{
                0xea|0xeb=>{
                    let maximum=a.fighter.maximum_health;if maximum==0{return Err("ordinary dizzy maximum health zero".into())}
                    let factor=i32::from(*a.brain.dizzy_recovery.get(a.brain.melee_selector).ok_or("ordinary dizzy selector outside INT")?);
                    a.brain.target=None;
                    let tick=i32::try_from(s.tick).map_err(|_|"ordinary dizzy tick outside source clock")?;
                    a.combo.ready_at=u64::try_from(tick.wrapping_add(factor.wrapping_mul(maximum.wrapping_sub(a.fighter.health))/maximum).wrapping_add(1)).map_err(|_|"ordinary dizzy deadline negative")?;
                    select(a,s,0xec)?;
                }
                0xec=>select(a,s,0xed)?,0xed=>select(a,s,0xee)?,
                0xee=>if s.tick<a.combo.ready_at{select(a,s,0xee)?;}else{select(a,s,0xef)?;
                    a.fighter.health=i32::from((a.fighter.health as i16).wrapping_add(0x20));
                    if a.fighter.health>a.fighter.maximum_health{a.fighter.health=a.fighter.maximum_health;}}
                0xef=>world.plan(a,s)?,_=>{},
            }Ok(())
        }
        0x434660=>{
            if !finished{return Ok(())}
            let pistol=match a.equipment.right{Some(i)=>(0x1f3..0x1f8).contains(&s.items.slots.get(i).ok_or("ordinary pickup continuation alias outside pool")?.model_id),None=>false};
            if pistol{let word=s.combat.shared_random_word();select(a,s,(word&1)as i32+0xf7)}else{world.plan(a,s)}
        }
        _=>Err(format!("ordinary callback{callback:08x} action{slot:x} has no concrete service")),
    }
}
