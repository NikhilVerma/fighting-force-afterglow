//! PC player item-acquisition state branches from FFORCE.EXE 00451908..00451b8e.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcquisitionState {
    /// Actor bytes +0x7d, +0x7e, +0x83.
    pub left_item: i8,
    pub right_item: i8,
    pub pending_item: i8,
    /// Item record +0x00 and +0x08. Value 1 at +0x08 means held.
    pub model_id: i32,
    pub item_state: i32,
    /// Player's selected item slot at 00c776e0 + player*4.
    pub selected_slot: i32,
}

/// Enter the pickup animation when both hands are empty and the selector has
/// supplied a slot. This is the 0044fb67..0044fc00 branch. Health models
/// 0x24a..0x255 leave the animation unchanged and are handled earlier in the
/// player tick. Callers must supply the selected item's model ID in `state`.
pub fn begin_acquisition(state: &mut AcquisitionState) -> Option<i32> {
    if state.left_item != -1 || state.right_item != -1 || state.selected_slot < 0 {
        return None;
    }
    state.pending_item = state.selected_slot as i8;
    let id = state.model_id;
    if (0x24a..=0x255).contains(&id) {
        return None;
    }
    Some(if id > 0x209 {
        0x79
    } else if id == 0x1fa || id == 0x1fb {
        0x7b
    } else if id == 0x203 {
        0x7e
    } else if id == 0x1f8 {
        0x80
    } else {
        0x76
    })
}

/// Apply one item-acquisition animation state from PC player update 0044e970.
/// `actor_kind` is the selected fighter from actor +0x34 (44E99A). Kind2
/// (Smasher) chooses the right hand for model0x203; other fighters choose left.
/// Returns the animation slot requested by the original branch.
pub fn apply_acquisition_state(
    state: &mut AcquisitionState,
    animation_slot: i32,
    actor_kind: i32,
) -> Option<i32> {
    let requested = match animation_slot {
        0x76 => {
            if state.item_state == 1 {
                0x77
            } else {
                if state.model_id == 0x203 {
                    if actor_kind == 2 {
                        state.right_item = state.pending_item;
                    } else {
                        state.left_item = state.pending_item;
                    }
                    state.item_state = 1;
                    state.selected_slot = -1;
                    0x7e
                } else {
                    state.right_item = state.pending_item;
                    state.item_state = 1;
                    state.selected_slot = -1;
                    if (0x1f3..=0x1f7).contains(&state.model_id) { 0x7d } else { 0x77 }
                }
            }
        }
        0x7b => {
            if state.item_state == 1 {
                0x77
            } else {
                state.right_item = state.pending_item;
                state.item_state = 1;
                state.selected_slot = -1;
                0x7c
            }
        }
        0x7e => {
            if state.item_state == 1 {
                0x77
            } else {
                if actor_kind == 2 {
                    state.right_item = state.pending_item;
                } else {
                    state.left_item = state.pending_item;
                }
                state.item_state = 1;
                0x7f
            }
        }
        0x79 => {
            if state.item_state == 1 {
                0x77
            } else {
                state.right_item = state.pending_item;
                state.model_id = match state.model_id {
                    0x20a => 0x20b,
                    0x20c => 0x20d,
                    other => other,
                };
                state.item_state = 1;
                state.selected_slot = -1;
                0x7a
            }
        }
        0x80 => {
            if state.item_state == 1 {
                0x77
            } else {
                state.left_item = state.pending_item;
                state.item_state = 1;
                0x81
            }
        }
        _ => return None,
    };
    Some(requested)
}
