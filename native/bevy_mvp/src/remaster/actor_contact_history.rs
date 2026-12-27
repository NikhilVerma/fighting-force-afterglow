//! One per-action contact history shared by actor hits and map contacts.
//! PC actor+52; accepted437A60 and controller ADT0800 clear the same owner.
use bevy::prelude::Component;
#[derive(Component,Clone,Copy,Debug,Default,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ActorContactHistory {bits:u16}
impl ActorContactHistory {
    pub(crate) fn has_hit(&self,slot:u8)->bool{slot<8&&self.bits&(1u16<<slot)!=0}
    pub(crate) fn record_hit(&mut self,slot:u8){assert!(slot<8,"source actor contact slot outside0..7");self.bits|=1u16<<slot;}
    pub(crate) fn attack_object_contacted(&self)->bool{self.bits&0x8000!=0}
    pub(crate) fn mark_attack_object_contact(&mut self){self.bits|=0x8000;}
    pub(crate) fn motion_object_contacted(&self)->bool{self.bits&0x4000!=0}
    pub(crate) fn mark_motion_object_contact(&mut self){self.bits|=0x4000;}
    pub(crate) fn clear(&mut self){self.bits=0;}
    ///437A60 entry guard, evaluated BEFORE any selection side effects.
    pub(crate) fn selection_accepted(current_action:i32,next_frame:i32)->bool{current_action!=0x119||next_frame == -1}
    pub(crate) fn clear_on_selection(&mut self,accepted:bool){if accepted{self.clear();}}
    ///Layout/probe boundary only. This reference is the ACTUAL component word;
    ///never copy it into a second actor runtime or restore a stale snapshot.
    pub(crate) fn source_word_mut(&mut self)->&mut u16{&mut self.bits}
    pub(crate) fn source_word(&self)->u16{self.bits}
    pub(crate) fn from_source_word(bits:u16)->Self{Self{bits}}
}
