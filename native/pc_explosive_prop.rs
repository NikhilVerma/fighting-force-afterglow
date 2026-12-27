//! Shared collision-code-21 explosive object callback, PC 0043cd50.
//! Allocators execute synchronously so their conditional RNG draws stay ordered.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExplosiveCollision {
    pub hits_minus_one: i16,
    pub collision_code: i16,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExplosiveObject {
    pub model: i32,
    pub position: [i32; 3],
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExplosiveWorld {
    pub effect_frames: i32,
    pub shake: i32,
    pub script_locked: bool,
}
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ExplosiveOutcome {
    pub hit: bool,
    /// True means this callback wrote the source script lock to zero, even
    /// if it was already zero before the final hit.
    pub cleared_script_lock: bool,
}

pub trait ExplosiveRuntime {
    type Error;
    fn impact(&mut self, model: i32, point: [i32; 3]) -> Result<(), Self::Error>;
    fn sound(&mut self, id: i32, volume: i32, pitch: i32) -> Result<(), Self::Error>;
    fn blast(&mut self, model: i32, point: [i32; 3]) -> Result<(), Self::Error>;
    ///00453610 return site0043ce22: always drawn, even if fragment pool is full.
    fn fragment_choice(&mut self) -> Result<u32, Self::Error>;
    ///0040f1f0's own five draws occur only after allocation succeeds.
    fn fragment(&mut self, model: i32, point: [i32; 3]) -> Result<(), Self::Error>;
    fn particle(&mut self, point: [i32; 3], heading: i16) -> Result<(), Self::Error>;
}

pub fn hit<R: ExplosiveRuntime>(
    collision: Option<&mut ExplosiveCollision>,
    object: Option<&mut ExplosiveObject>,
    contact: [i32; 4],
    attacker: Option<(&mut i16, i16)>,
    world: &mut ExplosiveWorld,
    runtime: &mut R,
) -> Result<ExplosiveOutcome, R::Error> {
    let (Some(collision), Some(object)) = (collision, object) else {
        return Ok(ExplosiveOutcome::default());
    };
    let point = [contact[0], contact[1], contact[2]];
    let heading = attacker.as_ref().map_or(0, |(_, heading)| *heading);
    runtime.impact(0x361, point)?;
    collision.hits_minus_one = collision.hits_minus_one.wrapping_sub(1);
    let broken = collision.hits_minus_one < 0;
    if broken {
        if let Some((bonus, _)) = attacker {
            *bonus = bonus.wrapping_add(1);
        }
        collision.collision_code = 0;
        object.model = 55;
        runtime.sound(0x13, 0xff, 0x1800)?;
        runtime.blast(
            0x37d,
            [object.position[0], -0x0020_0000, object.position[2]],
        )?;
        world.effect_frames = 16;
        world.shake = 4;
        for _ in 0..8 {
            let model = 0x386 + (runtime.fragment_choice()? & 3) as i32;
            runtime.fragment(model, object.position)?;
        }
        world.script_locked = false;
    }
    for _ in 0..8 {
        runtime.particle(point, heading)?;
    }
    if contact[3] != 0 {
        runtime.sound(0x17, 0xc0, 0x1800)?;
    } else {
        runtime.sound(0x22, 0xff, 0x1800)?;
    }
    Ok(ExplosiveOutcome {
        hit: true,
        cleared_script_lock: broken,
    })
}
