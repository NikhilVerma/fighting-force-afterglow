//! Settling motion selected for model 0x64 by PC 00418f00 (0040c3d0).
//! Borrow the live object's fields: this kernel owns no duplicate object state.
pub struct WreckMotion<'a> {
    pub height: &'a mut i32,
    pub vertical_speed: &'a mut i16,
    pub tilt: &'a mut i16,
    pub roll: &'a mut i16,
    pub spinning: &'a mut i16,
}

/// The updater has no allocator, RNG, sound, or effects calls. Break effects
/// belong to the earlier hit callback, not every settling frame.
pub fn advance(state: WreckMotion<'_>) {
    *state.height = state.height.wrapping_add(i32::from(*state.vertical_speed).wrapping_mul(0x8000));
    *state.vertical_speed = state.vertical_speed.wrapping_add(8);
    if *state.spinning > 0 {
        *state.tilt = state.tilt.wrapping_add(0x40);
        *state.roll = state.roll.wrapping_add(0x400);
    }
    if *state.height > -0x1000000 && *state.vertical_speed > 0 {
        *state.height = -0x1000000;
        *state.vertical_speed = 0;
        *state.spinning = 0;
    }
}
