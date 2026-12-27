//! Collision-code-11 vehicle shell callback, PC `0043d4a0`.
//! Matrix transformation and pool allocators run synchronously through the
//! runtime so their writes and optional shared-RNG draws remain in PC order.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShellCollision {
    pub hits_minus_one: i16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShellObject {
    pub model: i32,
    pub position: [i32; 3],
    pub heading: i16,          // +0x10
    pub pitch_target: i16,     // +0x16
    pub roll_target: i16,      // +0x1a
    pub following_model: i32,  // +0x24
    pub part_anchor: [i32; 2], // +0x28/+0x30
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShellWorld {
    pub contact_side: i32,      // 00c735e4
    pub loop_sound_handle: i32, // 00c68a00
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShellDraw {
    LowerX,
    LowerZ,
    UpperX,
    UpperZ,
}

impl ShellDraw {
    pub const fn pc_return_site(self) -> u32 {
        match self {
            Self::LowerX => 0x0043_d642,
            Self::LowerZ => 0x0043_d650,
            Self::UpperX => 0x0043_d6b5,
            Self::UpperZ => 0x0043_d6c3,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PartRequest {
    pub model: i32,
    pub position: [i32; 3],
    pub heading: i16,
}

pub trait ShellRuntime {
    type Error;
    fn impact(&mut self, model: i32, point: [i32; 3]) -> Result<(), Self::Error>;
    fn particle(&mut self, point: [i32; 3], heading: i16) -> Result<(), Self::Error>;
    fn sound(&mut self, id: i32, volume: i32, pitch: i32) -> Result<(), Self::Error>;
    fn stop_sound(&mut self, zero_based_handle: i32) -> Result<(), Self::Error>;
    /// `00401170`, reset, fixed X rotation 0x8000, object heading rotation.
    fn begin_transform(&mut self, heading: i16) -> Result<(), Self::Error>;
    /// `00401220` writes all three transformed words to its output pointer.
    fn transform(&mut self, local: [i32; 3]) -> Result<[i32; 3], Self::Error>;
    fn end_transform(&mut self) -> Result<(), Self::Error>;
    fn draw(&mut self, source: ShellDraw) -> Result<u32, Self::Error>;
    /// `0040f090` model 0x366; only a free effect slot draws its variant.
    fn debris(&mut self, position: [i32; 3]) -> Result<(), Self::Error>;
    /// `00431310` returns -1 on a full item pool.
    fn allocate_part(&mut self, part: PartRequest) -> Result<i32, Self::Error>;
    /// PC writes +0x12 even when allocation returned -1.
    fn write_part_field_12(&mut self, slot: i32, value: i16) -> Result<(), Self::Error>;
}

/// `contact[3]` selects the sound. The first transition also overwrites
/// contact[0..3] through `00401220`, so this is mutable source state.
pub fn hit<R: ShellRuntime>(
    collision: Option<&mut ShellCollision>,
    object: Option<&mut ShellObject>,
    contact: Option<&mut [i32; 4]>,
    attacker: Option<(&mut i16, i16)>,
    world: &mut ShellWorld,
    runtime: &mut R,
) -> Result<i32, R::Error> {
    let (Some(collision), Some(object), Some(contact)) = (collision, object, contact) else {
        return Ok(0);
    };
    let attacker_heading = attacker.as_ref().map_or(0, |(_, heading)| *heading);
    let point = [contact[0], contact[1], contact[2]];
    runtime.impact(0x361, point)?;
    for _ in 0..8 {
        runtime.particle(point, attacker_heading)?;
    }
    if contact[3] == 0 {
        runtime.sound(0x22, 0xff, 0x1800)?;
    } else {
        runtime.sound(0x17, 0xc0, 0x1800)?;
    }

    let old_model = object.model;
    if old_model == 0x2d2 {
        world.contact_side = 4;
        collision.hits_minus_one = 1;
    }
    let (roll, pitch) = if old_model == 0x2d1 {
        (0x300, 0x600)
    } else {
        (0x180, 0x300)
    };
    match world.contact_side {
        0 => object.roll_target = roll,
        1 => object.pitch_target = pitch,
        2 => object.roll_target = -roll,
        3 => object.pitch_target = -pitch,
        _ => {}
    }
    collision.hits_minus_one = collision.hits_minus_one.wrapping_sub(1);
    if collision.hits_minus_one >= 0 {
        return Ok(2);
    }

    if world.loop_sound_handle != 0 {
        runtime.stop_sound(world.loop_sound_handle.wrapping_sub(1))?;
        world.loop_sound_handle = 0;
    }
    object.model = object.model.wrapping_add(1);
    collision.hits_minus_one = collision.hits_minus_one.wrapping_add(4);

    if object.model == 0x2d1 {
        runtime.sound(0x73, 0xff, 0x1800)?;
        runtime.begin_transform(object.heading)?;
        for index in 0..40 {
            let lower = index < 24;
            let x_word = runtime.draw(if lower {
                ShellDraw::LowerX
            } else {
                ShellDraw::UpperX
            })?;
            let z_word = runtime.draw(if lower {
                ShellDraw::LowerZ
            } else {
                ShellDraw::UpperZ
            })?;
            let low_x = (x_word & 0xff) as i32;
            let local = [
                (low_x.wrapping_add(low_x >> 3).wrapping_sub(0x90)).wrapping_shl(16),
                0,
                ((z_word & 0x7f) as i32)
                    .wrapping_add(if lower { -0x13c } else { 0xd8 })
                    .wrapping_shl(16),
            ];
            let transformed = runtime.transform(local)?;
            contact[..3].copy_from_slice(&transformed);
            runtime.debris([
                object.position[0].wrapping_add(contact[0]),
                -0xa0_0000,
                object.position[2].wrapping_add(contact[2]),
            ])?;
        }
        runtime.end_transform()?;
    }
    if object.model == 0x2d2 {
        if let Some((bonus, _)) = attacker {
            *bonus = bonus.wrapping_add(1);
        }
        runtime.sound(0x74, 0xff, 0x1800)?;
        object.following_model = 0x37;
        runtime.begin_transform(object.heading)?;
        for (x, z, turn) in [
            (0x90_0000, 0xe8_0000, -0x4000i16),
            (0x90_0000, 0xff14_0000u32 as i32, -0x4000i16),
            (0xff70_0000u32 as i32, 0xe8_0000, 0x4000i16),
            (0xff70_0000u32 as i32, 0xff14_0000u32 as i32, 0x4000i16),
        ] {
            let transformed = runtime.transform([x, 0, z])?;
            let slot = runtime.allocate_part(PartRequest {
                model: 0x2d4,
                position: [
                    object.part_anchor[0].wrapping_add(transformed[0]),
                    0,
                    object.part_anchor[1].wrapping_add(transformed[2]),
                ],
                heading: object.heading.wrapping_add(turn),
            })?;
            runtime.write_part_field_12(slot, 0x4000)?;
        }
        runtime.end_transform()?;
    }
    Ok(2)
}
