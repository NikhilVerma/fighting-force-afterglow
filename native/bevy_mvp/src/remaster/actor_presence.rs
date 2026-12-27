//!Projection of the actual source type word, independent of vitality.
//!The player entity survives native loss UI/snapshots after44E970 writes−1;
//!PlayerLives owns that removal bit, so an ECS entity alone is not admission.
use super::*;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub(crate) struct ActiveActor{pub slot:ActorSlot,pub kind:i16}
///For borrowed query consumers. No health/action/animation heuristic belongs here.
pub(crate) fn project(slot:ActorSlot,is_player:bool,kind:i16,lives:Option<&PlayerLives>)->Result<Option<ActiveActor>,String>{
 if slot.0>=8{return Err("actor presence source slot outside0..7".into())}
 if kind == -1{return Ok(None)}
 if !(0..64).contains(&kind){return Err("actor source type outside verified0..63 registry".into())}
 if is_player{
  let player_slot=crate::game::PlayerSlot::new(slot.0)?;
  if lives.ok_or("player presence requires canonical PlayerLives removal owner")?.get(player_slot).actor_removed(){return Ok(None)}
 }else if slot.0<2{return Err("non-player occupies source player slot".into())}
 Ok(Some(ActiveActor{slot,kind}))
}
///One owner precedence for World and borrowed-query projections. The mutable
///source inactive word overrides retained immutable bank identity.
pub(crate) fn kind_from_owners(player:bool,character:Option<CharacterId>,brain:Option<&EnemyBrain>,scripted:Option<&scripted_movement_owner::ScriptedActorPlayback>,vehicle:bool,bike:bool)->Result<i16,String>{
 if brain.is_some_and(|b|b.source_type== -1){return Ok(-1)}
 if player{return character.and_then(|c|c.player_source_kind()).ok_or("source player identity absent".into())}
 if let Some(p)=scripted{let kind=p.source_identity().0;if brain.is_some_and(|b|b.source_type!=kind){return Err("actor source kind contradicts retained bank identity".into())}return Ok(kind)}
 if let Some(b)=brain{return Ok(b.source_type)}
 if vehicle{return Ok(17)}if bike{return Ok(51)}
 Err("allocated actor has no source kind owner".into())
}
pub(crate) fn entity(world:&World,id:Entity)->Result<Option<ActiveActor>,String>{
 let Ok(actor)=world.get_entity(id)else{return Ok(None)};
 let slot=*actor.get::<ActorSlot>().ok_or("source actor presence lacks ActorSlot")?;let player=actor.contains::<Player>();
 let kind=kind_from_owners(player,actor.get::<CharacterId>().copied(),actor.get::<EnemyBrain>(),actor.get::<scripted_movement_owner::ScriptedActorPlayback>(),actor.contains::<VehicleBrain>(),actor.contains::<BikeActor>())?;
 project(slot,player,kind,world.get_resource::<PlayerLives>())
}
pub(crate) fn active(world:&World,id:Entity)->Result<bool,String>{Ok(entity(world,id)?.is_some())}
///Retained slot storage for source consumers that deliberately do NOT test
///the type word (437800 ray selection and existing homing target positions).
///Prefer a current allocation over a structurally pending inactive old entity.
pub(crate) fn raw_slot(world:&World,slot:u8)->Result<Option<Entity>,String>{
 if slot>=8{return Err("raw source slot outside0..7".into())}
 let found:Vec<_>=world.iter_entities().filter(|e|e.get::<ActorSlot>().is_some_and(|s|s.0==slot)).map(|e|e.id()).collect();
 if found.len()<2{return Ok(found.first().copied())}
 let mut live=None;
 for id in found{if active(world,id)?{if live.replace(id).is_some(){return Err("duplicate active source slot".into())}}}
 live.map(Some).ok_or("ambiguous retained inactive entities for one source slot".into())
}
///Source type!=-1 admission. This intentionally does not test health.
pub(crate) fn slot(world:&World,slot:u8)->Result<Option<Entity>,String>{
 let Some(id)=raw_slot(world,slot)?else{return Ok(None)};Ok(entity(world,id)?.map(|_|id))
}
pub(crate) fn projected_kind(slot:ActorSlot,is_player:bool,kind:i16,lives:Option<&PlayerLives>)->Result<i16,String>{Ok(project(slot,is_player,kind,lives)?.map_or(-1,|actor|actor.kind))}

