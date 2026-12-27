//! Response20 wall gate, PC0043f1e0. Shared allocators run synchronously.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Collision {
    pub hits_minus_one: i16,
    pub code: i16,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Gate {
    pub model: i32,
    pub position: [i32; 3],
    pub impact_timer: i16,
    pub timer_1a: i16,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Effects {
    pub frames: i32,
    pub shake: i32,
}

pub trait Runtime {
    type Error;
    fn impact(&mut self, model: i32, point: [i32; 3]) -> Result<(), Self::Error>;
    fn sound(&mut self, id: i32, volume: i32, pitch: i32) -> Result<(), Self::Error>;
    fn random_word(&mut self) -> Result<u32, Self::Error>;
    ///0040f2b0, including any allocation-dependent RNG before the next call.
    fn fragment(&mut self, model: i32, point: [i32; 3], heading: i16) -> Result<(), Self::Error>;
    ///00431310 shared item allocation; failure does not stop later attempts.
    fn part(&mut self, model: i32, point: [i32; 3], heading: i16) -> Result<(), Self::Error>;
}

pub fn hit<R: Runtime>(
    collision: Option<&mut Collision>,
    gate: Option<&mut Gate>,
    point: Option<[i32; 3]>,
    bonus: Option<&mut i16>,
    effects: &mut Effects,
    runtime: &mut R,
) -> Result<bool, R::Error> {
    let (Some(collision), Some(gate), Some(point)) = (collision, gate, point) else {
        return Ok(false);
    };
    gate.impact_timer = 8;
    runtime.impact(0x361, point)?;
    runtime.sound(0x86, 0xa0, 0x1800)?;
    collision.hits_minus_one = collision.hits_minus_one.wrapping_sub(1);
    if collision.hits_minus_one >= 0 {
        return Ok(true);
    }
    if let Some(bonus) = bonus {
        *bonus = bonus.wrapping_add(1);
    }
    runtime.sound(0x75, 0xff, 0x1800)?;
    runtime.sound(0x13, 0x60, 0x1800)?;
    collision.hits_minus_one = 0;
    collision.code = 0;
    gate.model = 0x37;
    gate.impact_timer = 0;
    gate.timer_1a = 0;
    effects.frames = 8;
    effects.shake = 4;
    let [x, _, z] = gate.position;
    for (count, heading) in [(8, 0), (4, 0x400)] {
        for _ in 0..count {
            let y = -((runtime.random_word()? & 0x7f) as i32).wrapping_shl(16);
            let offset = ((runtime.random_word()? & 0x1ff) as i32 - 0x100).wrapping_shl(16);
            let model = 0x38a + (runtime.random_word()? & 3) as i32;
            runtime.fragment(model, [x.wrapping_add(offset), y, z], heading)?;
        }
    }
    for row in 0..3 {
        for (column, offset) in [-0x02000000_i32, -0x00c00000, 0x00c00000, 0x02000000]
            .into_iter()
            .enumerate()
        {
            runtime.part(
                0x2f6 + row * 4 + column as i32,
                [
                    x,
                    (-0x02000000_i32).wrapping_add(row * 0x01000000),
                    z.wrapping_add(offset),
                ],
                0,
            )?;
        }
    }
    Ok(true)
}
