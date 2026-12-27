//! Model-720/721/722 object updates and draws: PC `0040bff0`,
//! `0040c0c0`, `0044c230`, and `0044c2a0`.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShellMotionState {
    pub model: i32,
    pub position: [i32; 3],
    pub heading: i16,           // +0x10
    pub roll_angle: i16,        // +0x12
    pub pitch_angle: i16,       // +0x14
    pub pitch_target: i16,      // +0x16
    pub roll_target: i16,       // +0x1a
    pub phase: i16,             // +0x1c
    pub channel_plus_one: i16,  // +0x1e
    pub sound_timer: i16,       // +0x20
    pub following_heading: i16, // +0x34
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShellMotionWorld {
    pub effect_flag: i32,
} // 00c6d2ac

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UpdateKind {
    Ordinary,
    Broken,
}

pub fn update_for_model(model: i32) -> Option<UpdateKind> {
    match model {
        0x2d0 | 0x2d1 => Some(UpdateKind::Ordinary),
        0x2d2 => Some(UpdateKind::Broken),
        _ => None,
    }
}

pub trait ShellMotionRuntime {
    type Error;
    fn stop_channel(&mut self, zero_based_handle: i32) -> Result<(), Self::Error>;
    fn set_frequency(&mut self, zero_based_handle: i32, frequency: u32) -> Result<(), Self::Error>;
    /// Existing `pc_car_body_update_debris::spawn_phase_two_debris` performs
    /// the 48 effect requests, sharing the caller's pool and RNG stream.
    fn phase_two_debris(&mut self, position: [i32; 3], heading: i16) -> Result<(), Self::Error>;
}

fn wobble(target: &mut i16, angle: &mut i16, limit: i16) {
    let delta = -(i32::from(*target) + i32::from(*angle)) >> 3;
    *target = (i32::from(*target).wrapping_add(delta)) as i16;
    *angle = angle.wrapping_add(*target >> 2).clamp(-limit, limit);
}

pub fn tick<R: ShellMotionRuntime>(
    state: &mut ShellMotionState,
    kind: UpdateKind,
    world: &mut ShellMotionWorld,
    runtime: &mut R,
) -> Result<(), R::Error> {
    wobble(&mut state.roll_target, &mut state.roll_angle, 0x400);
    wobble(&mut state.pitch_target, &mut state.pitch_angle, 0x600);
    if state.sound_timer > 0 {
        state.sound_timer -= 1;
        if state.sound_timer == 0 {
            runtime.stop_channel(i32::from(state.channel_plus_one) - 1)?;
            state.channel_plus_one = 0;
        }
    }
    if state.model == 0x2d0 {
        state.heading = state.heading.wrapping_add(0x100);
        state.following_heading = state.following_heading.wrapping_add(0x100);
    }
    if kind == UpdateKind::Broken {
        if state.phase == 0 {
            state.sound_timer = 0x1800;
        }
        if state.channel_plus_one > 0 {
            let handle = i32::from(state.channel_plus_one) - 1;
            runtime.set_frequency(handle, 0x1800)?;
            state.sound_timer = state.sound_timer.wrapping_sub(0x10);
            if state.sound_timer < 0x1000 {
                runtime.stop_channel(handle)?;
                state.channel_plus_one = 0;
            }
        }
        if state.phase == 2 {
            world.effect_flag = 8;
            runtime.phase_two_debris(state.position, state.heading)?;
        }
        if state.phase < 4 {
            state.phase = state.phase.wrapping_add(1);
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DrawKind {
    Ordinary,
    Broken,
}

pub fn draw_for_model(model: i32) -> Option<DrawKind> {
    match model {
        0x2d0 | 0x2d1 => Some(DrawKind::Ordinary),
        0x2d2 => Some(DrawKind::Broken),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DrawPose {
    pub model: i32,
    pub translation_y: i32,
    pub heading: i16,
    pub pitch_angle: i16,
    pub roll_angle: i16,
}

/// Draw callbacks rotate +0x10, translate Y, rotate +0x14 then +0x12.
/// `0044c2a0` clears impact targets before issuing its draw commands.
pub fn draw_pose<E>(
    state: &mut ShellMotionState,
    kind: DrawKind,
    mut sine: impl FnMut(i32) -> Result<i16, E>,
) -> Result<DrawPose, E> {
    let translation_y = if kind == DrawKind::Broken {
        let index = i32::from(state.phase).min(2).wrapping_mul(256);
        let wave = i32::from(sine(index)?);
        state.roll_target = 0;
        state.pitch_target = 0;
        (0x28 - (wave.wrapping_mul(0x50) >> 16)).wrapping_shl(16)
    } else {
        0x28_0000
    };
    Ok(DrawPose {
        model: state.model,
        translation_y,
        heading: state.heading,
        pitch_angle: state.pitch_angle,
        roll_angle: state.roll_angle,
    })
}
