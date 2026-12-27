//!44E970's player-held victim selections over the real dedicated owners.
use super::*;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum Release { Rear, Neutral, Forward, Overhead }
#[allow(clippy::too_many_arguments)]
pub(super) fn apply(
    actions:&mut DedicatedNpcActions<'_,'_>,planning:&mut DedicatedNpcPlanning<'_,'_>,
    entity:Entity,slot:ActorSlot,release:Release,tick:u64,grapple:&mut PlayerGrapple,
    art:&CharacterAssets,commands:&mut Commands,contacts:&mut ActorContactHistory,
)->Result<bool,String>{
    if dedicated_npc_effective_action(actions,planning,entity,art)?.is_none(){return Ok(false)}
    let source_tick=i32::try_from(tick).map_err(|_|"dedicated release exceeds source clock")?;
    let request=match release{Release::Rear=>0x45,Release::Neutral=>0xab,
        Release::Forward=>0xbb,Release::Overhead=>0xb4};
    select_dedicated_npc_action(actions,entity,request,art,commands,contacts)?;
    if release==Release::Neutral {
        set_dedicated_npc_recovery(actions,planning,entity,source_tick.wrapping_add(0xf))?;
        //The source unlinks immediately. Generic neutral state is not another
        //animation clock for this actor; its dedicated433E50 selects idle.
        grapple.take_neutral_release(slot);
    }else if release==Release::Rear {
        if grapple.active_for(crate::game::PlayerSlot::FIRST).is_some_and(|p|p.slot==slot){grapple.clear_active_for(crate::game::PlayerSlot::FIRST);}
    }else{
        //ActualBB/B4 events and38670 now own throw damage/roots/recovery.
        //Do not also run the generic elapsed-time throw callback.
        grapple.released.remove(&slot.0);
        queue_throw_owner(commands,entity);
    }
    Ok(true)
}

///The direct_player chain applies this actual component write before the
///following NPC callback. No event queue or secondary actor state is created.
pub(super) fn queue_throw_owner(commands:&mut Commands,entity:Entity){
    commands.queue(move |world:&mut World|{
        if let Some(mut fighter)=world.get_mut::<Fighter>(entity){fighter.last_damage_from=Some(0);}
        else{error!("dedicated thrown actor lost Fighter before the NPC boundary");}
    });
}
