//! Jet/type48 flight callbacks from PC00402730/004028b0/00402910 and
//! engine wrapper004031c0. These are persistent gameplay fields, not an
//! emulated actor register/record. Native Body/heading remain their owners.
use crate::pc_collision_math::{cos, enemy_angle_and_distance, sin};

/// Original cached-pose local jetpack origin from the supplied PC executable.
pub fn thruster_local_offset(exe: &[u8]) -> Result<[i32; 3], String> {
    let mut point = [0; 3];
    for (axis, word) in point.iter_mut().enumerate() {
        let at = crate::pc_level_data::pe_offset(exe, 0x00460068 + axis as u32 * 4)?;
        *word = i32::from_le_bytes(exe.get(at..at + 4)
            .ok_or("short Jet local offset table")?.try_into().unwrap());
    }
    Ok(point)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JetFlight {
    pub forward_speed: i32,
    pub distance_error: i32,
    pub hover_until: i32,
    pub thruster_length: i32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JetMotion {
    pub position: [i32; 2],
    pub heading: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlightTarget {
    Player([i32; 2]),
    Item([i32; 2]),
    None,
}
///00402730 accepts source mode1 or4. Secondary-claim mode2 has no flight
///target and must call the shared ground planner rather than chase a player.
pub fn steer(
    exe: &[u8],
    flight: &mut JetFlight,
    motion: &mut JetMotion,
    target: FlightTarget,
) -> Result<Option<i32>, String> {
    let target = match target {
        FlightTarget::Player(p) | FlightTarget::Item(p) => p,
        FlightTarget::None => return Ok(None),
    };
    let bearing = enemy_angle_and_distance(
        exe,
        motion.position[0] >> 16,
        motion.position[1] >> 16,
        target[0] >> 16,
        target[1] >> 16,
    )?;
    let error = (bearing.angle_u16 as i16).wrapping_sub((motion.heading as i16).wrapping_mul(0x20));
    let heading = motion.heading as i16;
    motion.heading = (if error < -0x400 {
        heading.wrapping_sub(0x20)
    } else if error > 0x400 {
        heading.wrapping_add(0x20)
    } else {
        heading.wrapping_add(error >> 5)
    } as u16)
        & 0x7ff;
    let desired = bearing
        .approximate_distance
        .wrapping_sub(0x180)
        .min(0x180)
        .wrapping_mul(4);
    flight.distance_error = flight
        .distance_error
        .wrapping_add(desired.wrapping_sub(flight.distance_error) >> 3);
    let bank = ((flight.distance_error >> 5) & 0x7ff) as usize;
    flight.forward_speed = (sin(exe, bank)? >> 6).clamp(-0x30, 0x30);
    motion.position[0] = motion.position[0]
        .wrapping_add(sin(exe, usize::from(motion.heading))?.wrapping_mul(flight.forward_speed));
    motion.position[1] = motion.position[1]
        .wrapping_sub(cos(exe, usize::from(motion.heading))?.wrapping_mul(flight.forward_speed));
    Ok(Some(bearing.approximate_distance))
}
///The host owns real source playback; selection may change action/finished.
///Keeping reads live preserves00402910's second branch after selectingFE.
pub trait FlightHost {
    type Error;
    fn action(&self) -> i32;
    fn finished(&self) -> bool;
    fn select(&mut self, slot: u16) -> Result<(), Self::Error>;
    fn ground_plan(&mut self) -> Result<(), Self::Error>;
}
pub fn takeoff<H: FlightHost>(
    flight: &mut JetFlight,
    tick: i32,
    host: &mut H,
) -> Result<(), H::Error> {
    flight.thruster_length = 0x390000;
    if host.finished() {
        flight.hover_until = tick.wrapping_add(20);
        host.select(0x10a)?;
    }
    Ok(())
}
///00402910 after the synchronous homing step. None is the exact no-target
///return from00402730; the caller must complete ground_plan before returning.
pub fn flight_action<H: FlightHost>(
    flight: &mut JetFlight,
    tick: i32,
    distance: Option<i32>,
    host: &mut H,
) -> Result<(), H::Error> {
    if distance.is_none_or(|value| value < 0) {
        return host.ground_plan();
    }
    if flight.distance_error > 0x100 {
        flight.thruster_length = 0x590000;
        if host.action() == 0xff && host.finished() {
            host.select(0xfe)?;
        }
        match host.action() {
            0xfe if host.finished() => host.select(0xfe)?,
            0x100 | 0x103 if host.finished() => host.select(0xff)?,
            0x101 | 0x102 if host.finished() => host.select(0x103)?,
            0x10a => host.select(0xff)?,
            _ => {}
        }
        flight.hover_until = tick.wrapping_add(20);
    } else if flight.distance_error < -0x140 {
        flight.thruster_length = 0x290000;
        match host.action() {
            0xfe | 0xff if host.finished() => host.select(0x100)?,
            0x100 | 0x103 if host.finished() => host.select(0x102)?,
            0x101 | 0x102 if host.finished() => host.select(0x101)?,
            0x10a => host.select(0x102)?,
            _ => {}
        }
        flight.hover_until = tick.wrapping_add(20);
    } else {
        flight.thruster_length = 0x90000;
        match host.action() {
            0xfe | 0xff if host.finished() => host.select(0x100)?,
            0x100 | 0x103 if host.finished() => host.select(0x10a)?,
            0x101 | 0x102 if host.finished() => host.select(0x103)?,
            0x10a => {
                if flight.hover_until <= tick {
                    host.select(0x10c)?;
                } else if host.finished() {
                    host.select(0x10a)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineMix {
    pub gain: i32,
    pub pan: i32,
    pub frequency: i32,
}
///004031c0 stores intensity before requesting spatial gain/pan. The ordinary
///controller must run only after applying UpdateChannel then Frequency.
pub fn engine_mix<E>(
    intensity: &mut i32,
    action: i32,
    spatial: impl FnOnce() -> Result<(i32, i32), E>,
) -> Result<EngineMix, E> {
    let rising = matches!(
        action,
        0x101 | 0x102 | 0xfe | 0xff | 0x10a | 0x10b | 0x1f | 3
    );
    *intensity = intensity
        .wrapping_add(if rising { 16 } else { -16 })
        .clamp(64, 192);
    let (gain, pan) = spatial()?;
    Ok(EngineMix {
        gain: gain.wrapping_mul(*intensity) >> 8,
        pan,
        frequency: intensity.wrapping_mul(8).wrapping_add(0x1400),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JetTrail {
    pub position: [i32; 3],
    pub delta: [i32; 3],
}
pub trait ThrustHost: FlightHost {
    fn events(&self) -> u32;
    fn flags(&self) -> u32;
    ///00402b80 consumes the cached pre-controller jetpack matrix. Zero span
    ///uses the flight state's changing thruster length; burst spans are fixed.
    fn sample_thrusters(&mut self, span: i32) -> Result<[JetTrail; 2], Self::Error>;
    fn trail(&mut self, model: i32, trail: JetTrail) -> Result<(), Self::Error>;
    fn sound(&mut self, id: i32, volume: i32, pitch: i32);
    fn jump_event(&mut self) -> Result<(), Self::Error>;
}
///00433780's type48 prelude runs before grace/death/ordinary combat.
pub fn idle_thrusters<H: ThrustHost>(host: &mut H) -> Result<(), H::Error> {
    if host.flags() & 2 == 0 {
        let points = host.sample_thrusters(0)?;
        for point in points {
            host.trail(0x36b, point)?;
        }
    }
    Ok(())
}
///00402dd0 raw action1f. Event words are captured once, while actor flags
///and animation completion are read after synchronous callback mutations.
pub fn burst<H: ThrustHost>(flight: &mut JetFlight, host: &mut H) -> Result<(), H::Error> {
    let events = host.events();
    if events & 0x1000 != 0 {
        if events & 0x800 == 0 {
            host.sound(0xbc, 0xff, 0x1800);
        } else {
            host.jump_event()?;
        }
    }
    if events & 0xe000 == 0 {
        flight.thruster_length = 0x590000;
    } else {
        flight.thruster_length = 0xc90000;
        if host.flags() & 2 == 0 {
            let points = host.sample_thrusters(0x28000)?;
            for (mask, point) in [(0x2000, points[0]), (0x4000, points[1])] {
                if events & mask != 0 {
                    host.trail(0x36c, point)?;
                    host.trail(
                        0x36c,
                        JetTrail {
                            position: point.position,
                            delta: [
                                point.delta[0].wrapping_mul(2),
                                point.delta[1],
                                point.delta[2].wrapping_mul(2),
                            ],
                        },
                    )?;
                }
            }
            if events & 0x8000 != 0 {
                let points = host.sample_thrusters(0x18000)?;
                for point in points {
                    host.trail(0x36d, point)?;
                }
            }
        }
    }
    if host.finished() {
        flight.thruster_length = 0x90000;
        host.ground_plan()?;
    }
    Ok(())
}
