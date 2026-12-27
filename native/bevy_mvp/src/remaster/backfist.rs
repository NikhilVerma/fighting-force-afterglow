//! Rear-strike selection recovered from PC 0044ff1f..0044ff69.
//! Call after normalizing the current action and consuming earlier input actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackfistPhase {
    First,
    FollowThrough,
}
impl BackfistPhase {
    pub fn source_slot(self) -> u16 {
        match self {
            Self::First => 0x18,
            Self::FollowThrough => 0x19,
        }
    }
    pub fn clip(self) -> &'static str {
        match self {
            Self::First => "BFIST1",
            Self::FollowThrough => "BFIST2",
        }
    }
    pub fn reverses_on_completion(self) -> bool {
        self == Self::FollowThrough
    }
}
/// A successful choice clears all six buffered action counters before selection.
pub fn select(normalized_action: u16, events: u16, buffered: bool) -> Option<BackfistPhase> {
    if !buffered {
        return None;
    }
    match normalized_action {
        0x45 => Some(BackfistPhase::First),
        0x18 if events & 0x200 != 0 => Some(BackfistPhase::FollowThrough),
        _ => None,
    }
}
