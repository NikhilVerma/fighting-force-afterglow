//! PC `00c6bea0` state writes at the Stage 11 update boundary.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SharedEffectState(pub i32);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stage11EffectWrite {
    /// `0043c971`, broken metal box callback `0043c860`.
    MetalBoxBreak,
    /// `0043cfb6`, final car break callback `0043ceb0`.
    CarFinalBreak,
    /// `0043db97`, final vehicle break callback `0043daa0`.
    VehicleFinalBreak,
    /// `0043d8c0`, jeep destruction callback after a projectile map hit.
    JeepFinalBreak,
    /// `0043e1be`, Stage 11 gate callback with negative hit counter.
    GateNegativeCounterBreak,
    /// `00441439`, `00440d40` completion score award.
    CompletionAward,
    /// `004414e1`, `00440d40` exit predicate succeeds.
    CompletionExit,
}

impl Stage11EffectWrite {
    pub const fn value(self) -> i32 {
        match self {
            Self::CarFinalBreak | Self::VehicleFinalBreak | Self::JeepFinalBreak
            | Self::GateNegativeCounterBreak => 8,
            Self::MetalBoxBreak | Self::CompletionAward | Self::CompletionExit => 4,
        }
    }
}

impl SharedEffectState {
    /// `0043b000` entry, x86 `0043b000..0043b00e`.
    pub fn begin_actor_pass(&mut self) {
        if self.0 > 0 {
            self.0 -= 1;
        }
    }

    /// Apply one source-identified write after all earlier frame events.
    pub fn apply(&mut self, site: Stage11EffectWrite) {
        self.0 = site.value();
    }
}
