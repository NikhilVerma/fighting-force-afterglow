//! PC TAXI callback 0041e770, isolated from the stage scheduler and renderer.
use crate::pc_collision_math::{cos, sin};

#[derive(Clone, Copy, Debug)]
pub struct TaxiObject {
    pub position: [i32; 3],
    pub heading: i16,
    pub pitch: i16,
    pub start_tick: i16,
    pub skid_channel: i16,
    pub engine_channel: i16,
}
#[derive(Clone, Copy, Debug)]
pub struct TaxiContext {
    pub tick: i32,
    pub stage_state: i32,
    pub script_locked: bool,
    /// Result of 004041a0(0xec000000), only consulted at the start gate.
    pub gate_blocked: bool,
    /// Results of the shared positional audio boundary 00420ca0.
    pub audio_volume: i32,
    pub audio_pan: i32,
    /// Return channel from the shared 00442600 mixer allocator.
    pub allocated_channel: i16,
    /// Index of the first source object with model 0xa2, if present.
    pub break_target: Option<usize>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TaxiRequest {
    AdvanceStage {
        from: i32,
        to: i32,
    },
    Pitch {
        channel: i32,
        value: i32,
    },
    Volume {
        channel: i32,
        volume: u8,
        pan: i32,
    },
    Play {
        sound: u16,
        volume: u8,
        pitch: u16,
    },
    Stop(i32),
    /// Two 0x367 effects: transform (+/-128,0,256) using the shared
    /// matrix stack (X=0, Z=0x8000, Y=heading); position.y += 0x30000.
    WheelDust {
        position: [i32; 3],
        heading: i16,
    },
    /// At age 90 the first 0xa2 object becomes 0xa3. Shared effect system
    /// emits nine 0x367 effects at x offsets -64..64 step 16, y minus
    /// (next RNG & 0x17f), z minus 383, all in 16.16 coordinates.
    BreakTarget {
        index: usize,
        timer: i32,
        state: i32,
    },
    /// Two 0x367 effects; each consumes RNG for z then x (mask 31),
    /// y = position.y - 0x600000. No collision call follows.
    SettledDust {
        position: [i32; 3],
    },
    /// Shared 00409210 boundary; host selects the first control whose
    /// object matches and kind is 1, or the end pointer when absent.
    Collision,
}

pub fn tick_taxi(
    object: &mut TaxiObject,
    context: TaxiContext,
    exe: &[u8],
) -> Result<Vec<TaxiRequest>, String> {
    use TaxiRequest::*;
    let mut out = Vec::new();
    let age = context.tick.wrapping_sub(i32::from(object.start_tick));
    if object.engine_channel > 0 {
        let channel = i32::from(object.engine_channel) - 1;
        let mut volume = context.audio_volume;
        if age > 0 {
            out.push(Pitch {
                channel,
                value: (age >> 3).wrapping_mul(8).wrapping_add(0x1900),
            });
            if age < 65 {
                volume = volume.wrapping_mul(age) >> 6;
            }
        }
        out.push(Volume {
            channel,
            volume: volume.wrapping_sub(80).clamp(0, 255) as u8,
            pan: context.audio_pan,
        });
    }
    if object.start_tick == -1 {
        if !context.script_locked || context.stage_state != 1 || context.gate_blocked {
            out.push(Collision);
            return Ok(out);
        }
        object.start_tick = context.tick as i16;
        object.engine_channel = context.allocated_channel.wrapping_add(1);
        out.push(Play {
            sound: 0x85,
            volume: 0,
            pitch: 0x1900,
        });
        out.push(AdvanceStage {
            from: context.stage_state,
            to: context.stage_state.wrapping_add(1),
        });
    }
    if age < 10 {
        return Ok(out);
    }
    if age < 90 {
        let (turn, speed) = if age < 40 {
            (0, 128)
        } else if age < 70 {
            (192, 160)
        } else if age < 80 {
            (-1536, 192)
        } else {
            (-128, 256)
        };
        object.heading = object.heading.wrapping_add(turn);
        let angle = ((i32::from(object.heading) >> 5) & 0x7ff) as usize;
        object.position[0] = object.position[0].wrapping_sub(sin(exe, angle)?.wrapping_mul(speed));
        object.position[2] = object.position[2].wrapping_add(cos(exe, angle)?.wrapping_mul(speed));
        if age == 69 {
            object.skid_channel = context.allocated_channel.wrapping_add(1);
            out.push(Play {
                sound: 0x84,
                volume: 255,
                pitch: 0x1600,
            });
        }
        if age >= 70 && age & 1 != 0 {
            out.push(WheelDust {
                position: object.position,
                heading: object.heading,
            });
        }
    } else if age < 107 {
        if age == 90 {
            for channel in [&mut object.skid_channel, &mut object.engine_channel] {
                if *channel != 0 {
                    out.push(Stop(i32::from(*channel) - 1));
                    *channel = 0;
                }
            }
            if let Some(index) = context.break_target {
                out.push(Play {
                    sound: 0x87,
                    volume: 255,
                    pitch: 0x1800,
                });
                out.push(BreakTarget {
                    index,
                    timer: 16,
                    state: 4,
                });
            }
        }
        let (base, shift, height_shift) = if age < 98 { (90, 4, 9) } else { (98, 5, 8) };
        object.pitch = -((sin(exe, ((age - base) * 128) as usize)? as i16) >> shift);
        object.position[1] = (i32::from(object.pitch) & !63).wrapping_shl(height_shift);
    } else {
        out.push(SettledDust {
            position: object.position,
        });
        return Ok(out);
    }
    out.push(Collision);
    Ok(out)
}
