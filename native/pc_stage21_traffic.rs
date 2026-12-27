//! Moving stage-object callbacks for PC Stage 21.
//!
//! Each callback owns its source object record and returns requests for the
//! host's camera, sound, collision, and effects systems. This keeps the stage
//! script from embedding movement rules or PC record offsets.

use crate::pc_collision_math::{cos, sin};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrafficObject {
    pub x: i32,
    pub z: i32,
    pub heading: i16,
    /// Source object +0x1a. -1 means this callback has not started.
    pub start_tick: i16,
    /// Source object +0x1c, one-based mixer channel to stop at departure.
    pub sound_channel: i16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrafficContext {
    pub global_tick: i32,
    pub stage_state: i32,
    pub script_locked: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TrafficRequests {
    /// PC 00c7870c takes this object's address; the host owns the pointer.
    pub select_camera_target: bool,
    /// PC 00409210 scans the moving object against actors and map controls.
    pub collision: bool,
    /// The callback clears 00c5b56c; the stage scheduler reads it next.
    pub unlock_script: bool,
    pub sound: Option<(u16, u8, u16)>,
    pub stop_sound_channel: Option<u16>,
    pub dust_pairs: u8,
}

fn advance(object: &mut TrafficObject, exe: &[u8], speed: i32) -> Result<(), String> {
    let angle = ((i32::from(object.heading) >> 5) & 0x7ff) as usize;
    object.x = object.x.wrapping_sub(sin(exe, angle)?.wrapping_mul(speed));
    object.z = object.z.wrapping_add(cos(exe, angle)?.wrapping_mul(speed));
    Ok(())
}

/// UPSTRUCK model 0xa6 callback 0041ef60. Motion uses the original EXE
/// trigonometric tables and source fixed-point object coordinates. Sound and
/// dust are requests so Bevy can route them through shared host systems.
pub fn tick_upstruck(
    object: &mut TrafficObject,
    context: TrafficContext,
    exe: &[u8],
) -> Result<TrafficRequests, String> {
    // The source computes age before it starts a dormant object. The first
    // callback therefore sees global_tick + 1; subsequent calls see real age.
    let age = context.global_tick.wrapping_sub(i32::from(object.start_tick));
    let mut requests = TrafficRequests::default();
    if object.start_tick == -1 {
        if context.stage_state != 2 {
            requests.collision = true;
            return Ok(requests);
        }
        object.start_tick = context.global_tick as i16;
    }
    if age < 15 || age > 0x8c {
        return Ok(requests);
    }
    if age < 0x32 {
        requests.select_camera_target = true;
        advance(object, exe, 0x58)?;
    } else if age < 0x3c {
        if age == 0x32 {
            requests.sound = Some((0xea, 0x78, 0x1c00));
        }
        object.heading = object.heading.wrapping_sub(0x200);
        advance(object, exe, 0xa0)?;
    } else if age < 0x8c {
        if age == 0x41 {
            requests.sound = Some((0xea, 0xa2, 0x1c00));
        }
        object.heading = object.heading.wrapping_sub(0x100);
        advance(object, exe, 0x118 - age * 2)?;
        if age == 0x55 {
            requests.sound = Some((0xe7, 0x5f, 0x1600));
        }
        // At 0041f0d9, JLE uses flags from CMP age,0x55 for all ages except
        // 0x55 itself, whose CMP EBX,EBX forces the jump. The decompiler's
        // dust condition is inverted: only odd ages above 0x55 reach it.
        if age > 0x55 && age & 1 != 0 {
            requests.dust_pairs = 1;
        }
    } else {
        if object.sound_channel > 0 {
            requests.stop_sound_channel = Some((object.sound_channel - 1) as u16);
        }
        requests.unlock_script = true;
    }
    requests.collision = true;
    Ok(requests)
}
