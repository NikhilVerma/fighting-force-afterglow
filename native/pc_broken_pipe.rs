//! Original 40CE00 and 40CED0 broken-pipe callbacks.
use crate::pc_collision_math::sin;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrokenPipe {
    Aircraft { source_x_offset: i32, source_y: i32 },
    Lab,
}

impl BrokenPipe {
    pub fn from_model(model: i32) -> Option<Self> {
        Some(match model {
            0x325 => Self::Aircraft {
                source_x_offset: 48,
                source_y: -112,
            },
            0x327 => Self::Aircraft {
                source_x_offset: -48,
                source_y: -112,
            },
            0x329 | 0x32b => Self::Aircraft {
                source_x_offset: 0,
                source_y: -224,
            },
            0x19a => Self::Lab,
            _ => return None,
        })
    }

    pub const fn is_callback(address: u32) -> bool {
        matches!(address, 0x0040ce00 | 0x0040ced0)
    }
}

pub struct PipeState {
    pub position: [i32; 3],
    pub pitch: i16,
    pub impact_timer: i16,
    /// Source short +1E is the channel handle plus one. Zero is inactive.
    pub channel: Option<u32>,
}

pub trait Runtime {
    fn draw(&mut self) -> u32;
    fn start_loop(&mut self, id: i32, pitch: i32) -> u32;
    fn spatial(&mut self, point: [i32; 3]) -> Result<(u32, u32), String>;
    fn update_loop(&mut self, handle: u32, volume: u32, pan: u32);
    fn steam(&mut self, model: i32, position: [i32; 3], phase: Option<i16>);
}

fn emit(
    runtime: &mut impl Runtime,
    position: [i32; 3],
    model: i32,
    source_x_offset: i32,
    source_y: i32,
    phase: Option<i16>,
) {
    let [x, _, z] = position;
    // 40CE52 and 40CF65 sample Z first. X is a second caller
    // draw even if 40F090 subsequently finds the effect pool full.
    let z = z.wrapping_add(((runtime.draw() & 31) as i32 - 16) << 16);
    let x = x.wrapping_add((source_x_offset + (runtime.draw() & 31) as i32 - 16) << 16);
    runtime.steam(model, [x, source_y << 16, z], phase);
}

pub fn advance(
    exe: &[u8],
    kind: BrokenPipe,
    tick: u32,
    state: &mut PipeState,
    runtime: &mut impl Runtime,
) -> Result<(), String> {
    match kind {
        BrokenPipe::Aircraft {
            source_x_offset,
            source_y,
        } => {
            if tick & 3 == 0 {
                emit(
                    runtime,
                    state.position,
                    0x367,
                    source_x_offset,
                    source_y,
                    None,
                );
            }
            let timer = i32::from(state.impact_timer);
            let wave = sin(exe, ((timer & 7) << 8) as usize)?;
            let pitch = (wave * timer) >> 9;
            state.pitch = pitch as i16;
            state.position[1] = -sin(exe, ((pitch >> 5) & 1023) as usize)? << 8;
            if timer > 0 {
                state.impact_timer -= 1;
            }
        }
        BrokenPipe::Lab => {
            if let Some(handle) = state.channel {
                let (volume, pan) = runtime.spatial(state.position)?;
                runtime.update_loop(handle, volume.saturating_sub(128), pan);
            } else {
                let pitch = 0x1800 + (runtime.draw() & 0x3f) as i32;
                state.channel = Some(runtime.start_loop(0x9b, pitch));
            }
            if tick & 1 == 0 {
                let phase = ((32767 - sin(exe, ((tick & 255) * 4) as usize)?) >> 10) as i16;
                emit(runtime, state.position, 0x368, -96, -240, Some(phase));
            }
        }
    }
    Ok(())
}
