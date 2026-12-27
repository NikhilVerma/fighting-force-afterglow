//! Direct translation of FFORCE.EXE 0044e320's movement clip choice.
//!
//! `None` means the PC function returns without selecting a clip. The caller
//! remains responsible for 00437a60 selection and its actor side effects.

pub fn base_movement_slot(slot: i32) -> i32 {
    match slot {
        0xc6 | 0x46 | 0x48 | 0x47 | 0x49 | 0x4c | 0x4e => 0x45,
        0x60 | 0x61 | 0x5d | 0x5e | 0x5f => 0x5c,
        0x53 | 0x54 | 0x55 | 0x56 => 0x52,
        0x58 | 0x59 | 0x5a => 0x57,
        _ => slot,
    }
}

/// Item IDs are the signed bytes at actor +0x7d and +0x7e. The types are
/// looked up from the PC item table at 00c70620, stride nine `i32` words.
pub fn choose_movement_slot(
    previous_slot: i32,
    requested_slot: i32,
    first_item_type: Option<i32>,
    second_item_type: Option<i32>,
    has_slot_47: bool,
) -> (i16, Option<i32>) {
    let old_base = base_movement_slot(previous_slot) as i16;
    let mut next = requested_slot;
    if let Some(item) = first_item_type {
        if item == 0x203 {
            next = match next {
                0x45 => 0x49,
                0x52 => 0x53,
                0x57 => 0x58,
                0x5c => 0x5f,
                _ => next,
            };
        } else if item == 0x1f8 {
            next = match next {
                0x45 => 0x4e,
                0x52 => 0x56,
                0x57 => 0x5a,
                0x5c => 0x61,
                _ => next,
            };
        }
    }
    if let Some(item) = second_item_type {
        if item == 0x203 {
            next = match next {
                0x45 => 0x49,
                0x52 => 0x53,
                0x57 => 0x58,
                0x5c => 0x5f,
                _ => next,
            };
            return (old_base, Some(next));
        }
        if (0x1f3..=0x1f7).contains(&item) || item == 0x1f9 {
            next = match next {
                0x45 => 0x48,
                0x5c => 0x5e,
                _ => next,
            };
            return (old_base, Some(next));
        }
        if matches!(item, 0x1dd | 0x1eb | 0x1ed | 0x1e4 | 0x1e5 | 0x1ee | 0x1ef) {
            if next == 0x45 && has_slot_47 {
                next = 0x47;
            }
        } else if matches!(item, 0x1fd | 0x1fb | 0x1fa) {
            next = match next {
                0x45 => 0x4c,
                0x52 => 0x54,
                0x57 => 0x59,
                0x5c => 0x60,
                _ => next,
            };
        } else if item > 0x209 {
            next = match next {
                0x45 => 0x46,
                0x52 => 0x55,
                0x5c => 0x5d,
                0x57 | 0x23 => return (old_base, None),
                _ => next,
            };
        }
    }
    (old_base, Some(next))
}

///44F512..44F54E: only Hawk/Smasher warm WALK after an idle selection.
///Mace/Alana retain37A60's selection preload until the actor-late decode.
pub fn idle_walk_predecode_count(actor_kind:i16)->usize {
    if matches!(actor_kind,0|2){12}else{0}
}
