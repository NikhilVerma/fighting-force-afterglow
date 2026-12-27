//! Rigid loose parts advanced in the original ascending free-item pass.
use super::Pose;
use crate::{
    pc_collision_math::{cos, sin},
    pc_scene_matrix::SceneMatrix,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RigidPartKind {
    Gate,
    Panel,
    Wall,
}

impl RigidPartKind {
    pub const fn callback(self) -> u32 {
        match self {
            Self::Gate => 0x40b880,
            Self::Panel => 0x40bb00,
            Self::Wall => 0x41e560,
        }
    }

    pub fn for_callback(callback: u32) -> Option<Self> {
        match callback {
            0x40b880 => Some(Self::Gate),
            0x40bb00 => Some(Self::Panel),
            0x41e560 => Some(Self::Wall),
            _ => None,
        }
    }

    fn corners(self, model: i32) -> [[i32; 3]; 4] {
        let (half_y, extent) = match (self, model) {
            (Self::Panel, 0x15e..) => (0x50_0000, 0x80_0000),
            _ => (0x5c_0000, 0x60_0000),
        };
        let samples = [
            (extent, -half_y),
            (extent, half_y),
            (-extent, -half_y),
            (-extent, half_y),
        ];
        samples.map(|(across, y)| {
            if self == Self::Gate {
                [across, y, 0]
            } else {
                [0, y, across]
            }
        })
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RigidPart {
    pub pitch: i16,
    pub roll: i16,
    pub pitch_spin: i16,
    pub roll_spin: i16,
    pub speed: i16,
    pub rise: i16,
    pub initialized: bool,
    pub retirement: i16,
}

pub(super) fn advance(
    exe: &[u8],
    model: i32,
    kind: RigidPartKind,
    state: &mut RigidPart,
    p: Pose<'_>,
    mut random: impl FnMut() -> u32,
) -> Result<bool, String> {
    let gate = kind == RigidPartKind::Gate;
    if !state.initialized {
        state.initialized = true;
        let first_spin = ((random() & 0xfff) + 0x87) as i16;
        let second_spin = ((random() & 0xfff) + 0x87) as i16;
        // The first word is roll in all three callbacks, in different
        // source row shorts. Gate roll spin lives at +1E, panel at +16.
        (state.pitch_spin, state.roll_spin) = (second_spin, first_spin);
        *p.heading = p
            .heading
            .wrapping_sub(0x800)
            .wrapping_add((random() & 0xfff) as i16);
        state.rise = ((random() & 0xf) + 0x20) as i16;
        state.speed = ((random() & 0x3f) + 0x40) as i16;
    }

    let mut angle = (*p.heading as u16 as usize >> 5) & 0x7ff;
    if !gate {
        angle = (angle + 0x200) & 0x7ff;
        if *p.x < 0 {
            angle ^= 0x400;
        }
    }
    *p.x =
        p.x.wrapping_add(sin(exe, angle)? * i32::from(state.speed) >> 1);
    *p.z =
        p.z.wrapping_sub(cos(exe, angle)? * i32::from(state.speed) >> 1);
    state.speed = state.speed.wrapping_sub(2).max(0);
    *p.y = p.y.wrapping_add(i32::from(state.rise) * -0x8000);
    state.rise = state.rise.wrapping_sub(8);

    let mut matrix = SceneMatrix::identity();
    matrix.rotate_x(exe, 0x8000)?;
    matrix.rotate_y(exe, i32::from(*p.heading))?;
    matrix.rotate_x(exe, i32::from(state.pitch))?;
    matrix.rotate_z(exe, i32::from(state.roll))?;
    let floor = -kind
        .corners(model)
        .map(|corner| matrix.transform_fixed(corner)[1])
        .into_iter()
        .max()
        .unwrap_or(0)
        .max(0);

    if *p.y >= floor {
        *p.y = floor;
        if gate {
            if state.pitch_spin != 0 {
                state.retirement = -1;
            }
            state.pitch = state
                .pitch
                .wrapping_add(0x4000_i16.wrapping_sub(state.pitch) >> 1);
            state.roll = state
                .roll
                .wrapping_add((-i32::from(state.roll) >> 1) as i16);
        } else {
            state.roll = state
                .roll
                .wrapping_add(0x4000_i16.wrapping_sub(state.roll) >> 1);
            state.pitch = state
                .pitch
                .wrapping_add((-i32::from(state.pitch) >> 1) as i16);
        }
        state.pitch_spin = 0;
        state.roll_spin = 0;
        state.rise = 0;
    }
    state.pitch = state.pitch.wrapping_add(state.pitch_spin);
    state.roll = state.roll.wrapping_add(state.roll_spin);
    if state.retirement < 0 {
        state.retirement = state.retirement.wrapping_sub(1);
    }
    Ok(gate && state.retirement < -0x3c)
}
