//! PC 0042a180 paired-grab guards and 00434dc0/00434fb0/00434f40 callbacks.
//! Angles are signed full-turn errors; distance is integral PC world units.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrabCandidate {
    pub holder_angle_error: i16,
    pub victim_angle_error: i16,
    pub distance: i32,
    pub victim_health: i32,
    pub victim_held: bool,
    pub victim_action: i32,
}

pub fn eligible(input: GrabCandidate) -> bool {
    (-0x1000..=0x1000).contains(&input.holder_angle_error)
        && (-0x1000..=0x1000).contains(&input.victim_angle_error)
        && input.distance < 0x101
        && input.victim_health != 0
        && !input.victim_held
        && matches!(input.victim_action, 0x45 | 0x52 | 0x67 | 0x71 | 0x6c)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrabStyle {
    Ordinary,
    Female,
    Heavy,
}



/// The initialized animation table determines the style even for model aliases.
#[cfg(feature = "owner-data")]
pub fn style(actor_type: u16) -> Result<GrabStyle, String> {
    let table = crate::pc_animation_bank_registry::actor_table(actor_type)?;
    Ok(match table.0 {
        0x00c5ba08 | 0x00c5be90 | 0x00c5c7a0 | 0x00c5d9c0 => GrabStyle::Heavy,
        0x00c5d538 => GrabStyle::Female,
        _ => GrabStyle::Ordinary,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NextAction {
    CloseCombat,
    HoldAttack(u16),
    Throw { holder: u16, victim: u16 },
}

pub fn needs_random(action: u16, linked: bool, style: GrabStyle) -> bool {
    linked
        && (action == 0x0b
            || (matches!(action, 0xa6 | 0x0d | 0x28 | 0x4a) && style != GrabStyle::Heavy))
}

pub fn completed(action: u16, linked: bool, style: GrabStyle, word: u32) -> NextAction {
    if !linked {
        return NextAction::CloseCombat;
    }
    match action {
        0x0a | 0x0c => NextAction::HoldAttack(0x0b),
        0x0b => NextAction::HoldAttack(if word & 1 != 0 { 0x0c } else { 0x0d }),
        0xa6 | 0x0d | 0x28 | 0x4a => {
            if style == GrabStyle::Heavy {
                NextAction::Throw {
                    holder: 0xb1,
                    victim: 0xb5,
                }
            } else {
                match word & 3 {
                    0 => NextAction::HoldAttack(0x0a),
                    1 => NextAction::HoldAttack(0x28),
                    _ => NextAction::Throw {
                        holder: 0xb1,
                        victim: if style == GrabStyle::Female {
                            0xb6
                        } else {
                            0xb4
                        },
                    },
                }
            }
        }
        _ => NextAction::CloseCombat,
    }
}


