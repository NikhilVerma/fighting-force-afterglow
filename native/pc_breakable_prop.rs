//! Collision-code-9 prop callback `0043ca80`. Effect and item allocators stay
//! synchronous so their conditional shared-RNG draws precede the next phase.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PropCollision {
    pub hits_minus_one: i16,
    pub collision_code: i16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PropObject {
    pub model: i32,
    pub position: [i32; 3],
    pub flags_16: i16,
    pub timer_1a: i16,
    /// The model word at object +0x24, set to 0x37 by model 0x310.
    pub following_model: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PropWorld {
    pub effect_flag: i32,   // 00c6d2ac
    pub shake: i32,         // 00c6bea0
    pub special_active: u8, // 00c5b56c
    /// Whether this object is the pointer held at 00c6eb0c.
    pub is_special_object: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ItemRequest {
    pub model: i32,
    pub position: [i32; 3],
    pub angle: i16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ItemField {
    Field18,
    Field20,
    Field22,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PropDraw {
    FragmentChoice,
    CoinAngle,
    CoinField18,
    CoinField20,
}

impl PropDraw {
    pub const fn pc_return_site(self) -> u32 {
        match self {
            Self::FragmentChoice => 0x0043_cbce,
            Self::CoinAngle => 0x0043_cbff,
            Self::CoinField18 => 0x0043_cc2b,
            Self::CoinField20 => 0x0043_cc3a,
        }
    }
}

pub trait PropRuntime {
    type Error;
    /// `00431370`: item-pool impact marker; no RNG.
    fn impact(&mut self, model: i32, position: [i32; 3]) -> Result<(), Self::Error>;
    /// `0040eeb0`: conditional pool allocation then three RNG draws.
    fn particle(&mut self, position: [i32; 3], heading: i16) -> Result<(), Self::Error>;
    fn sound(&mut self, id: i32, volume: i32, pitch: i32) -> Result<(), Self::Error>;
    /// `0040f190`: no RNG.
    fn break_effect(&mut self, model: i32, position: [i32; 3]) -> Result<(), Self::Error>;
    fn draw(&mut self, source: PropDraw) -> Result<u32, Self::Error>;
    /// `0040f1f0`: conditional pool allocation then five RNG draws and two updates.
    fn fragment(&mut self, model: i32, position: [i32; 3]) -> Result<(), Self::Error>;
    /// `00431290` returns a slot, or -1 on pool exhaustion.
    fn allocate_item(&mut self, request: ItemRequest) -> Result<i32, Self::Error>;
    /// The PC writes even when allocation returned -1; the host owns that boundary.
    fn write_item(&mut self, slot: i32, field: ItemField, value: i16) -> Result<(), Self::Error>;
}

/// Returns zero on a null collision, object, or contact pointer. The optional
/// attacker supplies its signed heading and receives a break bonus.
pub fn hit<R: PropRuntime>(
    collision: Option<&mut PropCollision>,
    object: Option<&mut PropObject>,
    contact: Option<[i32; 3]>,
    attacker: Option<(&mut i16, i16)>,
    world: &mut PropWorld,
    runtime: &mut R,
) -> Result<bool, R::Error> {
    let (Some(collision), Some(object), Some(contact)) = (collision, object, contact) else {
        return Ok(false);
    };
    let heading = attacker.as_ref().map_or(0, |(_, heading)| *heading);
    runtime.impact(0x361, contact)?;
    for _ in 0..8 {
        runtime.particle(contact, heading)?;
    }
    runtime.sound(0x71, 0xff, 0x1800)?;
    object.flags_16 = 0x10;
    collision.hits_minus_one = collision.hits_minus_one.wrapping_sub(1);
    if collision.hits_minus_one >= 0 {
        return Ok(true);
    }

    let old_model = object.model;
    object.model = object.model.wrapping_add(1);
    if matches!(old_model, 0x315 | 0x318 | 0x31b | 0x312) {
        collision.hits_minus_one = 4;
        runtime.sound(0x73, 0xff, 0x1800)?;
        return Ok(true);
    }

    collision.collision_code = 3;
    if let Some((bonus, _)) = attacker {
        *bonus = bonus.wrapping_add(1);
    }
    runtime.sound(0x13, 0xff, 0x1800)?;
    runtime.break_effect(0x37d, [object.position[0], -0x40_0000, object.position[2]])?;
    world.effect_flag = 0x10;
    world.shake = 4;
    for _ in 0..8 {
        let word = runtime.draw(PropDraw::FragmentChoice)?;
        runtime.fragment(0x386 + (word & 3) as i32, object.position)?;
    }
    object.flags_16 = 0;
    object.timer_1a = 0xf0;

    if old_model == 0x2ce {
        for _ in 0..4 {
            let angle = runtime.draw(PropDraw::CoinAngle)?.wrapping_shl(1) as i16;
            let slot = runtime.allocate_item(ItemRequest {
                model: 0x24f,
                position: [object.position[0], -0x80_0000, object.position[2]],
                angle,
            })?;
            let field18 = ((runtime.draw(PropDraw::CoinField18)? & 0xf) + 0x32) as i16;
            runtime.write_item(slot, ItemField::Field18, field18)?;
            let field20 = ((runtime.draw(PropDraw::CoinField20)? & 0xf) + 0x3c) as i16;
            runtime.write_item(slot, ItemField::Field22, 1)?;
            runtime.write_item(slot, ItemField::Field20, field20)?;
        }
    }
    if matches!(old_model, 0x33c | 0x33e) {
        let slot = runtime.allocate_item(ItemRequest {
            model: 0x1f9,
            position: [object.position[0], -0x100_0000, object.position[2]],
            angle: if object.position[0] <= 0 {
                0x4000
            } else {
                -0x4000
            },
        })?;
        runtime.write_item(slot, ItemField::Field18, 0x20)?;
        runtime.write_item(slot, ItemField::Field22, 1)?;
    }
    if old_model == 0x310 {
        let slot = runtime.allocate_item(ItemRequest {
            model: 0x203,
            position: [
                0xf640_0000u32 as i32,
                0xff10_0000u32 as i32,
                0xf0c0_0000u32 as i32,
            ],
            angle: 0x4000,
        })?;
        runtime.write_item(slot, ItemField::Field18, 0x40)?;
        runtime.write_item(slot, ItemField::Field20, 0x40)?;
        runtime.write_item(slot, ItemField::Field22, 1)?;
        object.following_model = 0x37;
    }
    if old_model == 0x30d && world.is_special_object && object.timer_1a != 0 {
        object.timer_1a = 0;
        world.special_active = 0;
    }
    Ok(true)
}
