//! Live linked-object pose projection shared by391C0 and37480 scene hosts.
use super::*;
use fighting_force_pc_core::{pc_collision::{RuntimeShape,RuntimeGeometry},pc_scene_static_initializer::SourceSceneObject};
pub(super) fn record(rows:&[SourceSceneObject],collision:&WorldCollision,run:&StageRun,index:usize,prop:Option<&Prop>)->Result<RuntimeShape,String>{
    let mut shape=collision.runtime_record(index,run.exit_barrier_open(),run.section==StageSection::GateOpened,prop.map(|p|p.collision_code))?;
    if let RuntimeGeometry::OrientedRectangle{center_x,center_z,heading_u16,..}=&mut shape.geometry{
        if let Some(prop)=prop{*center_x=prop.source_position.x>>16;*center_z=prop.source_position.z>>16;*heading_u16=prop.source_heading as u16;}
        else if let Some(row)=collision.linked_scene_slot(index).and_then(|slot|rows.get(slot)){
            *center_x=row.position.x>>16;*center_z=row.position.z>>16;*heading_u16=row.orientation.yaw;
        }else if collision.callback_target(index).is_some(){return Err("live oriented collider lacks its actual linked pose owner".into())}
    }
    Ok(shape)
}
