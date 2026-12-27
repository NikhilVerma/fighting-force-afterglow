//! Per-frame prop motion, PC `0040bd30` and `0040bda0`.
//! The caller selects the registered callback for the current model.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MotionCallback {
    Sway,
    SwayAndSmoke,
}

/// `00418f00` installs the model update table at `00c71900`. The later
/// `004206c0` assignments do not override either of these callback families.
pub fn callback_for_model(model: i32) -> Option<MotionCallback> {
    #[cfg(feature = "owner-data")]
    let callback = crate::pc_item_update_registry::callback_address(model).ok()??;
    
    match callback {
        0x0040_bd30 => Some(MotionCallback::Sway),
        0x0040_bda0 => Some(MotionCallback::SwayAndSmoke),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PropMotionState {
    pub model: i32,
    pub position: [i32; 3],
    pub angle_y: i16,      // source +0x12
    pub angle_z: i16,      // source +0x14
    pub impact_timer: i16, // source +0x16
    pub break_timer: i16,  // source +0x1a
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MotionDraw {
    SmokeZ,
    SmokeX,
    AllocatorVariant,
}

impl MotionDraw {
    pub const fn pc_return_site(self) -> u32 {
        match self {
            Self::SmokeZ => 0x0040_be2c,
            Self::SmokeX => 0x0040_be45,
            Self::AllocatorVariant => 0x0040_f165,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SmokeEffect {
    pub model: i32,
    pub position: [i32; 3],
    pub variant_base: i16,
}

pub trait PropMotionRuntime {
    type Error;
    /// Signed PC sine table at 00467f50; input is a short index, not degrees.
    fn sine(&mut self, index: usize) -> Result<i16, Self::Error>;
    fn draw(&mut self, source: MotionDraw) -> Result<u32, Self::Error>;
    /// `0040f090` must allocate synchronously; only success draws its variant.
    fn smoke_effect(&mut self, request: SmokeEffect) -> Result<(), Self::Error>;
}

pub fn tick<R: PropMotionRuntime>(
    state: &mut PropMotionState,
    callback: MotionCallback,
    runtime: &mut R,
) -> Result<(), R::Error> {
    let timer = state.impact_timer;
    let wave = runtime.sine(((timer as i32 & 7) as usize) << 8)?;
    let angle = ((i32::from(wave).wrapping_mul(i32::from(timer))) >> 9) as i16;
    if matches!(state.model, 0x312 | 0x313) && callback == MotionCallback::Sway
        || state.model == 0x314 && callback == MotionCallback::SwayAndSmoke
    {
        state.angle_z = angle;
    } else {
        state.angle_y = angle;
    }
    let height_wave = runtime.sine(((i32::from(state.angle_y) >> 5) & 0x3ff) as usize)?;
    state.position[1] = (-(i32::from(height_wave))).wrapping_shl(8);
    if timer > 0 {
        state.impact_timer = timer - 1;
    }
    if callback == MotionCallback::SwayAndSmoke && state.break_timer > 0 {
        state.break_timer -= 1;
        if state.break_timer & 1 == 0 {
            let z_word = runtime.draw(MotionDraw::SmokeZ)?;
            let z =
                state.position[2].wrapping_add((((z_word & 0x3f) as i32) - 0x20).wrapping_shl(16));
            let x_word = runtime.draw(MotionDraw::SmokeX)?;
            let x =
                state.position[0].wrapping_add((((x_word & 0x3f) as i32) - 0x20).wrapping_shl(16));
            runtime.smoke_effect(SmokeEffect {
                model: if state.model == 0x1ac { 0x368 } else { 0x367 },
                position: [x, -0x40_0000, z],
                variant_base: 0,
            })?;
        }
    }
    Ok(())
}

pub const EFFECT_SLOTS: usize = 111;
pub const EFFECT_BYTES: usize = 36;

/// `0040f090` for the smoke models 0x367/0x368, with conditional fifth draw.
pub fn allocate_smoke(
    pool: &mut [[u8; EFFECT_BYTES]; EFFECT_SLOTS],
    request: SmokeEffect,
    variant: impl FnOnce(MotionDraw) -> u32,
) -> Option<usize> {
    let slot = pool
        .iter()
        .position(|row| i32::from_le_bytes(row[..4].try_into().unwrap()) == -1)?;
    let row = &mut pool[slot];
    *row = [0; EFFECT_BYTES];
    row[..4].copy_from_slice(&request.model.to_le_bytes());
    for (axis, value) in request.position.into_iter().enumerate() {
        let at = 4 + axis * 4;
        row[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    let variant = request
        .variant_base
        .wrapping_add((variant(MotionDraw::AllocatorVariant) & 7) as i16);
    row[0x16..0x18].copy_from_slice(&variant.to_le_bytes());
    Some(slot)
}
