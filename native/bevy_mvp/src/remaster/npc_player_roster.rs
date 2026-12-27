//! Shared borrowed player owners for ordinary and dedicated NPC callbacks.
use super::*;
use super::scripted_npc_planner::ClosePlayer;
pub(super) struct NpcPlayerRoster<'a>{pub rows:Vec<ClosePlayer<'a>>}
impl<'a> NpcPlayerRoster<'a>{
 pub(super) fn get(&self,slot:u8)->Result<&ClosePlayer<'a>,String>{self.rows.iter().find(|p|p.slot==slot).ok_or("ordinary selected player owner absent".into())}
 pub(super) fn get_mut(&mut self,slot:u8)->Result<&mut ClosePlayer<'a>,String>{self.rows.iter_mut().find(|p|p.slot==slot).ok_or("ordinary selected player owner absent".into())}
 pub(super) fn action(&self,slot:u8,grapple:&PlayerGrapple,grab:&enemy_grab::EnemyGrab,art:&CharacterAssets,items:&WorldItems)->Result<i32,String>{
  let p=self.get(slot)?;let owner=PlayerSlot::new(slot)?;
  if let Some(action)=grab.pair_for_victim(owner).and_then(|pair|pair.victim_action){return Ok(i32::from(action.slot))}
  super::scripted_npc_planner::player_action(p,grapple,art,items)
 }
 pub(super) fn targets(&self)->Result<Vec<fighting_force_pc_core::pc_enemy_target::PlayerTarget>,String>{
  self.rows.iter().map(|p|Ok(fighting_force_pc_core::pc_enemy_target::PlayerTarget{character_type:if p.present{super::scripted_npc_planner::player_kind(p.character)?}else{-1},
   health:i16::try_from(p.fighter.health).map_err(|_|"ordinary player HP outside source word")?,x_fixed_16_16:p.body.source_position.x,z_fixed_16_16:p.body.source_position.z})).collect()
 }
 pub(super) fn outgoing(&mut self,grapple:&PlayerGrapple,grab:&enemy_grab::EnemyGrab,art:&CharacterAssets,items:&WorldItems)->Result<Vec<super::vulkan_outgoing::OutgoingPlayer<'_>>,String>{
  self.rows.iter_mut().map(|p|{
   let owner=PlayerSlot::new(p.slot)?;
   let action=if let Some(action)=grab.pair_for_victim(owner).and_then(|pair|pair.victim_action){i32::from(action.slot)}else{super::scripted_npc_planner::player_action(p,grapple,art,items)?};
   let kind=super::scripted_npc_planner::player_kind(p.character)?;
   let position=[p.body.source_position.x,p.elevation,p.body.source_position.z];
   Ok(super::vulkan_outgoing::OutgoingPlayer{completion:Some(&mut *p.completion),electrical:Some(&mut *p.electrical),contacts:p.contacts,body:Some(p.body),slot:p.slot,present:p.present,actor_type:kind,
    position,radius:fighting_force_pc_core::pc_free_item_actor_contact::actor_radius(kind).ok_or("ordinary player radius absent")? as i16,
    action,fighter:p.fighter,stride:p.stride,heading:p.heading,equipment:p.equipment,cached_hands:p.cached_hands,contact_counter:&mut p.contact_counter.0})
  }).collect()
 }
}

///An explicit published session owns admission; query rows only project its actors.
///Legacy one-player research worlds may omit the resource. Two rows may not.
pub(super) fn validate_rows(session:Option<&super::player_session::SessionPlayers>,mut markers:Vec<(Entity,u8)>,rows:&[u8])->Result<(),String>{
 markers.sort_by_key(|(_,slot)|*slot);
 if rows.is_empty()||rows.len()>2||markers.len()!=rows.len()||rows.iter().enumerate().any(|(index,&slot)|usize::from(slot)!=index)
  ||markers.iter().zip(rows).any(|((_,actual),wanted)|actual!=wanted){return Err("NPC actual player lacks complete unique source receiver owners".into())}
 if let Some(session)=session{
  if session.entities().iter().copied().ne(markers.iter().map(|(entity,_)|*entity)){return Err("NPC player projection differs from admitted session actors".into())}
 }else if rows.len()!=1{return Err("NPC paired callback requires explicit admitted session actors".into())}
 Ok(())
}

impl NpcPlayerRoster<'_>{
 pub(super) fn vulkan_contacts(&mut self,grapple:&PlayerGrapple,grab:&enemy_grab::EnemyGrab,art:&CharacterAssets,items:&WorldItems)->Result<Vec<crate::vulkan_contact::ContactPlayer<'_>>,String>{
  self.rows.iter_mut().map(|p|{
   let action=if let Some(action)=grab.pair_for_victim(PlayerSlot::new(p.slot)?).and_then(|pair|pair.victim_action){i32::from(action.slot)}else{super::scripted_npc_planner::player_action(p,grapple,art,items)?};
   Ok(crate::vulkan_contact::ContactPlayer{contacts:p.contacts,slot:p.slot,character:p.character,position:[p.body.source_position.x,p.elevation,p.body.source_position.z],pose:p.pose,present:p.present,action,
    contact:p.electrical,fighter:p.fighter,stride:p.stride,heading:p.heading})
  }).collect()
 }
}
