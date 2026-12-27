//! Source51 actor+0x8A contact credit, independent of vitality and animation.
//!42CAB0 clears it; shared physical-object callbacks may award it like any
//!other actual actor. A bike does not need a fabricated Fighter to own credit.
use bevy::prelude::Component;
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BikeContactCredit {
    credit: i16,
}
impl BikeContactCredit {
    pub(crate) fn credit(&self) -> i16 {
        self.credit
    }
    pub(crate) fn credit_mut(&mut self) -> &mut i16 {
        &mut self.credit
    }
}
