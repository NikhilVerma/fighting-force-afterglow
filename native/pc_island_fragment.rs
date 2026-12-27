//!40D1E0 motion; allocation smoke is an earlier operation owned by the pool host.
use crate::pc_collision_math::{cos, sin};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Motion {
    pub fall_speed: i16,
    pub horizontal_speed: i16,
}
impl Motion {
    pub fn emits_smoke(self) -> bool {
        self.fall_speed as u16 & 0x3f == 0
    }
}
///The caller emits431160 smoke before calling this function; only then may
///initial speed draw53610. Position/heading/pitch stay with the actual item.
pub fn advance(
    exe: &[u8],
    position: &mut [i32; 3],
    heading: u16,
    pitch: &mut i16,
    motion: &mut Motion,
    mut initial_word: impl FnMut() -> Result<u32, String>,
) -> Result<(), String> {
    let angle = (heading >> 5) as usize & 0x7ff;
    if motion.fall_speed == 0 {
        motion.horizontal_speed = ((initial_word()? & 0x1f) + 0x100) as i16;
    }
    let speed = i32::from(motion.horizontal_speed);
    position[0] = position[0].wrapping_add(sin(exe, angle)?.wrapping_mul(speed) >> 3);
    motion.fall_speed = motion.fall_speed.wrapping_add(0x20);
    *pitch = pitch.wrapping_add(motion.fall_speed >> 1).min(0x5000);
    position[2] = position[2].wrapping_sub(cos(exe, angle)?.wrapping_mul(speed) >> 3);
    position[1] = position[1].wrapping_add(i32::from(motion.fall_speed).wrapping_mul(0x200));
    if position[1] > -0x2600000 {
        position[1] = -0x2600000;
        *pitch = 0x5000;
    }
    motion.horizontal_speed = motion.horizontal_speed.wrapping_sub(0x10).max(0);
    Ok(())
}
