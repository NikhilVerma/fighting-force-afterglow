//! Collision-code-7 glass window callback, PC `0043f470`.
//!
//! The effect sink owns `0040f090` allocation. It is called before the next
//! debris point draws from `00453610`, because a successful model-0x367
//! allocation draws one more word from that same stream.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WindowBounds {
    pub min_x: i16,
    pub max_x: i16,
    pub min_z: i16,
    pub max_z: i16,
    pub collision_code: i16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WindowObject {
    pub model: i32,
    pub x: i32,
    pub z: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WindowDraw {
    OffsetX,
    OffsetZ,
    HeightLow,
    HeightHigh,
    VariantBase,
    /// `0040f090` return site `0040f165`, only after a free slot is found.
    AllocatorVariant,
}

impl WindowDraw {
    pub const fn pc_return_site(self) -> u32 {
        match self {
            Self::OffsetX => 0x0043_f4f5,
            Self::OffsetZ => 0x0043_f517,
            Self::HeightLow => 0x0043_f529,
            Self::HeightHigh => 0x0043_f536,
            Self::VariantBase => 0x0043_f549,
            Self::AllocatorVariant => 0x0040_f165,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WindowDebris {
    pub model: i32,
    pub position: [i32; 3],
    pub variant_base: i16,
}

pub const EFFECT_SLOTS: usize = 111;
pub const EFFECT_BYTES: usize = 36;

/// PC `0040f090` for model `0x367`. A full pool consumes no RNG word.
/// The 36-byte PC record layout stays at this boundary.
pub fn allocate_debris(
    pool: &mut [[u8; EFFECT_BYTES]; EFFECT_SLOTS],
    request: WindowDebris,
    variant_word: impl FnOnce(WindowDraw) -> u32,
) -> Option<usize> {
    let slot = pool
        .iter()
        .position(|row| i32::from_le_bytes(row[0..4].try_into().unwrap()) == -1)?;
    let row = &mut pool[slot];
    *row = [0; EFFECT_BYTES];
    row[0..4].copy_from_slice(&request.model.to_le_bytes());
    for (axis, value) in request.position.into_iter().enumerate() {
        let at = 4 + axis * 4;
        row[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    let variant = request
        .variant_base
        .wrapping_add((variant_word(WindowDraw::AllocatorVariant) & 7) as i16);
    row[0x16..0x18].copy_from_slice(&variant.to_le_bytes());
    Some(slot)
}

pub trait WindowRuntime {
    type Error;

    fn sound(&mut self, id: i32, volume: i32, pitch: i32) -> Result<(), Self::Error>;
    fn shake(&mut self, value: i32) -> Result<(), Self::Error>;
    fn draw(&mut self, source: WindowDraw) -> Result<u32, Self::Error>;
    /// Must scan the effect pool and draw its variant only if allocation succeeds.
    fn spawn_debris(&mut self, request: WindowDebris) -> Result<(), Self::Error>;
}

/// Returns false for any null PC argument among bounds, object, and contact.
/// The attacker is optional. Mutations and callbacks follow `0043f498..f576`.
pub fn hit<R: WindowRuntime>(
    bounds: Option<&mut WindowBounds>,
    object: Option<&mut WindowObject>,
    contact: bool,
    attacker_bonus: Option<&mut i16>,
    runtime: &mut R,
) -> Result<bool, R::Error> {
    let (Some(bounds), Some(object), true) = (bounds, object, contact) else {
        return Ok(false);
    };
    object.model = object.model.wrapping_add(1);
    bounds.collision_code = 3;
    if let Some(bonus) = attacker_bonus {
        *bonus = bonus.wrapping_add(1);
    }
    runtime.sound(0x72, 0xff, 0x1800)?;
    runtime.shake(4)?;

    for _ in 0..32 {
        let along_z = object.model < 0xe1;
        let offset = runtime.draw(if along_z {
            WindowDraw::OffsetZ
        } else {
            WindowDraw::OffsetX
        })?;
        let displacement = (offset as i32)
            .wrapping_sub(0x4000)
            .wrapping_mul(if along_z {
                i32::from(bounds.max_z) - i32::from(bounds.min_z)
            } else {
                i32::from(bounds.max_x) - i32::from(bounds.min_x)
            })
            .wrapping_shl(1);
        let (x, z) = if along_z {
            (object.x, object.z.wrapping_add(displacement))
        } else {
            (object.x.wrapping_add(displacement), object.z)
        };
        let low = runtime.draw(WindowDraw::HeightLow)?;
        let high = runtime.draw(WindowDraw::HeightHigh)?;
        let base = runtime.draw(WindowDraw::VariantBase)?;
        let height = (-(((low & 0xff) + (high & 0x3f)) as i32)).wrapping_shl(16);
        runtime.spawn_debris(WindowDebris {
            model: 0x367,
            position: [x, height, z],
            variant_base: (base & 3) as i16,
        })?;
    }
    Ok(true)
}
