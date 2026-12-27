//!43B770 hall branch on its existing controller/audio/scene/map owners.
//!Only immutable source-slot metadata lives here. No second clock or row pool.
use super::*;
use scene_update_order::{SceneOwner,SceneSlot,SceneUpdateOrder};
#[derive(Resource,Clone,Debug)]pub(crate) struct HallSceneBindings{stage:crate::stage_catalog::StageId,platforms:[SceneSlot;8],endpoint:usize}
impl HallSceneBindings{
 pub(crate) fn from_world(world:&World)->Result<Self,String>{
  let stage=&world.resource::<StageBlueprint>().stage_id;if stage.campaign_index()!=Some(2){return Err("hall controller requires actual source branch2".into())}
  let order=world.get_resource::<SceneUpdateOrder>().ok_or("hall actual scene order absent")?;let rows=world.get_resource::<static_scene_rows::StaticSceneRows>().ok_or("hall actual scene cells absent")?;
  let bases=(0..order.len()).filter(|&slot|rows.initial_row(slot).is_some_and(|row|row.model_id==0x85)&&order.initialized_origin(order.slot(slot).unwrap()).is_ok_and(|origin|origin.parent_slot.is_none())).collect::<Vec<_>>();
  //411DC0 overwrites C74CF8 on every85 placement: the last actual base wins.
  let base=bases.last().copied().ok_or("hall411DC0 platform origin absent")?;
  let platforms:[SceneSlot;8]=(0..8).map(|index|order.slot(base+index)).collect::<Result<Vec<_>,_>>()?.try_into().map_err(|_|"hall needs eight actual expanded slots")?;
  let metadata=Self{stage:stage.clone(),platforms,endpoint:world.resource::<WorldCollision>().exit_control_record().ok_or("hall actual C6F980 endpoint absent")?};metadata.validate(world)?;Ok(metadata)
 }
 pub(crate) fn validate(&self,world:&World)->Result<(),String>{
  if &world.resource::<StageBlueprint>().stage_id!=&self.stage{return Err("hall scene metadata belongs to another stage".into())}
  let order=world.resource::<SceneUpdateOrder>();let rows=world.resource::<static_scene_rows::StaticSceneRows>();let base=self.platforms[0].index();let origin=order.initialized_origin(self.platforms[0])?;
  for(index,&slot)in self.platforms.iter().enumerate(){
   if slot.index()!=base+index||order.owner(slot)?!=(SceneOwner::StaticRow{row:slot}){return Err("hall platform lacks its unique actual sparse owner".into())}
   let initial=rows.initial_row(slot.index()).ok_or("hall source platform initializer absent")?;let actual=rows.row(slot.index()).ok_or("hall live platform cell absent")?;
   if initial.model_id!=if index<4{0x85}else{0x86}||actual.model_id!=initial.model_id{return Err("hall expanded model family differs from411DC0".into())}
   let child=order.initialized_origin(slot)?;if child.mpd_offset!=origin.mpd_offset||(index>0&&(child.parent_slot!=Some(base)||child.generated_by!=fighting_force_pc_core::pc_ordered_stage_map::GeneratedBy::VehicleShell00411dc0)){return Err("hall expansion provenance differs from actual411DC0".into())}
  }
  if world.resource::<WorldCollision>().exit_control_record()!=Some(self.endpoint){return Err("hall endpoint record identity changed".into())}Ok(())
 }
 pub(crate) fn platforms(&self)->[SceneSlot;8]{self.platforms}
 pub(crate) fn endpoint(&self)->usize{self.endpoint}
}
pub(crate) fn install(world:&mut World)->Result<(),String>{
 if world.resource::<StageBlueprint>().stage_id.campaign_index()!=Some(2){world.remove_resource::<HallSceneBindings>();return Ok(())}
 let bindings=HallSceneBindings::from_world(world)?;world.insert_resource(bindings);Ok(())
}
pub(crate) fn queue_install(commands:&mut Commands){commands.queue(|world:&mut World|{if let Err(error)=install(world){error!("cannot initialize canonical hall: {error}");world.write_message(bevy::app::AppExit::error());}});}
fn live_actor_beyond_z(world:&World)->Result<bool,String>{
 let mut seen=[false;8];let mut beyond=false;
 for entity in world.iter_entities().filter(|entity|entity.contains::<ActorSlot>()){
  let Some(actor)=actor_presence::entity(world,entity.id())?else{continue};let slot=usize::from(actor.slot.0);if slot>=8||seen[slot]{return Err("hall actor registry has invalid/duplicate source slot".into())}seen[slot]=true;
  let health=if let Some(fighter)=entity.get::<Fighter>(){fighter.health}else if let Some(bike)=entity.get::<bike_integrity::BikeIntegrity>(){i32::from(bike.current_integrity())}else{return Err("hall live actor lacks its actual health owner".into())};
  if health>0&&entity.get::<Body>().ok_or("hall live actor position absent")?.source_position.z>0x02000000{beyond=true;}
 }Ok(beyond)
}
///Hall branch ONLY. Common43B770 clock decrement remains scene_clock's job.
pub(crate) fn advance(world:&mut World)->Result<(),String>{
 let bindings=world.get_resource::<HallSceneBindings>().ok_or("hall scene bindings absent")?.clone();bindings.validate(world)?;
 let run=world.resource::<StageRun>();let frame=run.ticks.wrapping_add(1);let hall=run.hall.as_ref().ok_or("hall controller state absent")?;
 let gate=if hall.needs_actor_gate(frame){live_actor_beyond_z(world)?}else{false};
 let queued=match &run.progress{StageProgress::Spawning(sequence)=>world.resource::<StageBlueprint>().waves.get(sequence.wave_index).ok_or("hall pending source event absent")?.spawns.len().checked_sub(sequence.next_spawn).ok_or("hall source spawn cursor exceeds event")?,StageProgress::WaitingForHall{wave_index} if *wave_index>0=>world.resource::<StageBlueprint>().waves.get(*wave_index).ok_or("hall loaded header event absent")?.spawns.len(),_=>0};
 let audio=world.get_resource::<vulkan_bootstrap::SharedStageAudio>().ok_or("hall shared stage-audio owner absent")?;if audio.started_for!=Some(2){return Err("hall ambient440750 was not initialized before controller".into())}let channel=audio.audio.engine;
 let step=world.resource_mut::<StageRun>().hall.as_mut().unwrap().advance(crate::stage13_hall::HallInputs{frame,queued_spawns:queued,live_actor_beyond_z_gate:gate});
 for sound in step.sounds.into_iter().flatten(){world.resource_mut::<SoundCueQueue>().push(sound.id,sound.volume,sound.pitch);}
 if step.endpoint_disabled{world.resource_mut::<StageRun>().stage13_endpoint_disabled=true;world.resource_mut::<WorldCollision>().set_map_control(bindings.endpoint,0)?;}
 world.resource_mut::<SoundCueQueue>().set_frequency(channel,step.loop_frequency);
 let mut rows=world.resource_mut::<static_scene_rows::StaticSceneRows>();for(index,slot)in bindings.platforms.into_iter().enumerate(){rows.row_mut(slot.index()).ok_or("hall platform disappeared")?.position.y=step.floor_y_fixed.wrapping_add(((index%4)as i32)*0x03000000);}
 Ok(())
}
///Compatibility phase while other content still blocks the whole static plan.
///This uses the SAME real owners at43B770 and suppresses the old carry tick.
pub(crate) fn legacy_control(world:&mut World){
 if !world.contains_resource::<HallSceneBindings>(){return}
 let result=scene_clock::advance_non_subway(world).and_then(|_|advance(world));if let Err(error)=result{error!("canonical hall43B770: {error}");world.write_message(bevy::app::AppExit::error());}
}

