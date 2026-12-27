//! Unscheduled43B000 walk over the real source-order index and actual owners.
//! Admission resolves LIVE models; it never treats an initial null as immutable.
use super::*;
use scene_update_order::{SceneOwner,SceneSlot,SceneUpdateOrder};
use fighting_force_pc_core::pc_item_update_registry::callback_address;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Service{Skip,Empty,Gate(Entity),Motion(Entity),Traffic(Entity),Canonical(usize),Cryo(usize),Sparse(usize),Subway(usize),Stage21(usize),Street(usize)}

fn canonical_model(world:&World,slot:SceneSlot)->Result<i32,String>{
    let objects=world.get_resource::<crate::scripted_object_runtime::SequenceObjects>().ok_or("scene model has no canonical row owner")?;
    let order=world.resource::<SceneUpdateOrder>();
    if objects.source_scene_origin(slot.index())!=Some(order.initialized_origin(slot)?){return Err("canonical scene provenance differs from order index".into())}
    Ok(objects.ordered_row(slot.index()).ok_or("canonical live scene row absent")?.model_id)
}
fn owner_model(world:&World,slot:SceneSlot)->Result<(Option<SceneOwner>,i32),String>{
    let order=world.resource::<SceneUpdateOrder>();let owner=order.binding(slot.index())?.owner;
    let model=match owner{
        Some(SceneOwner::Prop(entity))=>world.get::<Prop>(entity).ok_or("scene Prop entity absent")?.model_id,
        Some(SceneOwner::PropFollowing(entity))=>{
            let prop=world.get::<Prop>(entity).ok_or("scene following Prop absent")?;
            match(&prop.shell,&prop.vehicle_body,&prop.parked_wheels){
                (Some(shell),None,None)=>shell.following.model,
                (None,Some(body),None)=>body.following_model,
                (None,None,Some(wheels))=>wheels.model,
                _=>return Err("following row has no unique actual model owner".into()),
            }
        },
        Some(SceneOwner::ExtractedRail{row})=>{
            let collision=world.resource::<WorldCollision>();
            let region=collision.extraction_regions().iter().find(|region|region.source_scene_slot==row.index()
                &&collision.linked_scene_slot(region.map_record)==Some(slot.index())).ok_or("rail scene identity has no actual extraction region")?;
            world.get_resource::<rail_weapon::ExtractedRails>().ok_or("rail model owner absent")?.model(region)
        },
        Some(SceneOwner::StaticRow{row})=>{
            let rows=world.get_resource::<static_scene_rows::StaticSceneRows>().ok_or("sparse scene owner resource absent")?;
            if rows.origin(row.index())!=Some(order.initialized_origin(row)?){return Err("sparse scene source identity differs from order".into())}
            rows.row(row.index()).ok_or("sparse scene live cell absent")?.model_id
        },
        Some(SceneOwner::CanonicalRow{row})=>canonical_model(world,row)?,
        Some(SceneOwner::CryoRow{row})=>{
            let runtime=world.get_resource::<crate::cryo_chamber_host::CryoChamberRuntime>().ok_or("cryo scene owner runtime absent")?;
            if !runtime.owns_scene_slot(row.index()){return Err("cryo runtime does not own indexed row".into())}
            canonical_model(world,row)?
        },
        None=>canonical_model(world,slot)?,
        Some(SceneOwner::EnvironmentControl{control})=>{
            let controls=world.get_resource::<actor_environment_suffix::EnvironmentControls>().ok_or("environment scene owner absent")?;
            let(mpd,row)=controls.indexed_row(control,world.resource::<StageRun>()).ok_or("environment live cell absent")?;
            if order.initialized_origin(slot)?.mpd_offset!=mpd{return Err("environment scene provenance differs".into())}row.model_id
        },
        Some(SceneOwner::Stage41Object{object})=>{
            let host=world.get_resource::<crate::stage41_host::Stage41Host>().ok_or("subway actual callback host absent")?;
            if host.object_for_scene_slot(slot.index())!=Some(object){return Err("subway callback source-slot binding differs".into())}
            host.object_model(object)?
        },
        Some(SceneOwner::Stage21Object{object})=>{
            if object!=slot.index(){return Err("Stage21 callback source-slot binding differs".into())}
            let host=world.get_resource::<crate::stage21_object_host::Stage21ObjectHost>().ok_or("Stage21 actual callback host absent")?;
            host.view(object,None)?.model
        },
    };
    Ok((owner,model))
}
fn select(world:&World,slot:SceneSlot)->Result<Service,String>{
    let(owner,model)=owner_model(world,slot)?;
    if model<0{return Err(format!("negative static scene model{model} is outside the source callback table"))}
    let Some(callback)=callback_address(model)?else{return Ok(Service::Skip)};
    if callback==0x44e1b0{return Ok(Service::Empty)} //Source explicit empty function, not a null table entry.
    match owner{
        Some(SceneOwner::Prop(entity))=>{
            let prop=world.get::<Prop>(entity).ok_or("scene Prop disappeared")?;
            if matches!(callback,0x41dce0|0x41e030){street_scene_callbacks::validate_world_slot(world,slot.index())?;return Ok(Service::Street(slot.index()))}
            if prop.stage21_motion.is_some(){
                let host=world.get_resource::<crate::stage21_object_host::Stage21ObjectHost>().ok_or("Stage21 Prop callback host absent")?;
                if host.prop_owner(slot.index())!=Some(entity){return Err("Stage21 Prop callback source-slot binding differs".into())}
                crate::stage21_object_host::validate_world_slot(world,slot.index())?;
                return Ok(Service::Stage21(slot.index()));
            }
            if prop_update_service::is_gate_callback(model)?{
                if prop.gate_motion.is_none(){return Err("gate callback state owner absent".into())}return Ok(Service::Gate(entity))
            }
            if callback==0x40d6b0{crate::traffic_motion::validate_world_entity(world,entity)?;return Ok(Service::Traffic(entity))}
            if callback==0x40c430&&prop.vehicle_body.is_none(){
                crate::traffic_motion::validate_world_entity(world,entity)?;return Ok(Service::Traffic(entity))
            }
            if prop_update_service::is_motion_callback(model)?{
                match callback{
                    0x40bff0|0x40c0c0=>{
                        if usize::from(prop.car_frame.is_some())+usize::from(prop.shell.is_some())+usize::from(prop.vehicle_body.is_some())!=1{return Err("body callback lacks unique actual frame owner".into())}
                    },
                    0x40c430=>{if prop.vehicle_body.is_none(){return Err("paired bouncing body state absent".into())}},
                    0x40c3d0=>{if prop.car_wreck.is_none(){return Err("wreck callback state absent".into())}},_=>{}
                }
                return Ok(Service::Motion(entity))
            }
            Err(format!("unsupported Prop callback{callback:08x} at slot{}",slot.index()))
        },
        Some(SceneOwner::StaticRow{row})=>{
            static_scene_rows::validate_callback(model)?;
            if matches!(callback,0x41d3a0|0x41d400){stage22_demolition_control::validate_emitter(world,row.index())?;}
            if callback==0x40e010{office_exit_door::validate(world,row.index())?;}
            if callback==0x40b320{stage15_helicopter::validate(world,row.index())?;}
            Ok(Service::Sparse(row.index()))
        },
        Some(SceneOwner::CanonicalRow{row})=>{
            crate::game::shared_scene_driver::validate_world_slot(world,row.index())?;Ok(Service::Canonical(row.index()))
        },
        Some(SceneOwner::CryoRow{row})=>{
            if !matches!(callback,0x41db70|0x41dbb0|0x40cfe0){return Err(format!("unsupported live cryo callback{callback:08x}"))}
            Ok(Service::Cryo(row.index()))
        },
        Some(SceneOwner::Stage41Object{..})=>{
            if callback!=0x407430{return Err(format!("unsupported subway callback{callback:08x}"))}
            Ok(Service::Subway(slot.index()))
        },
        Some(SceneOwner::Stage21Object{object})=>{
            crate::stage21_object_host::validate_world_slot(world,object)?;Ok(Service::Stage21(object))
        },
        Some(SceneOwner::ExtractedRail{..})=>Err(format!("live rail callback{callback:08x} has no joined static row-state service")),
        Some(SceneOwner::PropFollowing(_))=>Err(format!("following callback{callback:08x} lacks single-row service")),
        None=>Err(format!("live callback{callback:08x} at unclaimed scene slot{}",slot.index())),
        _=>Err("static callback has unjoined stage owner".into()),
    }
}
///Read-only capability admission. Failure preserves the old whole scheduled
///path; callers must not execute a partial new walk followed by old batches.
pub(crate) fn coverage(world:&World)->Result<(),String>{
    let index=world.get_resource::<SceneUpdateOrder>().ok_or("scene order resource absent")?;
    let stage=world.get_resource::<StageBlueprint>().ok_or("scene stage absent")?;
    if index.stage()!=&stage.stage_id{return Err("scene index belongs to another stage".into())}
    //A static callback walk has no sequence-controller prerequisite. Every
    //live model still requires its real row/Prop owner in select().
    if let Some(rows)=world.get_resource::<static_scene_rows::StaticSceneRows>(){rows.validate(index)?;}
    for i in 0..index.len(){select(world,index.slot(i)?).map_err(|e|format!("source slot{i}: {e}"))?;}
    Ok(())
}
fn run_prop(world:&mut World,entity:Entity,gate:bool)->Result<(),String>{
    let camera=world.resource::<CameraHeading>().pose();
    world.resource_scope(|world,mut collision:Mut<WorldCollision>|world.resource_scope(|world,mut effects:Mut<WorldEffects>|
    world.resource_scope(|world,mut combat:Mut<CombatDirector>|world.resource_scope(|world,mut sounds:Mut<SoundCueQueue>|
    world.resource_scope(|world,mut run:Mut<StageRun>|{
        let mut prop=world.get_mut::<Prop>(entity).ok_or("static actual Prop disappeared")?;
        if gate{prop_update_service::gate(&mut prop,&mut sounds,&mut effects,&mut combat)}
        else{prop_update_service::motion(&mut prop,&mut collision,&mut effects,&mut combat,&mut sounds,&mut run,camera)}
    })))))
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct DispatchObservation{pub slot:usize,pub model:i32,pub callback:Option<u32>}
fn dispatch(world:&mut World,index:usize,trace:Option<&mut Vec<DispatchObservation>>)->Result<bool,String>{
    let slot=world.resource::<SceneUpdateOrder>().slot(index)?;
    let(_,model)=owner_model(world,slot)?;let service=select(world,slot)?;
    if let Some(trace)=trace{trace.push(DispatchObservation{slot:index,model,callback:callback_address(model)?});}
    match service{
        Service::Skip=>return Ok(false),Service::Empty=>{},Service::Gate(e)=>run_prop(world,e,true)?,Service::Motion(e)=>run_prop(world,e,false)?,
        Service::Traffic(e)=>crate::traffic_motion::advance_world_entity(world,e)?,
        Service::Canonical(slot)=>crate::game::shared_scene_driver::advance_world_slot(world,slot)?,
        Service::Cryo(slot)=>crate::cryo_chamber_host::advance_world_slot(world,slot)?,
        Service::Sparse(slot)=>static_scene_rows::advance_world_slot(world,slot)?,
        Service::Subway(slot)=>crate::stage41_host::advance_world_slot(world,slot)?,
        Service::Stage21(slot)=>crate::stage21_object_host::advance_world_slot(world,slot)?,
        Service::Street(slot)=>street_scene_callbacks::advance_world_slot(world,slot)?,
    }Ok(true)
}
///One live slot. Reload model/owner after all preceding synchronous work.
pub(crate) fn advance_world_slot(world:&mut World,index:usize)->Result<(),String>{dispatch(world,index,None).map(|_|())}
struct WorldHost<'a,'b>{world:&'a mut World,trace:Option<&'b mut Vec<DispatchObservation>>}
impl fighting_force_pc_core::pc_static_scene_walk::StaticSceneHost for WorldHost<'_,'_>{
    fn live_count(&self)->Result<usize,String>{Ok(self.world.resource::<SceneUpdateOrder>().len())}
    fn dispatch(&mut self,slot:usize)->Result<bool,String>{dispatch(self.world,slot,self.trace.as_deref_mut())}
}
fn advance_inner(world:&mut World,trace:Option<&mut Vec<DispatchObservation>>)->Result<(),String>{
    coverage(world)?;
    //Compatibility wrapper for the existing scoped sequence tests. Its43B770
    //controller boundary is distinct from the43B000 callback-only entry below.
    let sequence=world.contains_resource::<crate::scripted_object_runtime::SequenceObjects>();
    if sequence{
        crate::scripted_object_runtime::begin_ordered_frame(world)?;
    }
    let result=advance_callbacks_inner(world,trace);
    if sequence{crate::scripted_object_runtime::finish_ordered_frame(world);}
    result
}
///43B194..43B1CA ONLY. Caller already owns43B770, feedback/actor-late
///prefix and later effect/item phases. This entry never advances a timer.
pub(crate) fn advance_callbacks(world:&mut World)->Result<(),String>{advance_callbacks_inner(world,None)}
fn advance_callbacks_inner(world:&mut World,trace:Option<&mut Vec<DispatchObservation>>)->Result<(),String>{
    coverage(world)?;
    fighting_force_pc_core::pc_static_scene_walk::advance(&mut WorldHost{world,trace}).map(|_|())
}
///No production schedule uses this yet. Source count/model are re-read at
///their original boundaries. Errors keep priorwork and never run old fallback.
pub(crate) fn advance(world:&mut World)->Result<(),String>{advance_inner(world,None)}


