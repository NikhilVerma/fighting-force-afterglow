//! Dedicated Jet continuations for434DC0/434F40/434FB0. Pair links and the
//! player's paired action remain in shared EnemyGrab; Jet playback has one owner.
use crate::actor_contact_history::ActorContactHistory;
use super::player_action_completion;
use super::{jet_native_controller::{JetGroundActor,JetFrameServices},enemy_grab::{self,EnemyGrab,PairedAction},Fighter,Body,PlayerStride,PlayerHeading,PlayerEquipment,MotionMath};
use crate::{content::CharacterId,jet_ground_movement};
use fighting_force_pc_core::pc_enemy_grab::{self,NextAction};

pub(super) struct PairPlayer<'a>{
    pub slot:super::PlayerSlot,
    pub character:CharacterId,
    pub completion:&'a mut player_action_completion::PlayerActionCompletion,
    pub fighter:&'a mut Fighter,pub body:&'a mut Body,pub stride:&'a mut PlayerStride,
    pub heading:&'a PlayerHeading,pub equipment:&'a mut PlayerEquipment,pub contacts:&'a mut ActorContactHistory,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum PairCompletion { Complete,CloseAttack }
///CloseAttack is a mandatory same-stack continuation, not a queued AI event.
pub(super) fn complete(a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>,
    grab:&mut EnemyGrab,player:PairPlayer<'_>,motion:&MotionMath,dt:f32)->Result<PairCompletion,String>{
    if a.brain.source_type!=48 {return Err("Jet paired action requires source actor48".into())}
    if grab.pair_for_holder(a.slot).is_some_and(|p|p.victim!=player.slot){return Err("Jet paired service victim/owner mismatch".into())}
    let action=u16::try_from(a.playback.action()).map_err(|_|"inactive Jet paired action")?;
    if !matches!(action,0xa6|0xd|0x28|0x4a|0xa|0xc|0xb){
        return Err(format!("Jet paired continuation has no source callback forslot{action:x}"));
    }
    if !a.playback.finished(){return Ok(PairCompletion::Complete)}
    let linked=grab.pair_for_holder(a.slot).is_some_and(|pair|pair.attachment.holder_holds_victim());
    let style=pc_enemy_grab::style(48)?;
    let word=if pc_enemy_grab::needs_random(action,linked,style){s.combat.shared_random_word()}else{0};
    match pc_enemy_grab::completed(action,linked,style,word){
        NextAction::CloseCombat=>Ok(PairCompletion::CloseAttack),
        NextAction::HoldAttack(slot)=>{
            jet_ground_movement::request_action(s.art,s.items,a.equipment,a.planning,a.playback,a.counters,a.contacts,s.tick,i32::from(slot))?;
            let pair=grab.pair_for_holder_mut(a.slot).ok_or("Jet linked grab disappeared during synchronous selection")?;
            //The dedicated controller, not the generic holder animator,
            //advances this actor. Retain only the logical shared link.
            pair.holder_action=None;Ok(PairCompletion::Complete)
        }
        NextAction::Throw{holder,victim}=>{
            let tick=u64::try_from(s.tick).map_err(|_|"negative Jet paired selection clock")?;
            //The shared player paired consumer needs a real authored clip;
            //preflight before unlinking. Jet retains sparse source selection.
            s.art.action_clip(player.character,victim)?;
            let pair=grab.pair_for_holder_mut(a.slot).ok_or("Jet linked grab disappeared before throw")?;
            if pair.holder!=a.slot||!pair.attachment.holder_holds_victim(){return Err("Jet throw has no matching player link".into())}
            pair.attachment.clear_both();pair.holder_action=None;
            player.fighter.last_damage_from=Some(a.slot.0); //source victim+81 before44E320
            pair.victim_action=Some(PairedAction{slot:victim,frame:1,callback_timer:0,local_forward_offset:0,selected_tick:tick});
            enemy_grab::apply_victim_selection_to_character(pair,s.art,motion,dt,player.character,
                player.fighter,player.body,player.stride,player.heading,player.equipment,player.contacts)?;
                player_action_completion::selection_accepted(player.completion);
            //Source order: unlink, attribution, victim44E320, holder42D970.
            jet_ground_movement::request_action(s.art,s.items,a.equipment,a.planning,a.playback,a.counters,a.contacts,s.tick,i32::from(holder))?;
            Ok(PairCompletion::Complete)
        }
    }
}




