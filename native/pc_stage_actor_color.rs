//! Actor RGB initialization from PC `00432680` and `0042cab0`.

/// `00432680` writes `00c67704` as an integer, then fills every existing
/// actor's `+0x9d..0x9f` bytes with its low byte. `0042cab0` copies that same
/// byte into each new actor after the first animation request.
pub fn initial_rgb_for_stage_variant(stage_variant: i32) -> u8 {
    if matches!(stage_variant, 0 | 8..=13 | 16 | 19 | 21 | 22 | 24) {
        0xd0
    } else {
        0
    }
}

pub fn apply_spawn_rgb(actor: &mut [u8; 0xf4], rgb: u8) {
    actor[0x9d..=0x9f].fill(rgb);
}
