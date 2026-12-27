//! Hawk's linked hold actions in PC 0044e970. No actor memory layout escapes here.
#[derive(Clone, Copy, Debug, Default)]
pub struct HoldInput {
    pub front: bool,
    pub rear: bool,
    pub release_or_throw: bool,
    pub jump: bool,
    pub punch: bool,
    pub kick: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldAction {
    RearRelease,
    Headbutt,
    ForwardThrow,
    OverheadThrow,
    Punch,
    Knee,
}
pub fn select_hawk(input: HoldInput) -> Option<HoldAction> {
    if input.rear {
        Some(HoldAction::RearRelease)
    } else if input.release_or_throw {
        Some(if input.front {
            HoldAction::ForwardThrow
        } else {
            HoldAction::Headbutt
        })
    } else if input.jump {
        Some(HoldAction::OverheadThrow)
    } else if input.punch {
        Some(HoldAction::Punch)
    } else if input.kick {
        Some(HoldAction::Knee)
    } else {
        None
    }
}
impl HoldAction {
    /// Original animation requests, player first in tuple; the source may issue
    /// the target's request first. A missing target request retains its action.
    pub fn slots(self) -> (u16, Option<u16>) {
        match self {
            Self::RearRelease => (0x45, Some(0x45)),
            Self::Headbutt => (0x22, Some(0xab)),
            Self::ForwardThrow => (0xb3, Some(0xbb)),
            Self::OverheadThrow => (0xb1, Some(0xb4)),
            Self::Punch => (0x0a, None),
            Self::Knee => (0x28, None),
        }
    }
    pub fn keeps_link(self) -> bool {
        matches!(self, Self::Punch | Self::Knee)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldStrike {
    Windup,
    Hit,
    Repeat,
    Recover,
    Knee,
}
impl HeldStrike {
    pub fn from_clip(clip: &str) -> Option<Self> {
        match clip {
            "PUNCH4A" => Some(Self::Windup), "PUNCH4B" => Some(Self::Hit),
            "PUNCH4C" => Some(Self::Repeat), "PUNCH4D" => Some(Self::Recover),
            "KNEE1" => Some(Self::Knee), _ => None,
        }
    }
    pub fn source_slot(self) -> u16 {
        match self {
            Self::Windup => 0x0a,
            Self::Hit => 0x0b,
            Self::Repeat => 0x0c,
            Self::Recover => 0x0d,
            Self::Knee => 0x28,
        }
    }
    pub fn clip(self) -> &'static str {
        match self {
            Self::Windup => "PUNCH4A",
            Self::Hit => "PUNCH4B",
            Self::Repeat => "PUNCH4C",
            Self::Recover => "PUNCH4D",
            Self::Knee => "KNEE1",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterStrike {
    Stand,
    Hold,
    Strike(HeldStrike),
    HeadbuttRelease,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Completion {
    pub next: AfterStrike,
    pub completed_repeats: i16,
    pub reset_inputs: bool,
}
pub fn complete(
    phase: HeldStrike,
    linked: bool,
    punch_buffered: bool,
    completed_repeats: i16,
) -> Completion {
    if !linked {
        return Completion {
            next: AfterStrike::Stand,
            completed_repeats,
            reset_inputs: false,
        };
    }
    let mut result = Completion {
        next: AfterStrike::Hold,
        completed_repeats,
        reset_inputs: false,
    };
    result.next = match phase {
        HeldStrike::Windup => AfterStrike::Strike(HeldStrike::Hit),
        HeldStrike::Hit if punch_buffered => {
            result.reset_inputs = true;
            AfterStrike::Strike(HeldStrike::Repeat)
        }
        HeldStrike::Hit => AfterStrike::Strike(HeldStrike::Recover),
        HeldStrike::Repeat => {
            result.completed_repeats = result.completed_repeats.wrapping_add(1);
            if result.completed_repeats > 2 {
                AfterStrike::HeadbuttRelease
            } else {
                AfterStrike::Strike(HeldStrike::Hit)
            }
        }
        HeldStrike::Recover | HeldStrike::Knee => AfterStrike::Hold,
    };
    result
}
