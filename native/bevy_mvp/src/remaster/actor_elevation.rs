//! Canonical source WORLD Y. This is independent of ADT local root offsets.
use bevy::prelude::Component;
#[derive(Component,Clone,Copy,Debug,Default,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ActorElevation{source_fixed:i32}
impl ActorElevation{
    pub(crate) fn from_source_fixed(source_fixed:i32)->Self{Self{source_fixed}}
    pub(crate) fn source_fixed(&self)->i32{self.source_fixed}
    pub(crate) fn set_source_fixed(&mut self,value:i32){self.source_fixed=value;}
    pub(crate) fn source_fixed_mut(&mut self)->&mut i32{&mut self.source_fixed}
    ///PC Y grows downward; native world units are256 source units each.
    pub(crate) fn world_y(&self)->f32{-(f64::from(self.source_fixed)/(65536.0*256.0)) as f32}
}
