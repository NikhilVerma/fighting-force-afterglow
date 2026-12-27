//! Player special admission recovered from PC 0044e970.
//! Asset slots and file IDs belong at the caller's content boundary.

pub const HEALTH_COST: i32 = 32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SpecialWindow {
    GroundLocomotion,
    /// Decoded zero-based next animation frame. None means clip completion.
    EarlyJump { next_frame: Option<usize> },
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SpecialInput {
    pub window: SpecialWindow,
    pub health: i32,
    pub punch_buffered: bool,
    pub jump_buffered: bool,
    pub right_hand_blocks_jump: bool,
    pub left_hand_blocks_jump: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SpecialStart {
    pub health_after_cost: i32,
}

/// 00451f6b returns to the remaining attack dispatch when health is too low.
/// A failed special chord does not fall through to the ordinary jump branch.
/// Keep buffers alive: later attack handling may consume them normally.
pub fn blocks_ordinary_jump(input: SpecialInput) -> bool {
    matches!(input.window, SpecialWindow::GroundLocomotion)
        && input.punch_buffered && input.jump_buffered
        && !input.right_hand_blocks_jump && !input.left_hand_blocks_jump
        && input.health <= HEALTH_COST
}

/// Call after earlier player actions have consumed any input buffers.
/// A successful start also resets all action buffers, clears the player's
/// temporary action byte, plays the entry sound, and releases both hands.
/// These are commands for the caller, rather than side effects hidden here.
pub fn decide_special(input: SpecialInput) -> Option<SpecialStart> {
    if !input.punch_buffered || input.health <= HEALTH_COST {
        return None;
    }
    let admitted = match input.window {
        SpecialWindow::GroundLocomotion => input.jump_buffered
            && !input.right_hand_blocks_jump && !input.left_hand_blocks_jump,
        SpecialWindow::EarlyJump { next_frame } => next_frame.is_some_and(|frame| frame < 8),
        SpecialWindow::Unavailable => false,
    };
    admitted.then_some(SpecialStart { health_after_cost: input.health - HEALTH_COST })
}


