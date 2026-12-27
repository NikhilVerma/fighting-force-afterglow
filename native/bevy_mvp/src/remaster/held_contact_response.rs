//!Held melee receiver continuation. Effects and item contact stay with the
//!caller;43A8F0 has different damage/reaction/drop ordering from free items.
use super::*;
use super::super::vulkan_outgoing::{OutgoingNpc,OutgoingServices};
use super::super::native_area_contact::{self,AreaPairs,AreaPairEvent};
use super::super::PlayerLives;
///Input is the actual already-applied43C380 result on borrowed actor state.
///No reaction RNG is consumed on death, heavy knockdown or a rear light hit.
pub(super) fn victim(
    npc:&mut OutgoingNpc<'_>,owner:Entity,rear:bool,services:&mut OutgoingServices<'_>,
    run:&mut StageRun,lives:&mut PlayerLives,tick:u64,pairs:&mut impl AreaPairs,
)->Result<(),String>{
    pairs.transition(AreaPairEvent::DamageHolder,npc.slot)?;
    let lethal=npc.fighter.health<1;
    let heavy=!lethal&&npc.fighter.hit_total>=0x31;
    let action=if lethal{
        native_area_contact::account_npc_death(npc,services,run,lives,tick,pairs)?;
        0x93 //Source lethal selection is independent of rear/front bearing.
    }else if heavy{if rear{0x93}else{0x9a}}
    else if rear{0x85}else{0x98+(services.combat.shared_random_word()&1)as u16};
    if native_area_contact::select_npc(npc,action,owner,tick,services.art)?{
        npc.fighter.attack=None;npc.brain.weapon_phase=None;
    }
    if heavy{
        //Unlike39440,43A8F0 selects first, clears accumulation, then drops.
        //It does not clear incoming78 merely because the survivor fell.
        npc.fighter.hit_total=0;
        native_area_contact::release_npc_hands(npc,services)?;
    }
    Ok(())
}
