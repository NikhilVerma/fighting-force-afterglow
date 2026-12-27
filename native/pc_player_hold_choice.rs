//!44E970 Holding4A caller choices,450D04..45119C. No actor memory/state copies.
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    pub front: bool,
    pub rear: bool,
    pub release: bool,
    pub jump: bool,
    pub punch: bool,
    pub kick: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Participant {
    Holder,
    Victim,
}
///Immediate operations in source order. The live owner must preserve these
///writes even when37A60 rejects a protected victim's requested action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    ResetInputs,
    Select(Participant, u16),
    ClearHolderLink,
    ClearVictimLink,
    CreditVictimToHolder,
    ResetRepeats,
    RememberVictimWithNoCooldown,
    CarryVictim,
    AcrobaticHolderPlacement,
    VictimRecoveryAfter(i32),
}
use Operation::*;
use Participant::*;
pub fn holding(kind: i16, input: Input, linked: bool) -> Result<Vec<Operation>, String> {
    if !(0..=3).contains(&kind) {
        return Err("holding requires actual selectable fighter kind0..3".into());
    }
    if !linked {
        return Ok(vec![Select(Holder, 0x45)]);
    }
    if input.rear {
        return Ok(vec![
            Select(Holder, 0x45),
            ClearVictimLink,
            Select(Victim, 0x45),
            ClearHolderLink,
        ]);
    }
    let mut o = Vec::new();
    if input.release {
        o.push(ResetInputs);
        match kind {
            0 if !input.front => o.extend([
                Select(Victim, 0xab),
                Select(Holder, 0x22),
                ClearHolderLink,
                ClearVictimLink,
                VictimRecoveryAfter(15),
            ]),
            0 => o.extend([
                Select(Victim, 0xbb),
                Select(Holder, 0xb3),
                ClearVictimLink,
                CreditVictimToHolder,
                ClearHolderLink,
            ]),
            1 => o.extend([
                Select(Victim, if input.front { 0xbc } else { 0xba }),
                Select(Holder, if input.front { 0xb3 } else { 0xb2 }),
                ClearVictimLink,
                CreditVictimToHolder,
                ClearHolderLink,
            ]),
            2 => o.extend([CarryVictim, Select(Victim, 0xac), Select(Holder, 0xa7)]),
            3 => o.extend([
                Select(Victim, if input.front { 0x8e } else { 0xb9 }),
                Select(Holder, if input.front { 0xb3 } else { 0xb2 }),
                ClearVictimLink,
                CreditVictimToHolder,
                ClearHolderLink,
            ]),
            _ => unreachable!(),
        }
    } else if input.jump {
        o.extend([
            ResetInputs,
            ClearHolderLink,
            Select(Victim, [0xb4, 0xb6, 0xb5, 0xb7][kind as usize]),
        ]);
        if kind == 3 {
            o.push(RememberVictimWithNoCooldown)
        }
        o.extend([Select(Holder, 0xb1), ClearVictimLink, CreditVictimToHolder]);
    } else if input.punch {
        o.extend([ResetInputs, ResetRepeats]);
        match kind {
            0 => o.push(Select(Holder, 0xa)),
            1 => o.push(Select(Holder, 0x13)),
            2 => o.extend([
                Select(Victim, 0x8d),
                Select(Holder, 3),
                CreditVictimToHolder,
                ClearVictimLink,
                ClearHolderLink,
                RememberVictimWithNoCooldown,
            ]),
            3 => o.extend([
                Select(Victim, 0xae),
                Select(Holder, 0xa8),
                AcrobaticHolderPlacement,
            ]),
            _ => unreachable!(),
        }
    } else if input.kick {
        o.push(ResetInputs);
        match kind {
            0 => o.push(Select(Holder, 0x28)),
            1 | 3 => o.extend([
                Select(Victim, 0x8c),
                Select(Holder, 0x29),
                ClearVictimLink,
                CreditVictimToHolder,
                ClearHolderLink,
            ]),
            2 => o.extend([
                Select(Victim, 0x8e),
                Select(Holder, 4),
                ClearVictimLink,
                CreditVictimToHolder,
                ClearHolderLink,
            ]),
            _ => unreachable!(),
        }
    }
    Ok(o)
}

///Successor family, not an assertion that a native world service exists yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Continuation {
    Holding,
    OneShot,
    HawkHeldPunch,
    HawkKnee,
    MaceSlap,
    SmasherCarry,
    AlanaAcrobatic,
}
impl Continuation {
    pub fn holder_actions(self) -> &'static [u16] {
        match self {
            Self::Holding => &[0x4a],
            Self::OneShot => &[0x45],
            Self::HawkHeldPunch => &[0xa, 0xb, 0xc, 0xd, 0x22, 0x4a, 0x45],
            Self::HawkKnee => &[0x28, 0x4a, 0x45],
            Self::MaceSlap => &[0x13, 0x14, 0x15, 0x16, 0x17, 0x4a, 0x45],
            Self::SmasherCarry => &[0xa7, 0xa9, 0xb2, 0xb3, 0x45],
            Self::AlanaAcrobatic => &[0xa8, 0xe, 0xf, 0x10, 0x11, 0x45],
        }
    }
}
pub fn continuation(operations: &[Operation]) -> Continuation {
    let action = operations.iter().rev().find_map(|o| {
        if let Select(Holder, a) = o {
            Some(*a)
        } else {
            None
        }
    });
    match action {
        None => Continuation::Holding,
        Some(0xa) => Continuation::HawkHeldPunch,
        Some(0x28) => Continuation::HawkKnee,
        Some(0x13) => Continuation::MaceSlap,
        Some(0xa7) => Continuation::SmasherCarry,
        Some(0xa8) => Continuation::AlanaAcrobatic,
        _ => Continuation::OneShot,
    }
}
