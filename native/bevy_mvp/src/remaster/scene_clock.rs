//!One actual C5DE58 owner selected by installed source content capability.
//!Other subway carry fields remain live across stage handoff; no timer mirror.
use super::*;
use crate::stage41_host::{Stage41Host,SubwayCarry};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub(crate) enum Owner{Sequence,Subway,Carry}
pub(crate) fn owner(world:&World)->Result<Owner,String>{
 match(world.contains_resource::<crate::scripted_object_runtime::SequenceObjects>(),world.contains_resource::<Stage41Host>()){
  (true,true)=>Err("source C5DE58 has two installed active controller owners".into()),(true,false)=>Ok(Owner::Sequence),(false,true)=>Ok(Owner::Subway),(false,false)if world.contains_resource::<SubwayCarry>()=>Ok(Owner::Carry),_=>Err("source C5DE58 has no retained countdown owner".into())}
}
pub(crate) fn current(world:&World)->Result<i32,String>{Ok(match owner(world)?{Owner::Sequence=>world.resource::<StageRun>().scripted_sequence.state.timer,Owner::Subway=>world.resource::<Stage41Host>().runtime.countdown,Owner::Carry=>world.resource::<SubwayCarry>().countdown})}
///43B770 entry. The subway host performs its same decrement internally before
///its stage callback; calling this as well for Subway is an ownership error.
pub(crate) fn advance_non_subway(world:&mut World)->Result<(),String>{
 match owner(world)?{
  Owner::Sequence=>world.resource_mut::<StageRun>().scripted_sequence.state.advance_timer(),
  Owner::Carry=>{let mut c=world.resource_mut::<SubwayCarry>();if c.countdown>0{c.countdown-=1}},
  Owner::Subway=>return Err("subway stage callback already owns its C5DE58 decrement".into()),
 }Ok(())
}
///Content-load transfer, before queued opcode writes. Fresh layout resets must
///preserve this field. Do not call on a restored or already-running stage.
pub(crate) fn seed_new_run(run:&mut StageRun,incoming:&SubwayCarry){run.scripted_sequence.state.timer=incoming.countdown;}
///Handoff reads the active owner, preserving all other carry values verbatim.
pub(crate) fn export_carry(world:&World)->Result<SubwayCarry,String>{
 if let Some(host)=world.get_resource::<Stage41Host>(){return Ok(host.carry(host.runtime.world.selected_side))}
 let mut out=*world.get_resource::<SubwayCarry>().ok_or("scene clock handoff lacks retained subway carry metadata")?;
 out.countdown=current(world)?;Ok(out)
}
///SystemParam-friendly equivalent for the campaign exporter.
pub(crate) fn export_from_parts(mut carry:SubwayCarry,sequence_present:bool,run:&StageRun,subway:Option<&Stage41Host>)->Result<SubwayCarry,String>{
 if sequence_present&&subway.is_some(){return Err("handoff has two active C5DE58 owners".into())}
 if let Some(host)=subway{return Ok(host.carry(carry.selected_side))}
 if sequence_present{carry.countdown=run.scripted_sequence.state.timer}
 Ok(carry)
}

