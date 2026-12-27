//! Synchronous4103B0 Smasher event ->40F400 model25C actor continuation.
//! Allocation belongs to the caller; no map scan or delayed damage queue.
use super::*;
use super::vulkan_outgoing::OutgoingServices;
use fighting_force_pc_core::pc_missile_splash::{self,SplashActor,SplashRequest};
pub(super) struct Owner<'a>{
 pub entity:Entity,pub kind:i16,pub fighter:&'a mut Fighter,
 pub equipment:&'a mut PlayerEquipment,pub position:[i32;3],
}
pub(super) struct Services<'a>{
 pub art:&'a CharacterAssets,pub camera:&'a CameraHeading,pub rules:&'a DamageRules,
 pub geometry:&'a cached_actor_geometry::ActorFrameGeometry,pub exe:&'a[u8],
 pub items:&'a mut WorldItems,pub effects:&'a mut WorldEffects,
 pub combat:&'a mut CombatDirector,pub sounds:&'a mut SoundCueQueue,pub god_mode:bool,
}
pub(super) fn splash(mut owner:Owner<'_>,enemies:&mut GrappleEnemyInputs<'_,'_>,s:Services<'_>)->Result<(),String>{
 let mut actors=[SplashActor::EMPTY;8];
 for(slot,body,fighter,brain,..)in enemies.nearby.iter(){
  if !(2..8).contains(&slot.0)||matches!(brain.source_type,-1|17|51)||fighter.health<=0
   ||brain.spawn_grace_remaining!=0||[body.source_position.x,body.source_position.z]==[owner.position[0],owner.position[2]]{continue}
  let entity=enemies.entities.iter().find(|(_,other)|**other==*slot).map(|(e,_)|e)
   .ok_or("player slam NPC identity absent")?;
  let action=owned_npc_action(&enemies.dedicated_actions,entity)?
   .ok_or("player slam requires the admitted canonical NPC action owner")?.0;
  actors[usize::from(slot.0)]=SplashActor{kind:brain.source_type,action,
   health:i16::try_from(fighter.health).map_err(|_|"slam NPC health exceeds source short")?,
   projectile_immunity:brain.spawn_grace_remaining as i16,
   position:[body.source_position.x,body.source_position.z]};
 }
 let requests=pc_missile_splash::splash_contacts(s.exe,0x25c,[owner.position[0],owner.position[2]],0,&actors)?;
 let base=fighting_force_pc_core::pc_held_item_actor_contact::base_damage(s.exe,0x25c)?;
 //The request list contains six ordered operations per victim. Finish each
 //whole victim here once; do not apply the remaining requests a second time.
 for request in requests{
  let SplashRequest::DamageFromModel{victim,..}=request else{continue};
  let slot=ActorSlot(victim as u8);
  let entity=enemies.entities.iter().find(|(_,other)|**other==slot).map(|(e,_)|e)
   .ok_or("slam selected NPC identity vanished")?;
  let(_,body,mut fighter,mut brain,..)=enemies.nearby.get_mut(entity)
   .map_err(|_|"slam selected NPC fields absent")?;
  let damage=s.rules.enemy_strength(base,0,slot.0,owner.fighter.stats,fighter.stats,fighter.health,fighter.hit_total)?;
  fighter.health=i32::from(damage.health);fighter.hit_total=damage.hit_total;fighter.last_damage_from=Some(0);
  //438DE0 intentionally accounts the OWNER, not the victim. Its target/HUD
  //write precedes facing, full hand release and93 selection for this victim.
  {let view=s.geometry.view(owner.entity,ActorSlot(0));
   let hands=if owner.fighter.health<1&&(owner.equipment.right.is_some()||owner.equipment.left.is_some()){
    Some([view.joint(s.art,3,s.camera.pose())?,view.joint(s.art,2,s.camera.pose())?])
   }else{None};
   let mut services=OutgoingServices{grapple:None,frame_geometry:Some(s.geometry),art:s.art,exe:s.exe,rules:s.rules,camera:s.camera.pose(),
    items:&mut *s.items,effects:&mut *s.effects,combat:&mut *s.combat,sounds:&mut *s.sounds,god_mode:s.god_mode};
   native_area_contact::account_player_owner_parts(owner.kind,owner.fighter,owner.equipment,hands,slot,&mut services,enemies.target.get_mut(crate::game::PlayerSlot::FIRST))?;
  }
  brain.heading_index=fighting_force_pc_core::pc_collision_math::angle_and_distance(s.exe,
   owner.position[0]>>16,owner.position[2]>>16,body.source_position.x>>16,body.source_position.z>>16)?.angle_index as u16^0x400;
  fighter.facing=enemy_steering::facing(brain.heading_index);
  let(_,mut equipment,_)=enemies.equipment.get_mut(entity).map_err(|_|"slam victim inventory absent")?;
  if equipment.right.is_some()||equipment.left.is_some(){
   let view=s.geometry.view(entity,slot);
   equipment.release_hands(s.items,view.joint(s.art,3,s.camera.pose())?,view.joint(s.art,2,s.camera.pose())?)?;
  }
  brain.pickup=None;brain.birth_frame=None;brain.weapon_phase=None;fighter.attack=None;
  drop(equipment);drop(brain);drop(fighter);drop(body);
  let mut history=enemies.histories.get_mut(entity).map_err(|_|"slam victim history absent")?;
  if !select_dedicated_npc_action(&mut enemies.dedicated_actions,entity,0x93,s.art,&mut enemies.commands,&mut history)?{
   return Err("slam victim canonical93 owner disappeared".into());
  }
  //43A6A0 follows the normal93 attempt. Clear the real reciprocal bike
  //owner and publish its same-stack structural overlay before119 selection.
  if matches!(actors[victim].kind,44..=46){
   if let Ok(mounted)=enemies.mounted.get(entity){
    let(_,pending)=enemies.jump_actions.get_mut(entity).map_err(|_|"slam mounted pending owner absent")?;
    let mut pending=pending.ok_or("slam mounted pending cell absent")?;
    if !pending.mounted_cleared{
     enemies.slam_bikes.get_mut(mounted.bike).map_err(|_|"slam mounted bike absent")?.motion.unlink();
     pending.mounted_cleared=true;enemies.commands.entity(entity).remove::<MountedRider>();
     select_dedicated_npc_action(&mut enemies.dedicated_actions,entity,0x119,s.art,&mut enemies.commands,&mut history)?;
    }
   }
  }
 }
 Ok(())
}
