//! One ordered43B000 traversal for canonical SequenceObjects-owned callbacks.
//! Other owners (Props/dynamic vehicle bodies) are NOT mirrored into this pool.
use super::*;
use crate::scripted_object_runtime::{self,SequenceObjects,SharedSceneMotion};

/// Invoked by the existing runtime entry when its canonical pool declares
/// shared motion ownership. Cross-owner global ordering remains separate.
/// Reload the live row count/model each turn. A callback may wake a later child
/// and that child must run in this same traversal, not a next-frame batch.
pub(crate) fn advance(world:&mut World)->Result<(),String>{
    if !world.contains_resource::<SequenceObjects>(){return Ok(())}
    scripted_object_runtime::begin_ordered_frame(world)?;
    let mut slot=0;
    loop{
        let Some((before,shared))=world.resource::<SequenceObjects>().ordered_row(slot)
            .map(|row|(*row,world.resource::<SequenceObjects>().shared_motion_row(slot).is_some()))else{break};
        let model=before.model_id;
        //Static43B000 has NO generic-item fallback for a null callback.
        if fighting_force_pc_core::pc_item_update_registry::callback_address(model)?.is_none(){slot+=1;continue;}
        let kind=SharedSceneMotion::for_model(model)?.filter(|_|shared);
        let legacy=scripted_object_runtime::legacy_motion_slot(world,slot);
        let cryo=matches!(fighting_force_pc_core::pc_item_update_registry::callback_address(model)?,Some(0x41db70|0x41dbb0|0x40cfe0));
        let owner=match kind{Some(SharedSceneMotion::MovingHazard)=>Some("hazard"),Some(SharedSceneMotion::CafeTable)=>Some("table"),
            Some(SharedSceneMotion::Sway)=>Some("sway"),Some(SharedSceneMotion::SceneBottle)=>Some("bottle"),Some(SharedSceneMotion::BackgroundHelicopter)=>Some("background_helicopter"),Some(SharedSceneMotion::Fountain|SharedSceneMotion::DepartingTruck|SharedSceneMotion::TrainingCar)=>Some("street"),None if legacy=>Some("legacy"),None if cryo=>Some("cryo"),_=>None};
        let result=if owner.is_some(){advance_world_slot(world,slot)}else{Ok(())}; //Outside this scoped canonical driver.

        let after=world.resource::<SequenceObjects>().ordered_row(slot).copied();
        if let Some(owner)=owner&& (after!=Some(before)||result.is_err()){
            let tick=world.resource::<StageRun>().ticks+1;
            if let Some(mut telemetry)=world.get_resource_mut::<Telemetry>(){
                telemetry.record_event(tick,"scene_callback",&format!("slot={slot} owner={owner} before={before:?} after={after:?} error={:?}",result.as_ref().err()));
            }
        }
        if let Err(error)=result{scripted_object_runtime::finish_ordered_frame(world);return Err(error)}
        slot+=1;
    }
    scripted_object_runtime::finish_ordered_frame(world);
    Ok(())
}
pub(crate) fn validate_world_slot(world:&World,slot:usize)->Result<(),String>{
    let objects=world.get_resource::<SequenceObjects>().ok_or("canonical scene pool absent")?;
    let row=objects.ordered_row(slot).ok_or("canonical source slot absent")?;
    let Some(callback)=fighting_force_pc_core::pc_item_update_registry::callback_address(row.model_id)?else{return Ok(())};
    if super::background_scene_motion::callback(row.model_id)?.is_some(){return Ok(())}
    if super::street_scene_callbacks::supports(callback){return super::street_scene_callbacks::validate_world_slot(world,slot)}
    if SharedSceneMotion::for_model(row.model_id)?.is_some(){
        if objects.shared_motion_row(slot).is_none(){return Err("source callback has no retained canonical factory capability".into())}return Ok(())
    }
    if scripted_object_runtime::legacy_motion_slot(world,slot){
        //The shared live409210 receiver now performs immediate selection,
        //decode and separation against canonical actors (including bikes).
        //Admission must not retain the historical copied-roster restriction.
        if matches!(callback,0x409750|0x40c6c0|0x406730|0x406980){return Ok(())}
        return Err(format!("legacy slot has unsupported live callback{callback:08x}"))
    }
    if matches!(callback,0x41db70|0x41dbb0|0x40cfe0){
        let cryo=world.get_resource::<crate::cryo_chamber_host::CryoChamberRuntime>().ok_or("cryo runtime absent")?;
        if cryo.owns_scene_slot(slot){return Ok(())}
    }
    Err(format!("unsupported canonical callback{callback:08x}"))
}

///One live canonical callback. Does not begin/end a frame or visit other rows.
///The global caller must invoke the existing frame boundary exactly once.
pub(crate) fn advance_world_slot(world:&mut World,slot:usize)->Result<(),String>{
    let objects=world.get_resource::<SequenceObjects>().ok_or("canonical scene pool absent")?;
    let row=objects.ordered_row(slot).ok_or("canonical scene slot absent")?;
    let callback=fighting_force_pc_core::pc_item_update_registry::callback_address(row.model_id)?;
    if callback.is_none(){return Ok(())}
    if super::background_scene_motion::callback(row.model_id)?.is_some(){return super::background_scene_motion::advance_canonical(world,slot)}
    let kind=SharedSceneMotion::for_model(row.model_id)?;
    if let Some(kind)=kind{
        if objects.shared_motion_row(slot).is_none(){return Err("translated scene callback lacks canonical factory ownership".into())}
        return match kind{
            SharedSceneMotion::Sway=>world.resource_scope(|_,mut objects:Mut<SequenceObjects>|{
                let exe=objects.executable_arc();let row=objects.ordered_rows_mut().get_mut(slot).ok_or("sway canonical slot absent")?;
                prop_update_service::canonical_sway(row,&exe)
            }),
            SharedSceneMotion::MovingHazard=>scene_hazard_motion::advance_world_slot(world,slot),
            SharedSceneMotion::CafeTable=>world.resource_scope(|_,mut objects:Mut<SequenceObjects>|{
                let exe=objects.executable_arc();let row=objects.ordered_rows_mut().get_mut(slot).ok_or("table slot disappeared")?;
                cafe_table_response::advance(row,&exe)
            }),
            SharedSceneMotion::SceneBottle=>advance_bottle(world,slot),
            SharedSceneMotion::BackgroundHelicopter=>background_helicopter::advance_world_slot(world,slot),
            SharedSceneMotion::Fountain|SharedSceneMotion::DepartingTruck|SharedSceneMotion::TrainingCar=>street_scene_callbacks::advance_world_slot(world,slot),
        };
    }
    if scripted_object_runtime::legacy_motion_slot(world,slot){return scripted_object_runtime::advance_legacy_slot(world,slot)}
    if matches!(callback,Some(0x41db70|0x41dbb0|0x40cfe0)){return crate::cryo_chamber_host::advance_world_slot(world,slot)}
    Err(format!("unsupported canonical callback{:08x} at source slot{slot}",callback.unwrap()))
}

fn advance_bottle(world:&mut World,slot:usize)->Result<(),String>{
    world.resource_scope(|world,mut objects:Mut<SequenceObjects>|{
        let exe=objects.executable_arc();
        let collision=world.resource::<WorldCollision>();
        if (0..collision.source_collision_count()).any(|r|collision.linked_scene_slot(r)==Some(slot)){
            return Err("scene bottle has an unexpected own collider; live self-pose query needs a source-proven join".into())
        }
        //This callback has no nested world callback before either probe and no
        //own collider. Other linked objects cannot change during these queries.
        //Snapshot ONLY for this call, after the preceding slot has completed.
        let run=world.resource::<StageRun>();let mut shapes=Vec::new();
        for record in 0..collision.source_collision_count(){
            let prop=collision.object_order_for_record(record).and_then(|order|world.iter_entities()
                .find_map(|entity|entity.get::<Prop>().filter(|p|p.collision_order==order)));
            shapes.push(scene_collision_view::record(objects.ordered_rows_mut(),collision,run,record,prop)?);
        }
        world.resource_scope(|world,mut items:Mut<WorldItems>|world.resource_scope(|world,mut sounds:Mut<SoundCueQueue>|{
            let row=objects.ordered_rows_mut().get_mut(slot).ok_or("bottle slot disappeared")?;
            scene_bottle_motion::advance(row,&exe,|point|{
                let result=fighting_force_pc_core::pc_point_probe::probe_point(&exe,point[0],point[1],&shapes)?;
                if let Some(face)=result.oriented_face{world.resource_mut::<StageRun>().last_object_contact_side=i32::from(face);}
                Ok(result.hit_index.is_some())
            },&mut items,&mut sounds)
        }))
    })
}


