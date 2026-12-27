//!40B100 window shards,40B1D0 papers and40D1E0 island fragments. Actual item owns XYZ/heading;
//!these states own only the selected callback's angles, spin and velocity.
use crate::pc_collision_math::{cos, sin};
#[path = "pc_rigid_part.rs"]
mod rigid_part;
pub use rigid_part::{RigidPart, RigidPartKind};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowShard {
    pub pitch: i16,
    pub roll: i16,
    pub pitch_spin: i16,
    pub roll_spin: i16,
    pub travel_speed: i16,
    pub vertical_speed: i16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Paper {
    pub pitch: i16,
    pub roll: i16,
    pub phase: u16,
    pub forward_speed: i16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneDebris {
    Island {
        pitch: i16,
        motion: crate::pc_island_fragment::Motion,
    },
    Window(WindowShard),
    Paper(Paper),
    Rigid { kind: RigidPartKind, motion: RigidPart },
}
pub struct Pose<'a> {
    pub x: &'a mut i32,
    pub y: &'a mut i32,
    pub z: &'a mut i32,
    pub heading: &'a mut i16,
}
impl SceneDebris {
    pub fn for_callback(callback: u32) -> Option<Self> {
        match callback {
            0x40d1e0 => Some(Self::Island {
                pitch: 0,
                motion: Default::default(),
            }),
            0x40b100 => Some(Self::Window(WindowShard::default())),
            0x40b1d0 => Some(Self::Paper(Paper::default())),
            _ => RigidPartKind::for_callback(callback).map(|kind| Self::Rigid {
                kind,
                motion: RigidPart::default(),
            }),
        }
    }
    pub fn callback(&self) -> u32 {
        match self {
            Self::Island { .. } => 0x40d1e0,
            Self::Window(_) => 0x40b100,
            Self::Paper(_) => 0x40b1d0,
            Self::Rigid { kind, .. } => kind.callback(),
        }
    }
    ///Pool host must allocate this smoke before borrowing the row for motion.
    pub fn emits_smoke(&self) -> bool {
        matches!(self,Self::Island{motion,..}if motion.emits_smoke())
    }
    pub fn angles(&self) -> [i16; 2] {
        match self {
            Self::Island { pitch, .. } => [*pitch, 0],
            Self::Window(s) => [s.pitch, s.roll],
            Self::Paper(s) => [s.pitch, s.roll],
            Self::Rigid { motion, .. } => [motion.pitch, motion.roll],
        }
    }
}
pub fn advance(
    exe: &[u8],
    model: i32,
    state: &mut SceneDebris,
    p: Pose<'_>,
    mut random: impl FnMut() -> u32,
) -> Result<bool, String> {
    match state {
        SceneDebris::Island { pitch, motion } => {
            let mut position = [*p.x, *p.y, *p.z];
            crate::pc_island_fragment::advance(
                exe,
                &mut position,
                *p.heading as u16,
                pitch,
                motion,
                || Ok(random()),
            )?;
            *p.x = position[0];
            *p.y = position[1];
            *p.z = position[2];
            Ok(false)
        }
        SceneDebris::Window(s) => {
            if s.roll_spin == 0 {
                s.pitch_spin = ((random() & 2047) + 512) as i16;
                s.roll_spin = ((random() & 511) + 128) as i16;
                s.travel_speed = -256;
                *p.heading = ((p.x.wrapping_neg() >> 19) & 2047) as i16;
                s.vertical_speed = (random() & 63) as i16;
            }
            let angle = usize::try_from(*p.heading)
                .map_err(|_| "window debris heading is outside verified source lookup")?;
            if angle >= 2048 {
                return Err("window debris heading is outside verified source lookup".into());
            }
            *p.x =
                p.x.wrapping_add(sin(exe, angle)?.wrapping_mul(i32::from(s.travel_speed)) >> 1);
            *p.z =
                p.z.wrapping_sub(cos(exe, angle)?.wrapping_mul(i32::from(s.travel_speed)) >> 1);
            s.roll = s.roll.wrapping_add(s.roll_spin);
            s.pitch = s.pitch.wrapping_add(s.pitch_spin);
            if s.vertical_speed > -256 {
                s.vertical_speed = s.vertical_speed.wrapping_sub(3)
            }
            *p.y =
                p.y.wrapping_add(i32::from(s.vertical_speed).wrapping_mul(-0x8000));
            Ok(*p.y > 0x2000000)
        }
        SceneDebris::Rigid { kind, motion } => {
            rigid_part::advance(exe, model, *kind, motion, p, random)
        }
        SceneDebris::Paper(s) => {
            if s.phase == 0 {
                s.phase = random() as u16;
                s.pitch = random() as i16;
                s.roll = random() as i16;
                s.forward_speed = 32;
            }
            s.pitch = s.pitch.wrapping_add(0x460);
            s.roll = s.roll.wrapping_add(0x720);
            *p.z =
                p.z.wrapping_add(i32::from(s.forward_speed).wrapping_shl(16));
            *p.y =
                p.y.wrapping_add(sin(exe, usize::from(s.phase & 511) * 4)?.wrapping_mul(-16));
            if *p.y > 0 {
                *p.y = 0
            }
            s.phase = s.phase.wrapping_add(1);
            s.forward_speed = s.forward_speed.wrapping_add(1);
            Ok(*p.z > 0x40000000)
        }
    }
}
