//! Proven actor+9C bit8 state from435060. The normal visual consumer is still
//! unknown; storing this does not claim that swing trails are implemented.
use bevy::prelude::Component;
#[derive(Component,Clone,Copy,Debug,Default,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ActorSwingMarker{
    ///Allocation clears it;435060 sets it before close planning. No normal
    ///action-change/per-frame clear has been established from the executable.
    pub double_swing_requested:bool,
}
