//!Shared391C0 selector over actual physical map records, including scene-only
//!targets. Scanning ends at one selected callback; no callback is queued.
use super::*;
use fighting_force_pc_core::{pc_attack_object_scan::{self,AttackRecord,Contact},pc_scene_static_initializer::SourceSceneObject};
pub(super) fn scan<'a>(point:[i32;3],history:&mut ActorContactHistory,collision:&WorldCollision,run:&StageRun,
    rows:&[SourceSceneObject],props:impl Iterator<Item=&'a Prop>)->Result<Option<Contact>,String>{
    //Source391C0 rejects8000 BEFORE count/record/linkedpose reads. In
    //particular an alreadycontacted actor must not validate unrelatedowners.
    if history.attack_object_contacted(){return Ok(None)}
    let props=props.collect::<Vec<_>>();
    for index in 0..collision.source_collision_count(){
        let order=collision.object_order_for_record(index);
        let prop=order.and_then(|o|props.iter().copied().find(|p|p.collision_order==o));
        let mut shape=collision.runtime_record(index,run.exit_barrier_open(),run.section==StageSection::GateOpened,prop.map(|p|p.collision_code))?;
        if !(shape.collision_gate>2||shape.collision_gate==1){continue}
        let hits=if let Some(prop)=prop{(prop.health-1)as i16}else if order.is_some(){collision.unrepresented_object_counter(index)?}
            else{collision.map_counter(index).ok_or("melee source map counter missing")?};
        if hits<0{continue}
        let target=collision.callback_target(index);
        if target.is_none(){continue}
        if order.is_some(){shape=scene_collision_view::record(rows,collision,run,index,prop)?;}
        else if let fighting_force_pc_core::pc_collision::RuntimeGeometry::OrientedRectangle{center_x,center_z,heading_u16,..}=&mut shape.geometry{
            if let Some(row)=collision.linked_scene_slot(index).and_then(|slot|rows.get(slot)){
                *center_x=row.position.x>>16;*center_z=row.position.z>>16;*heading_u16=row.orientation.yaw;
            }else if let Some(p)=target.and_then(|t|props.iter().copied().find(|p|t.matches_prop(p))){
                *center_x=p.source_position.x>>16;*center_z=p.source_position.z>>16;*heading_u16=p.source_heading as u16;
            }else{return Err("eligible melee MPD collider lacks its actual linkedpose owner".into())}
        }
        let record=AttackRecord{geometry:shape.geometry,collision_code:shape.collision_gate,hits_minus_one:hits,callback_index:0,
            has_object:true,object_index:order};
        //Do not resolve laterlinkedposes/counters after an earlier contact.
        //The checked kernel operates on one live record; preserve globalindex.
        if let Some(mut hit)=pc_attack_object_scan::scan(collision.executable(),&[record],Some(point),history.source_word_mut())?{
            hit.record_index=index;return Ok(Some(hit));
        }
    }
    Ok(None)
}

