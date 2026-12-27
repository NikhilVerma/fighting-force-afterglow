//!Raw player actor+50 word.44E9ED decrements a nonzero word before life;
//!40F7F0 requires exactly zero. This is not actor+62 contact history.
use bevy::prelude::Component;
#[derive(Component,Clone,Copy,Debug,Default,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(transparent)]
pub(crate) struct PlayerContactGrace {remaining:u16}
impl PlayerContactGrace {
    pub(crate) fn from_remaining(remaining:u16)->Self{Self{remaining}}
    pub(crate) fn remaining(&self)->u16{self.remaining}
    pub(crate) fn is_active(&self)->bool{self.remaining!=0}
    pub(crate) fn advance_callback_prefix(&mut self){if self.is_active(){self.remaining=self.remaining.wrapping_sub(1);}}
}

