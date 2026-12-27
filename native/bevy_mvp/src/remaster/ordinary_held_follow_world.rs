//!433780 held-prefix continuation, with exclusive live42C9D0/37CE0 before
//!the same actor resumes contacts/events/defense/action. No actor clock here.
use super::*;
use bevy::ecs::system::RunSystemOnce;
use fighting_force_pc_core::pc_held_actor_follow::{self,Holder,HeldActor};
fn request(In((entity,slot)):In<(Entity,i32)>,art:Res<CharacterAssets>,items:Res<WorldItems>,run:Res<StageRun>,
 mut actors:Query<(&ActorSlot,&mut Body,&mut Fighter,&mut EnemyBrain,&mut EnemyEquipment,&mut ComboState,
 &mut crate::actor_elevation::ActorElevation,&mut ScriptedActorPlayback,&mut ActorContactHistory),With<Enemy>>,
)->Result<(),String>{
 let(at,mut body,mut fighter,mut brain,mut equipment,mut combo,mut elevation,mut animation,mut contacts)=actors.get_mut(entity).map_err(|_|"held request actual action owners absent")?;
 let mut actor=scripted_recovery::RecoveryActor{slot:*at,body:&mut body,fighter:&mut fighter,brain:&mut brain,equipment:&mut equipment,combo:&mut combo,elevation:&mut elevation,animation:&mut animation,contacts:&mut contacts};
 let tick=i32::try_from(run.ticks+1).map_err(|_|"held request tick exceeds source integer")?;
 scripted_npc_planner::request(&mut actor,&scripted_npc_planner::SelectionInputs{art:&art,executable:art.executable(),items:&items,tick},slot)?;Ok(())
}
fn select(world:&mut World,entity:Entity,slot:i32)->Result<(),String>{world.run_system_once_with(request,(entity,slot)).map_err(|e|format!("held selection system: {e}"))?}
fn release_hands(world:&mut World,entity:Entity,slot:ActorSlot)->Result<(),String>{
 if !world.get::<EnemyEquipment>(entity).is_some_and(|eq|eq.right.is_some()||eq.left.is_some()){return Ok(())}
 let hands={let art=world.resource::<CharacterAssets>();let view=world.resource::<cached_actor_geometry::ActorFrameGeometry>().view(entity,slot);let camera=world.resource::<CameraHeading>().pose();[view.joint(art,3,camera)?,view.joint(art,2,camera)?]};
 world.resource_scope(|world,mut items:Mut<WorldItems>|world.get_mut::<EnemyEquipment>(entity).ok_or("held inventory owner vanished")?.release_hands(&mut items,hands[0],hands[1]))
}
pub(super) fn advance(world:&mut World,entity:Entity)->Result<(),String>{
 let slot=*world.get::<ActorSlot>(entity).ok_or("held continuation slot absent")?;
 if !world.resource::<PlayerGrapple>().still_linked(slot){return Ok(())}
 release_hands(world,entity,slot)?;
 let tick=world.resource::<StageRun>().ticks.checked_add(1).ok_or("held tick overflow")?;let deadline=world.get::<ComboState>(entity).ok_or("held B0 owner absent")?.ready_at;
 let raw=world.get::<ScriptedActorPlayback>(entity).ok_or("held sole animation owner absent")?.action();
 if tick>=deadline{
  let mut grapple=world.resource_mut::<PlayerGrapple>();let pair=grapple.victim_pair_mut(slot).ok_or("held countdown owner absent")?;pair.escape_remaining=pair.escape_remaining.wrapping_sub(1);
  if pair.escape_remaining<0&&raw==0xab{drop(grapple);select(world,entity,0x24)?;if let Some(pair)=world.resource_mut::<PlayerGrapple>().victim_pair_mut(slot){pair.escaping=true;pair.skip_follow_tick=Some(tick);}return Ok(())}
 }
 if raw!=0x8b{
  //433780 passes this victim's incoming holder78 to42C9D0. Outgoing7A
  //may already have cleared/rebound; the retained directed link still owns it.
  let owner=world.resource::<PlayerGrapple>().victim_pair(slot).ok_or("held follow incoming holder absent")?.holder;
  let holder=actor_presence::slot(world,owner.index()as u8)?.ok_or("held actor's actual player holder absent")?;
  if world.get::<Player>(holder).is_none(){return Err("held incoming holder lacks Player owner".into())}
  let holder_body=world.get::<Body>(holder).ok_or("held holder Body absent")?.source_position;
  let heading=world.get::<PlayerHeading>(holder).ok_or("held holder heading absent")?.index;
  let kind=world.get::<CharacterId>(holder).and_then(|c|c.player_source_kind()).ok_or("held holder kind absent")?;
  let holder_mode=world.get::<actor_carry_state::ActorCarryState>(holder).ok_or("held holder79 owner absent")?.mode;
  let victim_mode=world.get::<actor_carry_state::ActorCarryState>(entity).ok_or("held victim79 owner absent")?.mode;
  let body=world.get::<Body>(entity).ok_or("held victim Body absent")?.source_position;
  let victim_heading=world.get::<EnemyBrain>(entity).ok_or("held victim heading absent")?.heading_index;
  let exe=world.resource::<WorldCollision>().executable_handle();
  let followed=pc_held_actor_follow::follow_held_actor(&exe,Holder{actor_type:kind,heading,position:[holder_body.x,holder_body.z],hold_mode:holder_mode},
   HeldActor{action:raw,heading:victim_heading,position:[body.x,body.z],hold_mode:victim_mode},|_,proposal|{
    world.get_mut::<EnemyBrain>(entity).ok_or("held heading owner vanished")?.heading_index=heading^0x400;
    world.get_mut::<Fighter>(entity).ok_or("held fighter vanished")?.facing=enemy_steering::facing(heading^0x400);
    let resolved=ordered_movement_host::try_resolve_map_now(world,entity,FixedPoint{x:proposal[0],z:proposal[1]})?;
    Ok([resolved.x,resolved.z])
   })?;
  if followed.still_linked{
   let mut body=world.get_mut::<Body>(entity).ok_or("held position owner vanished")?;body.source_position=FixedPoint{x:followed.actor.position[0],z:followed.actor.position[1]};body.position=body.source_position.world();
  }else{
   let mut grapple=world.resource_mut::<PlayerGrapple>();grapple.clear_pair_containing_victim(slot);
  }
 }
 if let Some(pair)=world.resource_mut::<PlayerGrapple>().victim_pair_mut(slot){pair.skip_follow_tick=Some(tick);}
 //The source reads4/C AFTER the live callback, including nested selection.
 let animation=world.get::<ScriptedActorPlayback>(entity).ok_or("held animation retired before prefix tail")?;
 if animation.finished(){let raw=animation.action();
  if raw==0x4d{world.get_mut::<ScriptedActorPlayback>(entity).unwrap().restart_finished_loop_without_reset()?;}
  else{select(world,entity,if raw==0xac{0x4d}else{0xab})?;
   if raw!=0xac{if let Some(pair)=world.resource_mut::<PlayerGrapple>().victim_pair_mut(slot){pair.escaping=false;pair.selected_tick=tick;}}
  }
 }
 Ok(())
}


