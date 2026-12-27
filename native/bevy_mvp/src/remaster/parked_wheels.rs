//! Actual following5D wheel/scorch scene row of a parked car.
//! No body phase, motion clock or inferred visibility owns this state.
use super::*;
use fighting_force_pc_core::pc_scene_static_initializer::{SourceSceneObject,ObjectOrientation};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct ParkedWheelAssembly{pub model:i32,pub position:[i32;3],pub orientation:ObjectOrientation}
impl ParkedWheelAssembly{
    pub(crate) fn from_source(row:&SourceSceneObject)->Result<Self,String>{
        if row.model_id!=0x5d{return Err("parked following initializer is not CAR1WHLS".into())}
        Ok(Self{model:row.model_id,position:[row.position.x,row.position.y,row.position.z],orientation:row.orientation})
    }
}
#[path="parked_wheel_visual.rs"]pub(crate) mod visual;


