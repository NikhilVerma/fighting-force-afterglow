//! PC held-item projectile walk from FFORCE.EXE 0040de60 and 0040e290.
//!
//! The world owns collision and impact callbacks. Keeping those operations
//! explicit lets a stage provide its own records without embedding PC addresses.

use crate::pc_collision_math::{cos, sin};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Projectile {
    pub model: i32,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub heading: u16,
    pub owner: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Impact {
    Map { record: i32, x: i32, z: i32 },
    Actor { actor: i32, x: i32, z: i32 },
}

pub trait ProjectileWorld {
    fn map_collision(&mut self, x: i32, z: i32) -> Result<i32, String>;
    fn actor_collision(&mut self, x: i32, z: i32, projectile: &Projectile) -> Result<i32, String>;
    fn impact(&mut self, impact: Impact, projectile: &Projectile) -> Result<(), String>;
    /// 0040de60 requests model 0x37e for non-projectile-family impacts.
    fn spawn_impact_effect(&mut self, x: i32, y: i32, z: i32) -> Result<(), String>;
}

fn is_projectile_family(model: i32) -> bool {
    (0x1f3..=0x1f9).contains(&model)
}

/// Walk one PC ray. A miss leaves x/z at the position after the 64th advance.
pub fn trace_ray<W: ProjectileWorld>(
    exe: &[u8], projectile: &mut Projectile, world: &mut W,
) -> Result<bool, String> {
    let angle = ((projectile.heading >> 5) & 0x7ff) as usize;
    let step_x = sin(exe, angle)?.wrapping_mul(0x80);
    let step_z = cos(exe, angle)?.wrapping_mul(-0x80);
    for _ in 0..64 {
        let record = world.map_collision(projectile.x, projectile.z)?;
        if record >= 0 {
            if !is_projectile_family(projectile.model) {
                world.spawn_impact_effect(projectile.x, projectile.y, projectile.z)?;
            }
            world.impact(Impact::Map { record, x: projectile.x, z: projectile.z }, projectile)?;
            return Ok(true);
        }
        let actor = world.actor_collision(projectile.x, projectile.z, projectile)?;
        if actor >= 0 && actor != i32::from(projectile.owner) {
            if !is_projectile_family(projectile.model) {
                world.spawn_impact_effect(projectile.x, projectile.y, projectile.z)?;
            }
            world.impact(Impact::Actor { actor, x: projectile.x, z: projectile.z }, projectile)?;
            return Ok(true);
        }
        projectile.x = projectile.x.wrapping_add(step_x);
        projectile.z = projectile.z.wrapping_add(step_z);
    }
    Ok(false)
}

/// 0040e290 retries a miss at -0x180 and then +0x180 from the initial heading.
/// The caller supplies the PC hand point Y and actor center X/Z.
pub fn fire_three_rays<W: ProjectileWorld>(
    exe: &[u8], mut projectile: Projectile, world: &mut W,
) -> Result<Vec<Projectile>, String> {
    let origin = (projectile.x, projectile.z);
    let initial_heading = projectile.heading;
    let mut attempts = Vec::with_capacity(3);
    for offset in [0u16, 0xfe80, 0x0180] {
        projectile.x = origin.0;
        projectile.z = origin.1;
        projectile.heading = initial_heading.wrapping_add(offset);
        let hit = trace_ray(exe, &mut projectile, world)?;
        attempts.push(projectile);
        if hit { break; }
    }
    Ok(attempts)
}
