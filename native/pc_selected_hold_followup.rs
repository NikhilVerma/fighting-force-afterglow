//!44E970 selected held successors. World services execute these immediately;
//!there is no stored action queue, transform mirror or animation cursor here.
use crate::pc_player_hold_choice::{Operation as Choice, Participant};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Choice(Choice),
    SetRepeats(i16),
    CaptureCarryOffset,
    PlaceCarriedVictim,
    ClearVictimCarryMode,
}
use Choice::*;
use Op::*;
use Participant::*;
#[derive(Clone, Copy, Debug)]
pub struct State {
    pub action: u16,
    pub exhausted: bool,
    pub linked: bool,
    pub victim_alive: bool,
    pub punch: bool,
    pub kick: bool,
    pub repeats: i16,
}
pub fn advance(s: State) -> Result<Option<Vec<Op>>, String> {
    let mut o = Vec::new();
    if s.action == 0xa9 {
        if !s.linked {
            return Err("source carried-loop callback requires its live victim".into());
        }
        o.push(PlaceCarriedVictim);
        if s.punch {
            o.extend([
                Choice(ResetInputs),
                Choice(Select(Holder, 0xb2)),
                Choice(ClearHolderLink),
                Choice(Select(Victim, 0xb8)),
                Choice(ClearVictimLink),
                Choice(CreditVictimToHolder),
            ]);
        } else if s.kick {
            o.extend([
                Choice(ResetInputs),
                Choice(Select(Holder, 0xb3)),
                Choice(ClearHolderLink),
                Choice(Select(Victim, 0xbd)),
                Choice(ClearVictimLink),
                Choice(CreditVictimToHolder),
            ]);
        } else if s.exhausted {
            o.extend([Choice(Select(Holder, 0xa9)), Choice(Select(Victim, 0x4d))]);
        }
        return Ok(Some(o));
    }
    if !matches!(s.action, 0xa7 | 0xa8 | 0xe..=0x11) {
        return Ok(None);
    }
    if !s.exhausted {
        return Ok(Some(o));
    }
    match s.action {
        0xa7 => {
            if !s.linked {
                return Err("source lift completion requires its live victim".into());
            }
            o.extend([
                Choice(Select(Victim, 0x4d)),
                Choice(Select(Holder, 0xa9)),
                CaptureCarryOffset,
            ]);
        }
        0xa8 => o.push(Choice(Select(Holder, 0xe))),
        0xe => {
            if s.punch && s.linked && s.victim_alive {
                o.extend([Choice(ResetInputs), Choice(Select(Holder, 0xf))]);
            } else {
                o.push(Choice(Select(Holder, 0x10)));
            }
        }
        0xf => {
            if s.punch && s.linked && s.victim_alive {
                let n = s.repeats.wrapping_add(1);
                o.push(SetRepeats(n));
                if n < 2 {
                    o.extend([Choice(ResetInputs), Choice(Select(Holder, 0xe))]);
                } else {
                    o.push(Choice(Select(Holder, 0x11)));
                }
            } else {
                o.push(Choice(Select(Holder, 0x11)));
            }
        }
        0x10 | 0x11 => {
            if s.linked {
                o.extend([
                    Choice(ClearVictimLink),
                    ClearVictimCarryMode,
                    Choice(Select(Victim, 0x45)),
                ]);
            }
            o.extend([Choice(ClearHolderLink), Choice(Select(Holder, 0x45))]);
        }
        _ => unreachable!(),
    }
    Ok(Some(o))
}
