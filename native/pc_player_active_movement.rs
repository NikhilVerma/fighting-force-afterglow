//! Controlled active WALK/RUN branch of PC FFORCE.EXE 0044e970.
//!
//! This translates the ordinary clip requests made while a healthy,
//! unarmed first player is already in WALK or RUN. It intentionally returns
//! raw requests before 0044e320 item variants and 00437a60 selection.

use crate::pc_player_animation_choice::base_movement_slot;
use crate::pc_player_input::PlayerButtons;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveMovementResult {
    pub buttons: PlayerButtons,
    /// Ordered calls to 0044e320. Two calls can occur in one PC update.
    pub requested_slots: Vec<i32>,
}

pub fn active_movement_requests(
    current_slot: i32,
    controller_word: u32,
    edge_suppression: u32,
    mut buttons: PlayerButtons,
    two_player_separation: bool,
) -> Option<ActiveMovementResult> {
    let base = base_movement_slot(current_slot);
    if base != 0x52 && base != 0x57 {
        return None;
    }
    buttons.tick_action_counters(controller_word & !edge_suppression);
    buttons.latch_action_bits(controller_word);
    let mut requests = Vec::new();
    if controller_word & 0xf == 0 {
        requests.push(0x45);
    }
    if two_player_separation {
        requests.push(0x45);
    }
    if base == 0x52 && buttons.counters[5] != 0 {
        requests.push(0x57);
    }
    Some(ActiveMovementResult {
        buttons,
        requested_slots: requests,
    })
}

/// At 0045119c the PC checks actor +0x04. A clip request above resets that
/// frame index to zero, so only an unchanged finished WALK/RUN reaches this
/// branch. The finished RUN then returns to WALK if run was released.
pub fn active_movement_with_clip_end(
    current_slot: i32,
    frame_finished: bool,
    controller_word: u32,
    edge_suppression: u32,
    buttons: PlayerButtons,
    two_player_separation: bool,
) -> Option<ActiveMovementResult> {
    let base = base_movement_slot(current_slot);
    let mut result = active_movement_requests(
        current_slot,
        controller_word,
        edge_suppression,
        buttons,
        two_player_separation,
    )?;
    if frame_finished && result.requested_slots.is_empty() {
        let next = if controller_word & 0xf == 0 {
            0x45
        } else if result.buttons.counters[5] == 0 {
            0x52
        } else {
            0x57
        };
        if base == 0x52 || base == 0x57 {
            result.requested_slots.push(next);
        }
    }
    Some(result)
}
