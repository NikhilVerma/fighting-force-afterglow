//!Allocation-zero profile fields touched by42C560 even for the passive51
//!controller. These are not a second movement/action clock.
use bevy::prelude::Component;
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BikeProfileState {
    pub selector: i32,
    pub sequence_cursor: i32,
}
