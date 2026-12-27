//! Complete actual player projection shared by dedicated NPC ECS adapters.
use super::*;
use crate::actor_elevation::ActorElevation;
#[derive(bevy::ecs::query::QueryData)]#[query_data(mutable)]
pub(super) struct Owners{
 pub completion:&'static mut super::player_action_completion::PlayerActionCompletion,
 pub entity:Entity,pub slot:&'static ActorSlot,pub character:&'static CharacterId,
 pub body:&'static mut Body,pub pose:&'static SimulationPose,pub fighter:&'static mut Fighter,
 pub stride:&'static mut PlayerStride,pub heading:&'static mut PlayerHeading,pub equipment:&'static mut PlayerEquipment,
 pub counter:&'static mut crate::vulkan_runtime::PlayerContactCounter,pub contacts:&'static mut ActorContactHistory,
 pub effect:&'static mut crate::actor_contact_effect::ActorContactEffect,
 pub carry:&'static mut super::actor_carry_state::ActorCarryState,
 pub elevation:&'static ActorElevation,pub grace:&'static crate::player_contact_grace::PlayerContactGrace,
}
pub(super) type Rows<'w,'s>=Query<'w,'s,Owners,(With<Player>,Without<Enemy>)>;
pub(super) type Markers<'w,'s>=Query<'w,'s,(Entity,&'static ActorSlot),With<Player>>;
pub(super) fn validate(rows:&Rows<'_,'_>,markers:&Markers<'_,'_>,session:Option<&super::player_session::SessionPlayers>,motion:&crate::character_pose::PoseMotionParams)->Result<(),String>{
 let mut slots=rows.iter().map(|p|p.slot.0).collect::<Vec<_>>();slots.sort_unstable();
 super::npc_player_roster::validate_rows(session,markers.iter().map(|(entity,slot)|(entity,slot.0)).collect(),&slots)?;
 for p in rows.iter(){
  motion.for_actor(true,*p.slot,*p.character).map_err(|e|format!("dedicated NPC player bank: {e:?}"))?;
 }
 Ok(())
}
pub(super) fn project_rays(rows:&Rows<'_,'_>,motion:&crate::character_pose::PoseMotionParams,art:&CharacterAssets,run:&StageRun,items:&WorldItems,grapple:&PlayerGrapple,grab:&enemy_grab::EnemyGrab,lives:&PlayerLives)
 ->Result<([fighting_force_pc_core::pc_item_projectile_selectors::ActorHitCandidate;8],[fighting_force_pc_core::pc_item_projectile_impacts::ActorImpactCandidate;8]),String>{
 use fighting_force_pc_core::{pc_item_projectile_selectors::ActorHitCandidate,pc_item_projectile_impacts::ActorImpactCandidate};
 let mut rays=[ActorHitCandidate{animation_slot:0x93,root_y:0,height:0,x_fixed:0,z_fixed:0,byte_78:-1,byte_7a:-1,health:0};8];
 let mut impact=[ActorImpactCandidate{kind:-1,action:0x93,health:0,x_fixed:0,z_fixed:0,projectile_immunity:0};8];
 for p in rows.iter(){
  let at=usize::from(p.slot.0);let owner=PlayerSlot::new(p.slot.0)?;
  let selected=motion.for_actor(true,*p.slot,*p.character).map_err(|e|format!("dedicated NPC ray bank: {e:?}"))?;
  let retain=super::player_action_completion::preserves_decoded(Some(p.completion),*p.slot)?;
  let pose=if retain{p.pose.clone()}else{crate::character_pose::select_simulation_pose(art,selected,run,items,grapple,*p.slot,*p.character,p.fighter,p.body,Some(p.stride),Some(p.equipment),None,None,None,None,None,None,Some(p.pose))};
  let action=grab.pair_for_victim(owner).and_then(|p|p.victim_action).map(|a|i32::from(a.slot))
   .map_or_else(||player_held_victim_action_for_owner(owner,*p.character,p.fighter,p.stride,p.equipment,grapple,art,items),Ok)?;
  let kind=p.character.player_source_kind().ok_or("dedicated NPC receiver is not a player")?;
  let present=super::actor_presence::project(*p.slot,true,kind,Some(lives))?.is_some();
  let links=super::pair_link_projection::player_target(*p.slot,grapple,grab);
  let health=i16::try_from(p.fighter.health).map_err(|_|"dedicated player HP exceeds source word")?;
  rays[at]=ActorHitCandidate{animation_slot:action,root_y:super::missile_runtime::pose_root_y(art,*p.character,&pose)?,height:p.elevation.source_fixed(),x_fixed:p.body.source_position.x,z_fixed:p.body.source_position.z,
   byte_78:links.held_by.map_or(-1,|s|s.0 as i8),byte_7a:links.holding.map_or(-1,|s|s.0 as i8),health};
  impact[at]=ActorImpactCandidate{kind:if present{kind}else{-1},action,health,x_fixed:p.body.source_position.x,z_fixed:p.body.source_position.z,projectile_immunity:p.grace.remaining()as i16};
 }
 Ok((rays,impact))
}
pub(super) fn borrow<'q>(rows:&'q mut Rows<'_,'_>,art:&CharacterAssets,lives:&PlayerLives,cache:Option<&cached_actor_geometry::ActorFrameGeometry>,prior:&PlayerPosesBeforeUpdate,camera:&CameraHeading)
 ->Result<super::npc_player_roster::NpcPlayerRoster<'q>,String>{
 let mut players=rows.iter_mut().collect::<Vec<_>>();players.sort_by_key(|p|p.slot.0);
 let mut result=Vec::new();
 for p in players{
  let kind=p.character.player_source_kind().ok_or("dedicated NPC receiver is not a player")?;
  let present=super::actor_presence::project(*p.slot,true,kind,Some(lives))?.is_some();
  let origin=[p.body.source_position.x,p.elevation.source_fixed(),p.body.source_position.z];
  let hands=if let Some(cache)=cache.filter(|_|present){let view=cache.view(p.entity,*p.slot);[view.joint(art,3,camera.pose())?,view.joint(art,2,camera.pose())?]}
   else{let heading=if present{prior.for_actor(*p.slot)?.heading}else{p.heading.index};
    [art.simulation_joint_point_fixed(*p.character,p.pose,3,origin,heading,camera.pose())?,art.simulation_joint_point_fixed(*p.character,p.pose,2,origin,heading,camera.pose())?]};
  result.push(super::scripted_npc_planner::ClosePlayer{completion:p.completion.into_inner(),present,elevation:p.elevation.source_fixed(),grace:p.grace.remaining(),pose:p.pose,
   carry:p.carry.into_inner(),electrical:p.effect.into_inner(),slot:p.slot.0,character:*p.character,fighter:p.fighter.into_inner(),body:p.body.into_inner(),stride:p.stride.into_inner(),heading:p.heading.into_inner(),equipment:p.equipment.into_inner(),contacts:p.contacts.into_inner(),contact_counter:p.counter.into_inner(),cached_hands:hands});
 }
 Ok(super::npc_player_roster::NpcPlayerRoster{rows:result})
}


