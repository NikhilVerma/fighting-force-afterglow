//! Non-player desired heading (source actor+3E), separate from actual facing.
//! Allocation42CAB0 clears it;409210 writes the unmasked side-derived index.
//! Actual heading remains EnemyBrain/BikeKinematics. No new turn consumer is
//! invented: the recovered409210 write is retained as meaningful intent state.
use bevy::prelude::Component;
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ActorTurnIntent {
    desired_heading: i16,
}
impl ActorTurnIntent {
    pub(crate) fn desired_heading(&self) -> i16 {
        self.desired_heading
    }
    pub(crate) fn set_desired_heading(&mut self, value: i16) {
        self.desired_heading = value;
    }
}
