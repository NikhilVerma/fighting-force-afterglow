//! Type32 C70F20 overrides, borrowing the ordinary frame's actual owners.
use super::*;
use super::{scripted_recovery::{RecoveryActor,RecoveryServices},scripted_ordinary_world::OrdinaryWorld};
use fighting_force_pc_core::pc_driver_pair_actions::{self as source,Host,Transform,CarryOffset,SelectionGateway};
struct Borrowed<'a,'b,'c,'d,'e,'f,'g>{world:&'a mut OrdinaryWorld<'b,'c,'d,'e>,actor:&'a mut RecoveryActor<'f>,services:&'a mut RecoveryServices<'g>}
impl Borrowed<'_,'_,'_,'_,'_,'_,'_>{
 fn check_victim(&self,slot:u8)->Result<(),String>{self.world.players.get(slot).map(|_|())}
}
impl Host for Borrowed<'_,'_,'_,'_,'_,'_,'_>{
 fn next_frame(&self)->i32{self.actor.animation.next_frame()}
 fn held_victim(&self)->Option<u8>{self.services.enemy_grab.pair_for_holder(self.actor.slot).filter(|p|p.attachment.holder_holds_victim()).map(|p|p.victim.index() as u8)}
 fn holder_transform(&self)->Transform{Transform{position:[self.actor.body.source_position.x,self.actor.body.source_position.z],heading:self.actor.brain.heading_index}}
 fn victim_transform(&self,v:u8)->Result<Transform,String>{self.check_victim(v)?;let player=self.world.players.get(v)?;Ok(Transform{position:[player.body.source_position.x,player.body.source_position.z],heading:player.heading.index})}
 fn carry_offset(&self)->Result<CarryOffset,String>{Ok(self.world.carry_state.as_deref().ok_or("driver holder lacks canonical carry fields")?.offset)}
 fn set_carry_offset(&mut self,v:CarryOffset)->Result<(),String>{self.world.carry_state.as_deref_mut().ok_or("driver holder lacks canonical carry fields")?.offset=v;Ok(())}
 fn set_holder_heading(&mut self,h:u16)->Result<(),String>{self.actor.brain.heading_index=h;self.actor.fighter.facing=enemy_steering::facing(h);Ok(())}
 fn place_victim(&mut self,v:u8,t:Transform)->Result<(),String>{self.check_victim(v)?;let player=self.world.players.get_mut(v)?;let p=FixedPoint{x:t.position[0],z:t.position[1]};player.body.source_position=p;player.body.position=p.world();player.heading.index=t.heading;player.fighter.facing=enemy_steering::facing(t.heading);Ok(())}
 fn unlink_and_credit(&mut self,v:u8)->Result<(),String>{self.check_victim(v)?;let p=self.services.enemy_grab.pair_for_holder_mut(self.actor.slot).ok_or("driver unlink lost pair")?;if p.holder!=self.actor.slot{return Err("driver unlink holder mismatch".into())}p.attachment.clear_both();p.holder_action=None;self.world.players.get_mut(v)?.fighter.last_damage_from=Some(self.actor.slot.0);Ok(())}
 fn set_player_zero_carry_mode(&mut self)->Result<(),String>{self.check_victim(0)?;self.world.players.get_mut(0)?.carry.mode=1;Ok(())}
 fn select_holder(&mut self,slot:i32,gateway:SelectionGateway)->Result<(),String>{
  let requested=if gateway==SelectionGateway::Player{
   let model=|alias:Option<usize>|alias.and_then(|i|self.services.items.slots.get(i)).map(|item|item.model_id);
   let(previous,next)=fighting_force_pc_core::pc_player_animation_choice::choose_movement_slot(self.actor.animation.action(),slot,
       model(self.actor.equipment.left),model(self.actor.equipment.right),self.services.art.bound_action_clip(self.actor.animation.character()?,0x47).is_some());
   self.world.carry_state.as_deref_mut().ok_or("driver holder lacks canonical carry fields")?.previous_player_action=previous;
   next
  }else{Some(slot)};
  if let Some(raw)=requested{self.actor.animation.select_source_action(self.services.art,self.actor.contacts,u16::try_from(raw).map_err(|_|"driver holder action outside bank")?)?;}
  if let Some(pair)=self.services.enemy_grab.pair_for_holder_mut(self.actor.slot){if pair.holder==self.actor.slot{pair.holder_action=None;}}
  Ok(())
 }
 fn select_victim(&mut self,v:u8,slot:i32)->Result<(),String>{self.check_victim(v)?;let raw=u16::try_from(slot).map_err(|_|"invalid driver victim action")?;
  let pair=self.services.enemy_grab.pair_for_holder_mut(self.actor.slot).ok_or("driver victim selection lost pair")?;
  pair.victim_action=Some(enemy_grab::PairedAction{slot:raw,frame:1,callback_timer:0,local_forward_offset:0,selected_tick:self.services.tick});
  let player=self.world.players.get_mut(v)?;
  enemy_grab::apply_victim_selection_to_character(pair,self.services.art,self.world.motion,self.world.dt,player.character,
    player.fighter,player.body,player.stride,player.heading,player.equipment,player.contacts)?;
  player_action_completion::selection_accepted(player.completion);Ok(())
 }
 fn close_attack(&mut self)->Result<(),String>{super::ordinary_enemy_actions::World::close(self.world,self.actor,self.services)}
 fn random_word(&mut self)->Result<u32,String>{Ok(self.services.combat.shared_random_word())}
}
pub(super) fn advance(world:&mut OrdinaryWorld<'_,'_,'_,'_>,actor:&mut RecoveryActor<'_>,services:&mut RecoveryServices<'_>,action:source::Action)->Result<(),String>{
 if actor.brain.source_type!=32{return Err("driver table callback requires source kind32".into())}
 let exe=services.executable;source::advance(exe,action,&mut Borrowed{world,actor,services})
}
