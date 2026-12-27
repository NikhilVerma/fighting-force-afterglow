//! DAYCAR1 callback 0041f2e0. Shared audio, collision, and global writes are requests.
use crate::pc_collision_math::{cos, sin};
#[derive(Clone, Copy, Debug)]
pub struct DaycarObject {
    pub position: [i32; 3],
    pub heading: i16,
    pub pitch: i16,
    pub speed: i16,
    pub start_tick: i16,
    pub skid_channel: i16,
    pub engine_channel: i16,
}
#[derive(Clone, Copy, Debug)]
pub struct DaycarContext {
    pub tick: i32,
    pub stage_state: i32,
    pub script_locked: bool,
    /// Result of 004041a0(0xf4000000).
    pub gate_blocked: bool,
    pub audio_volume: i32,
    pub audio_pan: i32,
    pub allocated_channel: i16,
    /// Whether a control record points to this object. No kind filter exists here.
    pub has_control: bool,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DaycarRequest {
    Volume {
        channel: i32,
        volume: u8,
        pan: i32,
    },
    Pitch {
        channel: i32,
        value: i32,
    },
    Play {
        sound: u16,
        volume: u8,
        pitch: u16,
    },
    Stop(i32),
    SetActiveCar,
    /// Change every source object model 0xad to 0xae; set global timer=16/state=4.
    Crash,
    /// Clear script lock and active car pointer.
    Unlock,
    Collision,
}
pub fn tick_daycar(
    object: &mut DaycarObject,
    context: DaycarContext,
    exe: &[u8],
) -> Result<Vec<DaycarRequest>, String> {
    use DaycarRequest::*;
    let mut out = Vec::new();
    // Deliberately computed before the start gate, matching EDI at 0041f2f5.
    let age = context.tick.wrapping_sub(i32::from(object.start_tick));
    if object.engine_channel != 0 {
        let channel = i32::from(object.engine_channel) - 1;
        out.push(Volume {
            channel,
            volume: context
                .audio_volume
                .wrapping_sub(130)
                .wrapping_add(age)
                .clamp(0, 255) as u8,
            pan: context.audio_pan,
        });
        if age > 95 {
            out.push(Pitch {
                channel,
                value: 0x1df8i32.wrapping_sub(age.wrapping_mul(8)),
            });
        }
    }
    if object.start_tick == -1 {
        if !context.script_locked || context.stage_state != 4 || context.gate_blocked {
            if context.has_control {
                out.push(Collision);
            }
            return Ok(out);
        }
        out.push(Play {
            sound: 0x85,
            volume: 0,
            pitch: 0x1b00,
        });
        object.engine_channel = context.allocated_channel.wrapping_add(1);
        object.start_tick = context.tick as i16;
        out.push(SetActiveCar);
    }
    if age >= 0 {
        if age < 112 {
            let speed = if age < 16 {
                96
            } else if age < 59 {
                object.heading = object.heading.wrapping_sub(256);
                object.speed = 129;
                129
            } else {
                if object.speed < 192 {
                    object.speed = object.speed.wrapping_add(8);
                }
                i32::from(object.speed)
            };
            let angle = ((i32::from(object.heading) >> 5) & 0x7ff) as usize;
            object.position[0] =
                object.position[0].wrapping_sub(sin(exe, angle)?.wrapping_mul(speed));
            object.position[2] =
                object.position[2].wrapping_add(cos(exe, angle)?.wrapping_mul(speed));
            if age == 90 {
                out.push(Play {
                    sound: 0x84,
                    volume: 255,
                    pitch: 0x1600,
                });
                object.skid_channel = context.allocated_channel.wrapping_add(1);
            }
        } else if age == 112 {
            out.push(Crash);
            for channel in [&mut object.skid_channel, &mut object.engine_channel] {
                if *channel != 0 {
                    out.push(Stop(i32::from(*channel) - 1));
                    *channel = 0;
                }
            }
            out.push(Play {
                sound: 0x88,
                volume: 255,
                pitch: 0x1800,
            });
            out.push(Play {
                sound: 0x9b,
                volume: 160,
                pitch: 0x1800,
            });
        } else if age < 129 {
            let (base, shift, height_shift) = if age < 120 { (112, 4, 9) } else { (120, 5, 8) };
            object.pitch = -((sin(exe, ((age - base) * 128) as usize)? as i16) >> shift);
            object.position[1] = (i32::from(object.pitch) & !63).wrapping_shl(height_shift);
        } else if age == 129 {
            out.push(Unlock);
        } else {
            return Ok(out);
        }
    }
    if context.has_control {
        out.push(Collision);
    }
    Ok(out)
}
