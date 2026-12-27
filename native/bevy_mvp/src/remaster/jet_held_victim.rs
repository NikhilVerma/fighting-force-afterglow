//! Source433780's held-victim prefix, before live animation event capture.
//! PlayerGrapple owns the link/escape byte; Jet owns actual playback and body.
use crate::actor_contact_history::ActorContactHistory;
use super::{jet_native_controller::{JetGroundActor,JetFrameServices},held_victim::{self,VictimAction,Selection},
    player_grapple::PlayerGrapple,dedicated_hand_release_points};
use crate::{content::CharacterId,camera_heading::CameraPose,world_collision::FixedPoint};
use fighting_force_pc_core::{pc_collision::{self,RuntimeShape},pc_held_actor_follow::{self,HeldActor,Holder}};

pub(super) struct PlayerHolder{pub character:CharacterId,pub position:FixedPoint,pub heading:u16,pub carry_mode:u8}
pub(super) fn advance(a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>,
    grapple:&mut PlayerGrapple,holder:PlayerHolder,victim_carry:&super::actor_carry_state::ActorCarryState,camera:CameraPose,shapes:&[RuntimeShape])->Result<(),String>{
    if a.brain.source_type!=48 {return Err("held Jet prefix requires source actor48".into())}
    if !grapple.still_linked(a.slot){return Ok(())}
    let holder_kind=holder.character.player_source_kind().ok_or("held Jet holder is not a supported selected fighter")?;
    let tick=u64::try_from(s.tick).map_err(|_|"negative held Jet source clock")?;
    //Source432330 releases ordinary and special hands before countdown/follow.
    if a.equipment.right.is_some()||a.equipment.left.is_some(){
        let [right,left]=dedicated_hand_release_points(s.art,CharacterId::Jet,a.pose,a.body,a.brain.heading_index,camera)?;
        a.equipment.release_hands(s.items,right,left)?;
    }
    let action=a.playback.action();
    let kind=match action{0xab=>VictimAction::Held,0xac=>VictimAction::CarriedStart,
        0x4d=>VictimAction::CarriedLoop,0x8b=>VictimAction::NoFollow,_=>VictimAction::Other};
    let remaining=grapple.active_for(crate::game::PlayerSlot::FIRST).as_ref().ok_or("held Jet lost its shared pair")?.escape_remaining;
    let step=held_victim::advance(held_victim::Input{linked:true,before_recovery_deadline:s.tick<a.planning.next_attack_at,
        remaining,action:kind,exhausted:a.playback.finished()});
    if let Some(pair)=grapple.active_for_mut(crate::game::PlayerSlot::FIRST){pair.escape_remaining=step.remaining;
        //This prefix already owns this tick's42C9D0 decision. The later
        //ordinary follow system must neither repeat it nor follow an escape.
        pair.skip_follow_tick=Some(tick);}
    if step.follow{
        //Ordinary front grabs use mode0; carried AC/4D are explicitly
        //suppressed by the checked source helper before the geometry query.
        let result=pc_held_actor_follow::follow_held_actor(s.executable,Holder{actor_type:holder_kind,
            heading:holder.heading,position:[holder.position.x,holder.position.z],hold_mode:holder.carry_mode},
            HeldActor{action,heading:a.brain.heading_index,position:[a.body.source_position.x,a.body.source_position.z],hold_mode:victim_carry.mode},
            |current,proposed|{let result=pc_collision::resolve_runtime_shapes(s.executable,current[0],current[1],proposed[0],proposed[1],shapes)?;
                Ok([result.x_fixed_16_16,result.z_fixed_16_16])})?;
        a.brain.heading_index=result.actor.heading;a.fighter.facing=crate::enemy_steering::facing(result.actor.heading);
        if result.still_linked {a.body.source_position=FixedPoint{x:result.actor.position[0],z:result.actor.position[1]};
            a.body.position=a.body.source_position.world();}
        else{grapple.clear_active_for(crate::game::PlayerSlot::FIRST);}
    }
    if step.restart_carried {a.playback.restart_finished_loop_without_reset()?;}
    if let Some(selection)=step.select{
        super::super::jet_ground_movement::request_action(s.art,s.items,a.equipment,a.planning,a.playback,a.counters,a.contacts,s.tick,
            i32::from(selection.source_slot()))?;
        if let Some(pair)=grapple.active_for_mut(crate::game::PlayerSlot::FIRST){match selection {
            Selection::Escape=>pair.escaping=true,
            Selection::Held=>{pair.escaping=false;pair.selected_tick=tick;},
            Selection::CarriedLoop=>{},
        }}
    }
    Ok(())
}


