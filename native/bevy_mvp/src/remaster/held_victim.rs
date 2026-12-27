//! Held NPC prefix from PC00433780; source slots stay at the adapter boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VictimAction {
    Held,
    CarriedStart,
    CarriedLoop,
    NoFollow,
    Other,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    Held,
    CarriedLoop,
    Escape,
}
impl Selection {
    pub fn source_slot(self) -> u16 {
        match self {
            Self::Held => 0xab,
            Self::CarriedLoop => 0x4d,
            Self::Escape => 0x24,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub linked: bool,
    pub before_recovery_deadline: bool,
    pub remaining: i8,
    pub action: VictimAction,
    pub exhausted: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub remaining: i8,
    pub follow: bool,
    pub select: Option<Selection>,
    pub restart_carried: bool,
}
pub fn advance(input: Input) -> Step {
    let mut step = Step {
        remaining: input.remaining,
        follow: false,
        select: None,
        restart_carried: false,
    };
    if !input.linked {
        return step;
    }
    if !input.before_recovery_deadline {
        step.remaining = step.remaining.wrapping_sub(1);
        if step.remaining < 0 && input.action == VictimAction::Held {
            step.select = Some(Selection::Escape);
            return step;
        }
    }
    step.follow = input.action != VictimAction::NoFollow;
    if input.exhausted {
        match input.action {
            VictimAction::CarriedStart => step.select = Some(Selection::CarriedLoop),
            VictimAction::CarriedLoop => step.restart_carried = true,
            _ => step.select = Some(Selection::Held),
        }
    }
    step
}
///00433e50 runs independently after the held prefix: unlinked GRAB-1 returns
///to the configured idle immediately, without waiting for animation exhaustion.
pub fn return_to_idle(action: VictimAction, linked: bool) -> bool {
    action == VictimAction::Held && !linked
}
///0042d970 remaps Officer's escape selection, sharing the FREE1 asset name.
pub fn escape_slot(actor_type: i16) -> u16 {
    if actor_type == 12 { 0x31 } else { 0x24 }
}
