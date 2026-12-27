//! Source collision-code-5 fixture callback, PC `0043c5c0`.
//!
//! The caller owns the collision record, object, effects, sound and RNG. Each
//! service call is synchronous because its allocator may consume shared RNG.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FixtureCollision {
    /// Rectangle fields at collision record +0x00,+0x04,+0x02,+0x06.
    pub bounds: [i16; 4], // min X, max X, min Z, max Z
    pub code: i16,         // +0x0c
    pub model_reference: i16, // +0x0e, written by 004313c0
    pub hits_minus_one: i16, // +0x10
    pub callback_index: i16, // +0x12, written by 00418cc0
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FixtureObject {
    pub model: i32,
    pub position: [i32; 3],
    pub impact_timer: i16, // object +0x16
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FixtureWorld {
    pub effect_flag: i32, // 00c6d2ac
    pub shake: i32,       // 00c6bea0
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FragmentDraw {
    /// 00453610(x,-0x400000,z), then 0040f1f0(model).
    Standard { position: [i32; 3] },
    /// 00453610(x,break_y/2,z,side), then 0040f2b0(model).
    Directed { position: [i32; 3], side: i32 },
}

impl FragmentDraw {
    pub const fn pc_return_site(self) -> u32 {
        match self {
            Self::Standard { .. } => 0x0043_c6a8,
            Self::Directed { .. } => 0x0043_c822,
        }
    }
}

pub trait FixtureRuntime {
    type Error;
    fn impact(&mut self, model: i32, position: [i32; 3]) -> Result<(), Self::Error>;
    fn sound(&mut self, id: i32, volume: i32, pitch: i32) -> Result<(), Self::Error>;
    fn break_effect(&mut self, model: i32, position: [i32; 3]) -> Result<(), Self::Error>;
    /// One original 00453610 draw. The service may use the source arguments
    /// to select its RNG path; the result's low two bits choose fragment MOD.
    fn draw(&mut self, request: FragmentDraw) -> Result<u32, Self::Error>;
    fn standard_fragment(&mut self, model: i32, position: [i32; 3]) -> Result<(), Self::Error>;
    fn directed_fragment(&mut self, model: i32, position: [i32; 3], side: i32)
        -> Result<(), Self::Error>;
    /// Original 00418cc0 -> 004313c0 creates model 301's replacement
    /// rectangle from the given signed-short anchor, increments collision
    /// count, then 0043c5c0 decrements it. The host must publish the new
    /// shape while preserving net collision count and record identity.
    fn rebuild_turnstile(
        &mut self, model: i32, anchor: [i16; 2], current: FixtureCollision,
    ) -> Result<FixtureCollision, Self::Error>;
}

/// Returns false only when the source collision or object pointer is null.
/// The source does not guard a null contact pointer, so it is a required
/// value here. The optional attacker receives a bonus on a qualifying break.
pub fn hit<R: FixtureRuntime>(
    collision: Option<&mut FixtureCollision>,
    object: Option<&mut FixtureObject>,
    contact: [i32; 3],
    mut attacker_bonus: Option<&mut i16>,
    world: &mut FixtureWorld,
    runtime: &mut R,
) -> Result<bool, R::Error> {
    let (Some(collision), Some(object)) = (collision, object) else {
        return Ok(false);
    };
    let old_model = object.model;
    object.impact_timer = 0x10;
    runtime.impact(0x361, contact)?;
    runtime.sound(0x86, 0xa0, 0x1800)?;
    collision.hits_minus_one = collision.hits_minus_one.wrapping_sub(1);
    if collision.hits_minus_one >= 0 {
        return Ok(true);
    }
    object.model = object.model.wrapping_add(1);

    if matches!(old_model, 295 | 297) {
        collision.code = 3;
        if let Some(bonus) = attacker_bonus.as_deref_mut() {
            *bonus = bonus.wrapping_add(1);
        }
        runtime.sound(0x13, 0xff, 0x1800)?;
        runtime.break_effect(0x37d, [object.position[0], -0x40_0000, object.position[2]])?;
        world.effect_flag = 0x10;
        world.shake = 4;
        for _ in 0..8 {
            let word = runtime.draw(FragmentDraw::Standard {
                position: [object.position[0], -0x40_0000, object.position[2]],
            })?;
            runtime.standard_fragment(0x386 + (word & 3) as i32,
                [object.position[0], -0x40_0000, object.position[2]])?;
        }
    }
    if matches!(old_model, 299 | 300) {
        object.model = 301;
        if let Some(bonus) = attacker_bonus.as_deref_mut() {
            *bonus = bonus.wrapping_add(1);
        }
        runtime.sound(0x13, 0xc0, 0x1800)?;
        runtime.break_effect(0x37e, [object.position[0], -0x80_0000, object.position[2]])?;
        world.effect_flag = 8;
        world.shake = 4;
        let anchor = [
            ((object.position[0] >> 16) as i16).wrapping_add(0x20),
            (object.position[2] >> 16) as i16,
        ];
        collision.bounds = [anchor[0], anchor[0], anchor[1], anchor[1]];
        *collision = runtime.rebuild_turnstile(301, anchor, *collision)?;
    }
    if matches!(old_model, 804 | 806 | 808 | 810 | 409) {
        collision.code = 3;
        if let Some(bonus) = attacker_bonus.as_deref_mut() {
            *bonus = bonus.wrapping_add(1);
        }
        runtime.sound(0x13, 0xc0, 0x1800)?;
        let break_y = if matches!(old_model, 808 | 810 | 409) { -0x120 } else { -0xa0 };
        runtime.break_effect(0x37e,
            [object.position[0], break_y << 16, object.position[2]])?;
        let side = if object.position[0] <= 0 { 0x600 } else { 0x200 };
        for _ in 0..8 {
            let word = runtime.draw(FragmentDraw::Directed {
                position: [object.position[0], break_y << 15, object.position[2]],
                side,
            })?;
            runtime.directed_fragment(0x386 + (word & 3) as i32,
                [object.position[0], break_y << 15, object.position[2]], side)?;
        }
        world.effect_flag = 8;
        world.shake = 4;
    }
    Ok(true)
}
