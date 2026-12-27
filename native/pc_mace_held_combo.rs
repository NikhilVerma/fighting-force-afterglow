//!44E970's SLAP1A..E completions,451406..45152F. No animation clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Select(u16),
    ResetInputs,
    SetRepeats(i16),
    ClearVictimLink,
    ClearHolderLink,
}
pub fn completion(action: u16, linked: bool, punch: bool, repeats: i16) -> Result<Vec<Op>, String> {
    use Op::*;
    Ok(match action {
        0x13 => vec![Select(if linked { 0x14 } else { 0x45 })],
        0x14 => {
            if !linked {
                vec![Select(0x45)]
            } else if punch {
                vec![Select(0x15), ResetInputs]
            } else {
                vec![Select(0x16)]
            }
        }
        0x15 => {
            if !linked {
                vec![Select(0x45)]
            } else if !punch {
                vec![Select(0x17)]
            } else {
                let next = repeats.wrapping_add(1);
                let mut ops = vec![SetRepeats(next)];
                if next < 2 {
                    ops.extend([Select(0x14), ResetInputs])
                } else {
                    ops.extend([Select(0x17), ClearVictimLink, ClearHolderLink, ResetInputs])
                }
                ops
            }
        }
        0x16 | 0x17 => vec![Select(if linked { 0x4a } else { 0x45 })],
        _ => return Err("not a Mace held-combo completion".into()),
    })
}
