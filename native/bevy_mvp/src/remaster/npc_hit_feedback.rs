//! Per-NPC last-victim feedback, separate from AI target selection.
//! PC +74/+76 are written by43C380/438DE0; no NPC decay has been found.
use bevy::prelude::Component;
use super::ActorSlot;
#[derive(Component,Clone,Copy,Debug,Default,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NpcHitFeedback {
    #[serde(deserialize_with="required_checkpoint_option")]
    pub last_victim:Option<ActorSlot>,
    pub remaining:u8,
}
impl NpcHitFeedback {
    pub(super) fn record_damage(&mut self,victim:ActorSlot){self.last_victim=Some(victim);}
    pub(super) fn record_contact(&mut self,victim:ActorSlot){self.last_victim=Some(victim);self.remaining=0x3c;}
}

fn required_checkpoint_option<'de,D:serde::Deserializer<'de>,T:serde::Deserialize<'de>>(d:D)->Result<Option<T>,D::Error>{<Option<T> as serde::Deserialize>::deserialize(d)}
