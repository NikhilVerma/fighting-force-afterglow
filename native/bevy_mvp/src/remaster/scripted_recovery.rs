//! Ordinary source action callbacks for detached riders, retaining their ONE
//! actual playback clock until a real ordinary planner selection/handoff.
//! Source434990/434C80/434D10/434870/435B00; no idle substitute.
use super::*;
use crate::{actor_elevation::ActorElevation,enemy_combat::ComboState};
use super::scripted_movement_owner::ScriptedActorPlayback;
use fighting_force_pc_core::pc_actor_spawn::{self,AnimationRequest};

pub(super) struct RecoveryActor<'a>{
    pub slot:ActorSlot,pub body:&'a mut Body,pub fighter:&'a mut Fighter,pub brain:&'a mut EnemyBrain,
    pub equipment:&'a mut EnemyEquipment,pub combo:&'a mut ComboState,
    pub elevation:&'a mut ActorElevation,pub animation:&'a mut ScriptedActorPlayback,
    pub contacts:&'a mut ActorContactHistory,
}
pub(super) struct RecoveryServices<'a>{
    pub art:&'a CharacterAssets,pub executable:&'a [u8],pub items:&'a mut WorldItems,
    pub combat:&'a mut CombatDirector,pub enemy_grab:&'a mut enemy_grab::EnemyGrab,
    pub camera:super::super::camera_heading::CameraPose,pub tick:u64,
    pub geometry:Option<super::cached_actor_geometry::GeometryView<'a>>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum RecoveryOutcome{
    Continue,
    ///434220 must execute in this same controller invocation using the live
    ///finished action view. Keep playback until its actual accepted choice;
    ///this is not permission to remove it and seed Stand45.
    ResumeOrdinaryPlanner{finished_slot:i32},
}
fn release_victim(a:&RecoveryActor<'_>,s:&mut RecoveryServices<'_>){
    //434870/434990 clear holder+7A and victim+78 without selecting new actions.
    if let Some(pair)=s.enemy_grab.pair_for_holder_mut(a.slot){
        if pair.holder==a.slot&&pair.attachment.holder_holds_victim(){pair.attachment.clear_both();pair.holder_action=None;}
    }
}
pub(super) fn release_hands(a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>)->Result<(),String>{
    if a.equipment.left.is_none()&&a.equipment.right.is_none(){return Ok(())}
    //432330→438FB0 reads the retained skeletal cache, not the actor's
    //possibly changed body, heading or selected animation at this callback.
    let geometry=s.geometry.ok_or("ordinary hand release lacks retained frame geometry")?;
    let right=geometry.joint(s.art,3,s.camera)?;
    let left=geometry.joint(s.art,2,s.camera)?;
    a.equipment.release_hands(s.items,right,left)
}

fn request(a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>,slot:i32)->Result<bool,String>{
    let kind=a.animation.source_identity().0;
    let[base,alternate]=pc_actor_spawn::default_action_slots(s.executable,kind)?;
    let model=|slot:Option<usize>|->Result<Option<i32>,String>{slot.map(|slot|
        s.items.slots.get(slot).filter(|item|item.model_id>=0).map(|item|item.model_id)
            .ok_or_else(||"rider held alias has no live source item".to_owned())).transpose()};
    //These recovery requests never read/write42970's sidestep lock fields.
    if !matches!(slot,0x93|0x95|0x96|0x97|0xfc|0xfd|0x67){return Err("rider recovery requested an unaudited ordinary selector branch".into())}
    let character=a.animation.character()?;
    let decision=pc_actor_spawn::decide_animation(AnimationRequest{character_type:kind,
        primary_item_id:model(a.equipment.left)?,secondary_item_id:model(a.equipment.right)?,
        current_slot:a.animation.action(),current_frame:a.animation.next_frame(),base_slot:base,alternate_slot:alternate,
        turn_lock_kind:0,turn_lock_expiry:0},slot,i32::try_from(s.tick).map_err(|_|"rider source tick exceeds signed clock")?,
        |slot|u16::try_from(slot).ok().is_some_and(|slot|s.art.bound_action_clip(character,slot).is_some()));
    if decision.turn_lock_kind!=0||decision.turn_lock_expiry!=0{return Err("rider recovery unexpectedly entered a sidestep lock writer".into())}
    match decision.selected_slot{
        Some(slot)=>a.animation.select_source_action(s.art,a.contacts,u16::try_from(slot).map_err(|_|"rider recovery slot out of range")?),
        None=>Ok(false),
    }
}
pub(super) fn advance(a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>)->Result<RecoveryOutcome,String>{
    if !fighting_force_pc_core::pc_actor_controller_wrappers::has_ordinary_clock(a.animation.source_identity().0)||a.brain.source_type!=a.animation.source_identity().0{
        return Err("ordinary recovery requires matching supported source clock".into())
    }
    let slot=a.animation.action();let finished=a.animation.finished();
    match fighting_force_pc_core::pc_enemy_action_table::handler_for_slot(slot){
        Some(0x434990)=>{
            s.combat.strong_fall_callback();a.brain.target=None;
            release_victim(a,s);release_hands(a,s)?;
            if !finished||a.fighter.health<=0{return Ok(RecoveryOutcome::Continue)}
            if a.combo.ready_at<s.tick{
                let maximum=i32::from(i16::try_from(a.fighter.maximum_health).map_err(|_|"rider maximum health outside source short")?);
                if maximum==0{return Err("rider recovery maximum health is zero".into())}
                let health=i32::from(i16::try_from(a.fighter.health).map_err(|_|"rider health outside source short")?);
                let factor=i32::from(*a.brain.dizzy_recovery.get(a.brain.melee_selector).ok_or("rider recovery profile outside INT")?);
                let delay=factor.wrapping_mul(maximum.wrapping_sub(health))/maximum+1;
                a.combo.ready_at=u64::try_from(i32::try_from(s.tick).map_err(|_|"rider tick exceeds signed clock")?.wrapping_add(delay))
                    .map_err(|_|"rider recovery deadline is negative")?;
                return Ok(RecoveryOutcome::Continue)
            }
            let[base,alternate]=pc_actor_spawn::default_action_slots(s.executable,a.brain.source_type)?;
            let effective=fighting_force_pc_core::pc_enemy_attack::effective_slot(slot,base,alternate);
            //434990 compares the four actual GENMALE/common bank pointers;
            //the registry's existing predicate names exactly that same set.
            let special_bank=fighting_force_pc_core::pc_animation_bank_registry::actor_table(a.brain.source_type as u16)?.low_kick_requires_get_up();
            if effective==0xb7&&special_bank{return Ok(RecoveryOutcome::ResumeOrdinaryPlanner{finished_slot:slot})}
            let next=match effective{
                0xb5=>{a.brain.heading_index^=0x400;0xfc},
                0x8e if special_bank=>0xfc,
                0xb7|0x8e|0x9a|0xb6|0xf1=>0xfd,
                0x8c if special_bank=>0xfc,
                0x8c=>{a.brain.heading_index^=0x400;0xfd},
                0xb8|0x8d=>{a.brain.heading_index=a.brain.heading_index.wrapping_sub(0x200)&0x7ff;
                    if effective==0x8d{a.brain.heading_index^=0x400;}0xfc},
                0xbc|0x94=>{a.brain.heading_index=a.brain.heading_index.wrapping_add(0x200)&0x7ff;0xfd},
                0xbd=>{a.brain.heading_index=a.brain.heading_index.wrapping_sub(0x200)&0x7ff;0xfc},
                0x119=>{a.elevation.set_source_fixed(0);0xfc},
                _=>0xfc,
            };
            a.fighter.facing=enemy_steering::facing(a.brain.heading_index);
            request(a,s,next)?;
        }
        Some(0x434c80)=>{
            if a.combo.ready_at>s.tick{
                if finished{a.animation.select_source_action(s.art,a.contacts,slot as u16)?;}
            }else{
                let next=if slot==0xfd{0x96}else{0x95+(s.combat.shared_random_word()&2) as i32};
                request(a,s,next)?;
            }
        }
        Some(0x434d10)=>{
            if finished{
                if slot==0x96{a.brain.heading_index^=0x400;a.fighter.facing=enemy_steering::facing(a.brain.heading_index);}
                return Ok(RecoveryOutcome::ResumeOrdinaryPlanner{finished_slot:slot})
            }
        }
        Some(0x434870)=>{
            release_victim(a,s);
            if finished{
                if a.fighter.health<1{s.combat.strong_fall_callback();release_hands(a,s)?;request(a,s,0x93)?;a.brain.target=None;}
                else if a.fighter.hit_total>0x20{request(a,s,0x67)?;a.brain.target=None;a.combo.ready_at=s.tick+0x1e;}
                else{return Ok(RecoveryOutcome::ResumeOrdinaryPlanner{finished_slot:slot})}
            }
        }
        Some(0x435b00)=>if finished{return Ok(RecoveryOutcome::ResumeOrdinaryPlanner{finished_slot:slot})},
        handler=>return Err(format!("retained rider action{slot:x} callback{handler:?} has no owned recovery receiver")),
    }
    Ok(RecoveryOutcome::Continue)
}


