//! Animation root movement in world units, using the PC's measured step math.
use super::content::RootStep;
use bevy::prelude::*;
use fighting_force_pc_core::pc_collision_math;
use std::path::Path;

const FIXED_PER_METRE: f64 = 256.0 * 65536.0;

#[derive(Resource)]
pub struct MotionMath {
    sine: Vec<i32>,
    cosine: Vec<i32>,
}

impl MotionMath {
    pub fn from_pc(game_root: &Path) -> Result<Self, String> {
        let executable = fighting_force_pc_core::pc_assets::installed_image(game_root)?;
        let sine = (0..2048)
            .map(|angle| pc_collision_math::sin(&executable, angle))
            .collect::<Result<Vec<_>, _>>()?;
        let cosine = (0..2048)
            .map(|angle| pc_collision_math::cos(&executable, angle))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self { sine, cosine })
    }

    /// `00438670` rotates the prior ADT frame's root by the actor heading.
    /// The packed 16.16 arithmetic ends here; callers receive metres.
    pub fn displacement(&self, step: RootStep, heading: u16) -> Vec2 {
        let index = usize::from(heading & 0x7ff);
        let sin = self.sine[index];
        let cos = self.cosine[index];
        let x = cos
            .wrapping_mul(step.lateral)
            .wrapping_add(sin.wrapping_mul(step.forward));
        let z = sin
            .wrapping_mul(step.lateral)
            .wrapping_sub(cos.wrapping_mul(step.forward));
        Vec2::new(
            (f64::from(x) / FIXED_PER_METRE) as f32,
            (f64::from(z) / FIXED_PER_METRE) as f32,
        )
    }

    /// Source table values for motion that is already expressed in the PC's
    /// fixed position units. Keep the table lookup at this content boundary.
    pub fn sine_cosine(&self, heading: u16) -> (i32, i32) {
        let index = usize::from(heading & 0x7ff);
        (self.sine[index], self.cosine[index])
    }
}
