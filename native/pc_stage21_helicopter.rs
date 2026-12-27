//! Stage 21 HELCOP2: 0041d580 and approach helper 0041d470.
//! Shared effects/contact/audio are explicit requests; RNG is supplied by the host.
use crate::pc_collision_math::{cos, enemy_angle_and_distance, sin};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HelicopterObject {
    pub model: i32,
    pub position: [i32; 3],
    pub heading: i16,
    pub pitch: i16,
    pub bank: i16,
    pub bob_angle: i16,
    pub attack_radius: i16,
    pub phase: i16,
    pub engine_channel: i16,
    pub attack_channel: i16,
    pub base_height: i16,
    pub passes: i16,
}
#[derive(Clone, Copy, Debug)]
pub struct HelicopterContext {
    pub stage_state: i32,
    pub tick: i32,
    /// Player X/Z in original signed 16.16 coordinates.
    pub player_position: [i32; 2],
    pub audio_volume: i32,
    pub audio_pan: i32,
    pub allocated_channel: i16,
    /// Result of the projectile's shared 00437800 contact query.
    pub projectile_contact: bool,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HelicopterRequest {
    Play {
        sound: u16,
        volume: u8,
        pitch: u16,
    },
    Volume {
        channel: i32,
        volume: u8,
        pan: i32,
    },
    Stop(i32),
    SetCameraTarget,
    ClearCameraTarget,
    Unlock,
    /// 0040f090(0x36f,x,0,z,0,0,0), followed by 00437800(x,z,record).
    /// The record has model499 and word+0x1c=-1; other bytes are unspecified.
    Projectile {
        x: i32,
        z: i32,
    },
    /// 0040f7f0 called with that same record only after a nonnegative query.
    ProjectileContact {
        x: i32,
        z: i32,
    },
}
fn aim(o: &HelicopterObject, target: [i32; 2], exe: &[u8]) -> Result<(i16, i32), String> {
    let a = enemy_angle_and_distance(
        exe,
        o.position[0] >> 16,
        o.position[2] >> 16,
        target[0],
        target[1],
    )?;
    Ok((a.angle_u16 as i16, a.approximate_distance))
}
/// 0041d470 returns the angle helper's pre-motion approximate distance.
pub fn approach(o: &mut HelicopterObject, target: [i32; 2], exe: &[u8]) -> Result<i32, String> {
    let (angle, distance) = aim(o, target, exe)?;
    let heading = i32::from(o.heading) >> 5;
    let delta = angle.wrapping_sub((heading << 5) as i16);
    if (-8192..=8192).contains(&delta) {
        let delta = i32::from(delta.clamp(-4096, 4096));
        let bank = i32::from(o.bank).wrapping_sub(delta.wrapping_add(i32::from(o.bank)) >> 4);
        let angle = (heading.wrapping_sub(bank >> 8) & 0x7ff) as usize;
        let desired = distance.wrapping_sub(3072).min(3072).wrapping_mul(4);
        let pitch = i32::from(o.pitch).wrapping_add(desired.wrapping_sub(i32::from(o.pitch)) >> 4);
        let speed = sin(exe, ((pitch >> 5) & 0x7ff) as usize)? >> 7;
        o.position[0] = o.position[0].wrapping_add(sin(exe, angle)?.wrapping_mul(speed));
        o.position[2] = o.position[2].wrapping_sub(cos(exe, angle)?.wrapping_mul(speed));
        o.heading = (angle << 5) as i16;
        o.bank = bank as i16;
        o.pitch = pitch as i16;
    } else {
        o.heading = o.heading.wrapping_add(delta >> 4);
    }
    Ok(distance)
}
fn bob(o: &mut HelicopterObject, exe: &[u8]) -> Result<(), String> {
    o.bob_angle = o.bob_angle.wrapping_add(32) & 0x7ff;
    o.position[1] = sin(exe, o.bob_angle as usize)?
        .wrapping_add(i32::from(o.base_height) << 12)
        .wrapping_shl(4);
    Ok(())
}
pub fn tick_helicopter(
    o: &mut HelicopterObject,
    c: HelicopterContext,
    exe: &[u8],
    mut rng: impl FnMut() -> u32,
) -> Result<Vec<HelicopterRequest>, String> {
    use HelicopterRequest::*;
    let mut out = Vec::new();
    if c.stage_state < 3 {
        return Ok(out);
    }
    if o.engine_channel == 0 {
        out.push(Play {
            sound: 0xf4,
            volume: 255,
            pitch: 0x1800,
        });
        o.engine_channel = c.allocated_channel.wrapping_add(1);
    } else {
        out.push(Volume {
            channel: i32::from(o.engine_channel) - 1,
            volume: c.audio_volume.wrapping_add(128).clamp(0, 255) as u8,
            pan: c.audio_pan,
        });
    }
    out.push(SetCameraTarget);
    let target = [c.player_position[0] >> 16, c.player_position[1] >> 16];
    match o.phase {
        0 => {
            if approach(o, target, exe)? < 3072 {
                o.phase = 1;
                o.bob_angle = 0;
                o.base_height = (o.position[1] >> 16) as i16;
            }
        }
        1 | 2 | 3 => {
            let phase = o.phase;
            let (angle, distance) = aim(o, target, exe)?;
            let desired = if phase == 3 {
                angle
            } else {
                angle.wrapping_add(8192)
            };
            let delta = desired.wrapping_sub(o.heading).clamp(-4096, 4096);
            // Phase2 consumes RNG even on odd ticks, before any projectile boundary.
            let spread = if phase == 2 { rng() & 0x200 } else { 0 };
            o.heading = o
                .heading
                .wrapping_add(delta >> if phase == 1 { 4 } else { 3 });
            if phase == 3 {
                let desired = distance.wrapping_sub(3072).min(3072).wrapping_mul(4);
                o.pitch = o
                    .pitch
                    .wrapping_add((desired.wrapping_sub(i32::from(o.pitch)) >> 4) as i16);
            } else {
                o.pitch = o.pitch.wrapping_sub(o.pitch >> 3);
            }
            bob(o, exe)?;
            if phase == 1 {
                if delta > -1024 && delta < 1024 {
                    o.phase = 2;
                    o.attack_radius = (distance >> 1) as i16;
                    out.push(Play {
                        sound: 0xb5,
                        volume: 255,
                        pitch: 0x1800,
                    });
                    o.attack_channel = c.allocated_channel.wrapping_add(1);
                }
            } else if phase == 3 {
                if delta > -1024 && delta < 1024 {
                    o.phase = 0;
                    o.position[1] = i32::from(o.base_height) << 16;
                }
            } else {
                if c.tick & 1 == 0 {
                    let shot_angle = ((i32::from(angle)
                        .wrapping_add(8192)
                        .wrapping_add(spread as i32)
                        .wrapping_sub(0x2100)
                        >> 5)
                        & 0x7ff) as usize;
                    let radius = i32::from(o.attack_radius);
                    let x = o.position[0]
                        .wrapping_add(sin(exe, shot_angle)?.wrapping_mul(radius).wrapping_mul(2));
                    let z = o.position[2]
                        .wrapping_sub(cos(exe, shot_angle)?.wrapping_mul(radius).wrapping_mul(2));
                    o.attack_radius = o.attack_radius.wrapping_add(128);
                    if i32::from(o.attack_radius) > distance.wrapping_add(distance >> 1) {
                        o.passes = o.passes.wrapping_add(1);
                        o.attack_radius = (distance >> 1) as i16;
                    }
                    out.push(Projectile { x, z });
                    if c.projectile_contact {
                        out.push(ProjectileContact { x, z });
                    }
                    if rng() & 3 == 0 {
                        let volume = ((rng() & 63) + 16) as u8;
                        let sound = ((rng() & 3) + 0x89) as u16;
                        out.push(Play {
                            sound,
                            volume,
                            pitch: 0x1880,
                        });
                    }
                }
                if distance > 4096 {
                    o.phase = 3;
                }
                if o.passes > 4 {
                    o.phase = 4;
                    out.push(Unlock);
                }
                if o.attack_channel != 0 && o.phase != 2 {
                    out.push(Stop(i32::from(o.attack_channel) - 1));
                }
            }
        }
        4 => {
            out.push(ClearCameraTarget);
            if approach(o, [0, 0x7000], exe)? < 3072 {
                o.model = 0x37;
                if o.attack_channel != 0 {
                    out.push(Stop(i32::from(o.attack_channel) - 1));
                }
                if o.engine_channel != 0 {
                    out.push(Stop(i32::from(o.engine_channel) - 1));
                }
            }
        }
        _ => {}
    }
    o.position[0] = o.position[0].clamp(-0x10100000, 0);
    Ok(out)
}
