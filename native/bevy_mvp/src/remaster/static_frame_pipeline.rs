//!43B770 control →43B000 actors →live static callbacks. Installation is a
//!whole-transaction capability check; a failed new turn never runs old batches.
use super::*;
use bevy::ecs::system::RunSystemOnce;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]enum Control{Hall,Stage14Explosion,Stage15Opening,TimerOnly,Stage22Demolition,DoorSurface,Subway,ScriptGate,Crossing,AirCrossing,StreetCrossing}
#[derive(Resource,Clone,Debug)]pub(crate) struct StaticFramePlan{stage:crate::stage_catalog::StageId,control:Control}
fn control(world:&World)->Result<Control,String>{
 let stage=&world.resource::<StageBlueprint>().stage_id;
 let index=stage.campaign_index().ok_or("static transaction stage lacks source index")?;
 match index{
  0=>Ok(Control::DoorSurface),
  1=>{world.get_resource::<stage12_gate_cleanup::Stage12GateCleanup>().ok_or("Stage12 post-static cleanup factory service absent")?;Ok(Control::TimerOnly)},
  2=>{world.get_resource::<stage13_hall_host::HallSceneBindings>().ok_or("hall actual scene/controller binding absent")?.validate(world)?;Ok(Control::Hall)},
  3=>{stage14_explosion_control::validate(world)?;Ok(Control::Stage14Explosion)},
  4=>{stage15_opening_control::validate(world)?;Ok(Control::Stage15Opening)},
  6=>{stage22_demolition_control::validate(world)?;Ok(Control::Stage22Demolition)},
  7=>{world.get_resource::<crate::script_gate_runtime::ScriptGateRuntime>().ok_or("Stage31 source gate owner absent")?
      .validate_stage31_control(world.resource::<WorldCollision>())?;Ok(Control::ScriptGate)},
  10=>Ok(Control::AirCrossing),
  11=>{world.resource::<WorldCollision>().crossing_control_record().ok_or("street crossing retained map binding absent")?;Ok(Control::StreetCrossing)},
  12|13=>{world.get_resource::<crate::stage41_host::Stage41Host>().ok_or("subway43B770 actual host absent")?;Ok(Control::Subway)},
  14=>{world.get_resource::<crate::script_gate_runtime::ScriptGateRuntime>().ok_or("43B260 actual gate host absent")?;Ok(Control::ScriptGate)},
  17=>Ok(Control::DoorSurface),
  20=>{world.resource::<WorldCollision>().crossing_control_record().ok_or("crossing43B770 map owner absent")?;Ok(Control::Crossing)},
  _=>Ok(Control::TimerOnly),
 }
}
pub(crate) fn validate(world:&World)->Result<StaticFramePlan,String>{
 let stage=&world.get_resource::<StageBlueprint>().ok_or("static transaction content absent")?.stage_id;
 let actors=world.get_resource::<ordinary_actor_capability::ActorControllerPlan>().ok_or("static transaction requires canonical actor controller/late ownership")?;
 if actors.stage()!=stage{return Err("static and actor transaction stages differ".into())}
 scene_clock::owner(world)?;
 let control=control(world)?;
 static_scene_dispatch::coverage(world)?;
 let order=world.resource::<scene_update_order::SceneUpdateOrder>();
 if order.bindings().iter().any(|entry|entry.owner.is_none()){return Err("static transaction has unclaimed actual source rows".into())}
 Ok(StaticFramePlan{stage:stage.clone(),control})
}
pub(crate) fn active(plan:Option<Res<StaticFramePlan>>)->bool{plan.is_some()}
fn current(world:&World)->Result<Control,String>{
 let saved=world.get_resource::<StaticFramePlan>().ok_or("static transaction not installed")?;
 let fresh=validate(world)?;
 if fresh.stage!=saved.stage||fresh.control!=saved.control{return Err("static transaction capability changed after allocation/restore".into())}
 Ok(saved.control)
}
///Called after the deferred fresh-stage owner-registration barrier. A missing
///service keeps the ENTIRE old static/control batch; it does not half-activate.
pub(crate) fn install(world:&mut World)->Result<(),String>{
 world.remove_resource::<StaticFramePlan>();
 let plan=validate(world)?;world.insert_resource(plan);Ok(())
}
///Pending opcode writes originate at the preceding post-camera interpreter.
///Publish at that same tail, before next427BC0/player, without a timer tick.
pub(crate) fn try_publish_commands(world:&mut World)->Result<(),String>{
 current(world)?;
 if world.contains_resource::<crate::scripted_object_runtime::SequenceObjects>(){crate::scripted_object_runtime::publish_pending_commands(world)?;}
 Ok(())
}
///The exact43B770 slot, after42C560 and before feedback/actor-late.
pub(crate) fn try_control(world:&mut World)->Result<(),String>{
 match current(world)?{
  Control::Subway=>crate::stage41_host::begin_control_frame(world),
  control=>{
   scene_clock::advance_non_subway(world)?;
   match control{
    Control::Stage14Explosion=>stage14_explosion_control::advance(world),
    Control::Stage15Opening=>stage15_opening_control::advance(world),
    Control::Stage22Demolition=>stage22_demolition_control::advance(world),
    Control::ScriptGate=>world.run_system_once(crate::script_gate_runtime::advance_callback).map_err(|e|format!("43B260 gate service: {e}")),
    Control::Crossing=>world.run_system_once(crate::stage66_crossing::advance).map_err(|e|format!("43B770 crossing service: {e}")),
    Control::Hall=>stage13_hall_host::advance(world),
    Control::AirCrossing|Control::StreetCrossing=>advance_crossing(world,control),
    //44C640/44C840 are surface outputs from the existing door-opening owner.
    //The existing material projection reads that state; no gameplay mutation,
    //RNG or extra controller tick belongs here.
    Control::TimerOnly|Control::DoorSurface=>Ok(()),Control::Subway=>unreachable!(),
   }
  }
 }
}
fn advance_crossing(world:&mut World,control:Control)->Result<(),String>{
 //00404140 reads retained player coordinates even after sourcekind−1. Do
 //not replace this explicit raw player-storage predicate with a health filter.
 let mut players=fighting_force_pc_core::pc_stage_control::PlayerGate{player_count:0,positions:[(0,0);2],health:[0;2]};
 let mut seen=[false;2];for actor in world.iter_entities().filter(|actor|actor.contains::<Player>()){
  let slot=usize::from(actor.get::<ActorSlot>().ok_or("crossing player slot absent")?.0);if slot>=2||seen[slot]{return Err("crossing source player identities invalid".into())}seen[slot]=true;
  let body=actor.get::<Body>().ok_or("crossing raw player position absent")?;let fighter=actor.get::<Fighter>().ok_or("crossing raw player health absent")?;
  players.positions[slot]=(body.source_position.x,body.source_position.z);players.health[slot]=i16::try_from(fighter.health).map_err(|_|"crossing source HP short overflow")?;players.player_count+=1;
 }
 if !seen[0]||players.player_count==2&&!seen[1]{return Err("crossing source players must start at0".into())}
 let released={let state=&mut world.resource_mut::<StageRun>().scripted_sequence.state;match control{
  Control::AirCrossing=>fighting_force_pc_core::pc_stage_control::release_stage33_crossing(&mut state.stage_phase,&mut state.script_locked,&players),
  Control::StreetCrossing=>fighting_force_pc_core::pc_stage_control::release_stage33a_crossing(&mut state.stage_phase,&mut state.script_locked,&players),
  _=>return Err("wrong source crossing control service".into()),
 }};
 if released&&control==Control::StreetCrossing{world.resource_mut::<WorldCollision>().set_crossing_control(3)?;}Ok(())
}
///After actor late/regions and the existing stage23 sky-global slot, before
///43C0D0 effects and43C090 items. This call never decodes/ticks an actor.
pub(crate) fn try_static(world:&mut World)->Result<(),String>{
 current(world)?;
 //C74CF4 stage0 increment intentionally omitted: full-export has no reader.
 //No whole43B000 state/parity claim is made for that unobservable write.
 static_scene_dispatch::advance_callbacks(world)?;
 if world.contains_resource::<stage12_gate_cleanup::Stage12GateCleanup>(){stage12_gate_cleanup::advance(world)?;}
 if world.contains_resource::<crate::scripted_object_runtime::SequenceObjects>(){crate::scripted_object_runtime::finish_ordered_frame(world);}
 Ok(())
}
fn report(world:&mut World,label:&str,result:Result<(),String>){if let Err(error)=result{error!("canonical static {label}: {error}");world.write_message(bevy::app::AppExit::error());}}
pub(crate) fn control_frame(world:&mut World){let result=try_control(world);report(world,"43B770",result);}
pub(crate) fn static_frame(world:&mut World){let result=try_static(world);report(world,"43B000",result);}
pub(crate) fn publish_commands(world:&mut World){let result=try_publish_commands(world);report(world,"script publication",result);}
///Separate command from row claiming: some stages already have a complete
///specialized host and need no sparse resource at all (for example21).
pub(crate) fn queue_install(commands:&mut Commands){commands.queue(|world:&mut World|{
 if let Err(reason)=install(world){
  if let Some(mut telemetry)=world.get_resource_mut::<Telemetry>(){telemetry.record_event(0,"static_transaction_unavailable",&reason);}
 }
});}

