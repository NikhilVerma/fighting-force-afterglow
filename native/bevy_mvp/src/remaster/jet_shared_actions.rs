//! Jet's ordinary callback families. The initialized PC table is checked at
//! the boundary; gameplay uses named owners and synchronous continuations.
use crate::actor_contact_history::ActorContactHistory;
use super::jet_native_controller::{JetGroundActor,JetFrameServices};
use crate::{game::enemy_targeting::EnemyTarget,enemy_claims::ClaimMode,jet_ground_movement};
use fighting_force_pc_core::{pc_enemy_action_table,pc_enemy_ai::{self,ActionFollowupInput},
    pc_enemy_attack::effective_slot};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum PairedAction { GrabDecision,GrabStrikeChoice,GrabStrikeFollowup }
pub(super) trait SharedActionWorld {
    fn fire_pistol(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>;
    fn throw_right_item(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>;
    fn throw_left_item(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>;
    fn release_held_victim(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>;
    fn release_actor_hands(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>;
    fn is_held(&self,a:&JetGroundActor<'_>)->bool;
    fn ground_plan(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>;
    fn close_attack(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>;
    fn target_action(&mut self,a:&JetGroundActor<'_>,s:&JetFrameServices<'_,'_>,player:u8)->Result<i32,String>;
    fn paired_action(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>,kind:PairedAction)->Result<(),String>;
    ///00434d50 turns only for primary player targets, before completion planning.
    fn track_primary_target(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>;
    ///Source actor+9c bit8 has a separate target-planner lifetime from flags+1c.
    fn mark_double_swing(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>;
}
fn select(a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>,slot:i32)->Result<(),String>{
    jet_ground_movement::request_action(s.art,s.items,a.equipment,a.planning,a.playback,a.counters,a.contacts,s.tick,slot)?;Ok(())
}
///Nine Jet-specific callbacks are owned by the flight driver and must never
///fall through to the ordinary table's inert completion entries.
fn handler(slot:i32)->Result<u32,String>{
    if matches!(slot,0x1f|0xfe..=0x103|0x10a|0x10b){return Err("Jet flight action reached ordinary dispatcher".into())}
    pc_enemy_action_table::handler_for_slot(slot).ok_or_else(||"Jet shared action outside initialized table".into())
}
pub(super) fn advance(a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>,world:&mut impl SharedActionWorld)->Result<(),String>{
    if a.brain.source_type!=48{return Err("Jet shared dispatcher requires source actor48".into())}
    let events=a.playback.events();
    advance_with_events(a,s,world,events)
}
//Explicit callback input also lets the executable fixture supply the same
//controlled actor+1C event word without emulating an actor record.
fn advance_with_events(a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>,
    world:&mut impl SharedActionWorld,events:u16)->Result<(),String>{
    let slot=a.playback.action();let finished=a.playback.finished();
    match handler(slot)? {
        0x434030|0x434220=>world.ground_plan(a,s),
        0x434580=>{
            if finished{select(a,s,0xc0)?;world.fire_pistol(a,s)?;
                //The source impact may reselect the owner synchronously.
                //Only+B0 follows it; never restore the pre-impact counters.
                a.planning.next_attack_at=s.tick.wrapping_add(120);}
            Ok(())
        }
        0x4345e0|0x4347e0|0x4346e0|0x434760=>{
            if finished{let next=super::jet_pickup_actions::complete(a,s)?;select(a,s,next)?;}Ok(())
        }
        0x434660=>{
            if !finished{return Ok(())}
            if super::jet_pickup_actions::right_is_pistol(a,s)? {
                let word=s.combat.shared_random_word();select(a,s,(word&1) as i32+0xf7)
            }else{world.ground_plan(a,s)}
        }
        0x4358b0=>{
            if !finished{return Ok(())}
            select(a,s,0xa0)?;
            if a.equipment.right.is_some(){world.throw_right_item(a,s)?;}
            //Intentional repair: original rereads cleared rightFF here.
            if a.equipment.left.is_some(){world.throw_left_item(a,s)?;}
            Ok(())
        }
        0x435000=>{
            if finished{a.brain.heading_index^=0x400;
                a.fighter.facing=crate::enemy_steering::facing(a.brain.heading_index);
                world.close_attack(a,s)?;}Ok(())
        }
        0x433e50=>{
            if slot==0xab&&!world.is_held(a){select(a,s,a.planning.default_action)?;}
            Ok(())
        }
        0x434c80=>{
            let effective=effective_slot(slot,a.planning.default_action,a.planning.approach_action);
            if s.tick<a.planning.next_attack_at {
                if finished {a.counters.select_action(s.art,a.playback,a.contacts,effective as u16)?;}
            }else if effective==0xfd {select(a,s,0x96)?;}
            else {let word=s.combat.shared_random_word();select(a,s,(word&2) as i32+0x95)?;}
            Ok(())
        }
        0x4359c0=>{
            if !finished{return Ok(())}
            match slot {
                0xea|0xeb=>{
                    let maximum=a.fighter.maximum_health;
                    if maximum==0{return Err("Jet dizzy recovery has zero source maximum health".into())}
                    let factor=i32::from(*a.brain.dizzy_recovery.get(a.brain.melee_selector)
                        .ok_or("Jet dizzy profile selector outside INT")?);
                    a.brain.target=None;
                    a.planning.next_attack_at=s.tick.wrapping_add(
                        factor.wrapping_mul(maximum.wrapping_sub(a.fighter.health))/maximum).wrapping_add(1);
                    select(a,s,0xec)?;
                }
                0xec=>select(a,s,0xed)?,
                0xed=>select(a,s,0xee)?,
                0xee=>if s.tick<a.planning.next_attack_at {select(a,s,0xee)?;}else{
                    select(a,s,0xef)?;
                    a.fighter.health=i32::from((a.fighter.health as i16).wrapping_add(0x20));
                    if a.fighter.maximum_health<a.fighter.health{a.fighter.health=a.fighter.maximum_health;}
                },
                0xef=>world.ground_plan(a,s)?,
                _=>{},
            }Ok(())
        }
        0x434870=>{
            world.release_held_victim(a,s)?;
            if !finished{return Ok(())}
            if a.fighter.health<1 {
                s.combat.strong_fall_callback();world.release_actor_hands(a,s)?;
                select(a,s,0x93)?;a.brain.target=None;return Ok(())
            }
            if a.fighter.hit_total>0x20 {
                select(a,s,0x67)?;a.brain.target=None;
                a.planning.next_attack_at=s.tick.wrapping_add(0x1e);return Ok(())
            }
            world.ground_plan(a,s)
        }
        0x434990=>{
            s.combat.strong_fall_callback();a.brain.target=None;
            let effective=effective_slot(slot,a.planning.default_action,a.planning.approach_action);
            world.release_held_victim(a,s)?;
            if a.equipment.right.is_some()||a.equipment.left.is_some(){world.release_actor_hands(a,s)?;}
            if !finished||a.fighter.health<=0{return Ok(())}
            if a.planning.next_attack_at<s.tick {
                let maximum=a.fighter.maximum_health;
                if maximum==0{return Err("Jet fall recovery has zero source maximum health".into())}
                let factor=i32::from(*a.brain.dizzy_recovery.get(a.brain.melee_selector)
                    .ok_or("Jet fall profile selector outside INT")?);
                a.planning.next_attack_at=s.tick.wrapping_add(
                    factor.wrapping_mul(maximum.wrapping_sub(a.fighter.health))/maximum).wrapping_add(1);
                return Ok(())
            }
            let selected=match effective {
                0xb5|0x8c=>{a.brain.heading_index^=0x400;if effective==0x8c{0xfd}else{0xfc}},
                //434990 special-bank exceptions do not include Jet C63EA0.
                0xb7|0x8e|0x9a|0xb6|0xf1=>0xfd,
                0xb8|0x8d=>{a.brain.heading_index=a.brain.heading_index.wrapping_sub(0x200)&0x7ff;
                    if effective==0x8d{a.brain.heading_index^=0x400;}0xfc},
                0xbc|0x94=>{a.brain.heading_index=a.brain.heading_index.wrapping_add(0x200)&0x7ff;0xfd},
                0xbd=>{a.brain.heading_index=a.brain.heading_index.wrapping_sub(0x200)&0x7ff;0xfc},
                //Source119 also clears actor+2C; that world-height owner is
                //not represented by BodyXZ or local decoded rootY.
                0x119=>return Err("Jet119 fall recovery requires source world-height reset owner".into()),
                _=>0xfc,
            };
            a.fighter.facing=crate::enemy_steering::facing(a.brain.heading_index);
            select(a,s,selected)
        }
        0x435b00=>if finished {world.ground_plan(a,s)}else{Ok(())},
        0x435060=>{
            if matches!(slot,0x33|0x35)&&events&0x3000==0x3000 {world.mark_double_swing(a,s)?;}
            //The special1C→95 branch compares four specific loaded ordinary
            //character tables. Jet's00c63ea0 is not one of them.
            if finished {world.close_attack(a,s)}else{Ok(())}
        }
        0x434d10=>{
            if finished {if slot==0x96 {a.brain.heading_index^=0x400;
                a.fighter.facing=crate::enemy_steering::facing(a.brain.heading_index);}
                world.ground_plan(a,s)}else{Ok(())}
        }
        0x434930=>if finished {select(a,s,if slot==0x9c {0xfd}else{0xfc})}else{Ok(())},
        0x435860=>if finished {a.planning.next_attack_at=s.tick.wrapping_add(i32::from(a.fighter.hit_total)>>2);
            world.ground_plan(a,s)}else{Ok(())},
        0x4355d0|0x435670=>{
            let (target_index,target_mode)=match a.brain.target {
                Some(EnemyTarget::Player(slot))=>(i32::from(slot),a.brain.claim.player_mode()),
                Some(EnemyTarget::Item(slot))=>(i32::try_from(slot).map_err(|_|"Jet target item exceeds source index")?,4),
                None=>(-1,0),
            };
            let mut target_slot=-1;
            if handler(slot)?==0x435670&&finished&&effective_slot(slot,a.planning.default_action,a.planning.approach_action)==0xd2 {
                if let Some(EnemyTarget::Player(player))=a.brain.target {target_slot=world.target_action(a,s,player)?;}
            }
            let input=ActionFollowupInput{slot,slot_variant:a.planning.default_action,
                slot_variant_cc:a.planning.approach_action,frame:if finished{-1}else{0},target_index,target_mode,target_slot};
            let out=if handler(slot)?==0x4355d0 {pc_enemy_ai::unarmed_attack_followup(input)}else{pc_enemy_ai::held_item_attack_followup(input)};
            if let Some(slot)=out.requested_slot {select(a,s,slot)?;}
            if out.call_target_planner {world.ground_plan(a,s)?;}Ok(())
        }
        0x435740=>if finished {let word=s.combat.shared_random_word();select(a,s,(word&3) as i32+0xf3)}else{Ok(())},
        0x434d50=>{
            if matches!(a.brain.target,Some(EnemyTarget::Player(_)))&&a.brain.claim==ClaimMode::Primary {
                world.track_primary_target(a,s)?;
            }
            if finished {world.ground_plan(a,s)}else{Ok(())}
        }
        0x434dc0=>if finished{world.paired_action(a,s,PairedAction::GrabDecision)}else{Ok(())},
        0x434f40=>if finished{world.paired_action(a,s,PairedAction::GrabStrikeChoice)}else{Ok(())},
        0x434fb0=>if finished{world.paired_action(a,s,PairedAction::GrabStrikeFollowup)}else{Ok(())},
        callback=>Err(format!("Jet ordinary source callback{callback:08x} forslot{slot:x} has no native service join")),
    }
}




