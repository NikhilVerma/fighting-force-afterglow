//! Atomic native controller/late-motion transaction selected by a validated
//! ActorControllerPlan. Legacy research batches remain separate when absent.
use super::*;
use bevy::ecs::system::RunSystemOnce;
use ordinary_actor_capability::ActorControllerPlan;

pub(super) fn active(plan:Option<Res<ActorControllerPlan>>)->bool{plan.is_some()}
fn plan(world:&World)->Result<Vec<i16>,String>{
 let plan=world.get_resource::<ActorControllerPlan>().ok_or("canonical actor phase requires validated content plan")?;
 let stage=world.get_resource::<StageBlueprint>().ok_or("canonical actor phase stage absent")?;
 if plan.stage()!=&stage.stage_id{return Err("canonical actor plan belongs to another stage".into())}
 if world.get_resource::<cached_actor_geometry::ActorFrameGeometry>().is_none(){return Err("canonical actor phase requires pre-player geometry cache".into())}
 if actor_environment_suffix::EnvironmentControls::required(&stage.stage_id){
  let controls=world.get_resource::<actor_environment_suffix::EnvironmentControls>().ok_or("canonical actor suffix requires actual environment controls")?;
  if controls.stage()!=&stage.stage_id{return Err("canonical actor suffix controls stage mismatch".into())}
 }
 Ok(plan.ordinary_kinds().to_vec())
}
///Validate existing allocated owners BEFORE42C560 changes any clock/RNG.
fn preflight(world:&World,kinds:&[i16])->Result<(),String>{
 for e in world.iter_entities().filter(|e|e.get::<ActorSlot>().is_some()){
  let Some(actor)=actor_presence::entity(world,e.id())?else{continue};
  if actor.slot.0<2{continue}
  let kind=actor.kind;
  if kind==17{if !e.contains::<VehicleBrain>(){return Err("canonical type17 has no vehicle owner".into())}}
  else if matches!(kind,48|50){if !e.contains::<crate::source_action_playback::SourceActionPlayback>(){return Err(format!("canonical boss{kind} lacks its one source clock"))}}
  else if kind==51||kinds.contains(&kind){if !e.contains::<ScriptedActorPlayback>(){return Err(format!("canonical actor{kind} lacks its one scripted clock"))}}
  else{return Err(format!("canonical actor{kind} is outside the validated loaded controller plan"))}
  if e.get::<Fighter>().is_some_and(|f|f.attack.is_some()){return Err(format!("canonical actor{} retains a competing legacy attack clock",actor.slot.0))}
 }
 if world.get_resource::<enemy_fire::PendingShots>().is_some_and(|p|!p.0.is_empty()){
  return Err("canonical actor phase cannot consume legacy queued enemy shots".into())
 }
 Ok(())
}
///42C560 once, live2..7 callback order, then its required environment suffix.
pub(super) fn try_controllers(world:&mut World)->Result<(),String>{
 let kinds=plan(world)?;preflight(world,&kinds)?;
 ordered_actor_controllers::try_advance(world,&kinds)?;
 let stage=&world.resource::<StageBlueprint>().stage_id;
 if actor_environment_suffix::EnvironmentControls::required(stage){
  world.run_system_once(actor_environment_suffix::try_advance).map_err(|e|format!("source controller suffix system: {e}"))??;
 }
 Ok(())
}
fn report(world:&mut World,phase:&str,result:Result<(),String>){
 if let Err(error)=result{error!("canonical {phase}: {error}");world.write_message(bevy::app::AppExit::error());}
}
pub(super) fn controllers(world:&mut World){let result=try_controllers(world);report(world,"controllers",result);}
///43B000's actor subloop. Each source slot decays its OWN hit total before
///its null/decode/map/separation work, then clears66/runs4378B0. Actor callbacks
///can change later slots; identity/data are re-read at every turn.
pub(super) fn try_late(world:&mut World)->Result<(),String>{
 plan(world)?;
 if world.get_resource::<SpecialMotionContacts>().is_some_and(|c|!c.0.is_empty()){return Err("canonical late phase still has deferred player map contacts".into())}
 for slot in 0..8{
  let Some(entity)=actor_presence::slot(world,slot)?else{continue};
  if let Some(mut fighter)=world.get_mut::<Fighter>(entity){if fighter.hit_total>0{fighter.hit_total-=1}}
  else if let Some(mut bike)=world.get_mut::<bike_integrity::BikeIntegrity>(entity){bike.decay_hit_total();}
  else{return Err(format!("allocated late actor{slot} lacks its actual hit-total owner"))}
  ordered_movement_host::try_move_actor_now(world,entity)?;
  //Source executes this even when null/finished/kind17 skipped38670.
  if !world.entities().contains(entity){return Err("late actor retired before its required source region tail".into())}
  actor_region_trigger::post_slot(world,entity)?;
 }
 Ok(())
}
pub(super) fn late(world:&mut World){let result=try_late(world);report(world,"late actor motion",result);}

