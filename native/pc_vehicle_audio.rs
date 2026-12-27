//! Typed sound commands from first-level car and van callbacks.
//!
//! Requests are ordered as PC `0043ceb0` and `0042bd70` issue them. The
//! channel number remains the original sound ID returned by `00442600`.

use crate::pc_audio::SoundRequest;
use crate::pc_car_body::CarHitResult;
use crate::pc_car_final_break::CarFinalBreakResult;
use crate::pc_collision_math::{approximate_distance, enemy_angle_and_distance, sin};
use crate::pc_level_data::pe_offset;
use crate::pc_stage_vehicle::VehicleActions;

const DISTANCE_VOLUME_TABLE_END: u32 = 0x0046_834e;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListenerPose {
    pub x: i32,
    pub z: i32,
    /// PC global `00c7888c`, a full 16-bit turn.
    pub heading: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VehicleAudioCommand {
    Request(SoundRequest),
    /// Original `00442670(handle)`; the object stores handle plus one.
    StopChannel { handle: i32 },
    /// Original `004425e0(handle, frequency)`/`00428200`.
    SetChannelFrequency { handle: i32, frequency: u32 },
    /// Original `00442740(handle, volume, pan)`.
    UpdateChannel { handle: i32, volume: u32, pan: u32 },
}

fn request(id: u32, volume: u32, pitch: u32) -> VehicleAudioCommand {
    VehicleAudioCommand::Request(SoundRequest { id, volume, pitch })
}

/// Translate original `00420ca0` for the van's driving-loop update.
/// Source position and listener position are 16.16 fixed-point coordinates.
pub fn spatialize_vehicle_loop(
    exe: &[u8], listener: ListenerPose, source_x: i32, source_z: i32,
) -> Result<(u32, u32), String> {
    let angle = enemy_angle_and_distance(
        exe, listener.x >> 16, listener.z >> 16, source_x >> 16, source_z >> 16,
    )?.angle_u16;
    let relative = angle.wrapping_sub(listener.heading);
    let pan = (127 - (sin(exe, (relative >> 5) as usize)? >> 9)).clamp(0, 255) as u32;
    let distance = approximate_distance(
        listener.x >> 16, listener.z >> 16, source_x >> 16, source_z >> 16,
    );
    let index = (distance >> 5).min(0x1ff);
    if index < 0 { return Err("negative PC spatial distance".into()); }
    let at = pe_offset(exe, DISTANCE_VOLUME_TABLE_END - 2 * index as u32)?;
    let bytes = exe.get(at..at + 2).ok_or("short PC spatial volume table")?;
    let attenuation = i16::from_le_bytes([bytes[0], bytes[1]]) as i32;
    let volume = ((attenuation >> 7) & 0xff) as u32;
    Ok((volume, pan))
}

/// Ordered `0042bd70` driving sounds: optional loop start, loop update,
/// then optional pass-by request. `actions` comes from `tick_driving`.
pub fn vehicle_driving_audio(
    exe: &[u8], listener: ListenerPose, actions: VehicleActions,
) -> Result<Vec<VehicleAudioCommand>, String> {
    let mut out = Vec::with_capacity(3);
    if actions.start_loop {
        out.push(request(0x85, 0, 0x1900));
    }
    let (volume, pan) = spatialize_vehicle_loop(
        exe, listener, actions.update_loop.x, actions.update_loop.z,
    )?;
    out.push(VehicleAudioCommand::UpdateChannel {
        handle: actions.update_loop.channel, volume, pan,
    });
    if actions.passing_sound {
        out.push(request(0x6f, 0xff, 0x1700));
    }
    Ok(out)
}

/// Preserve impact, optional loop start, and model-transition sounds from
/// `0043ceb0` in the order already selected by `pc_car_body`.
pub fn car_hit_audio(result: &CarHitResult) -> Vec<VehicleAudioCommand> {
    result.sounds.iter().map(|sound| request(
        sound.id as u32, sound.volume as u32, sound.pitch as u32,
    )).collect()
}

/// `0043ceb0` final break stops the saved loop before requesting sound 0x13.
pub fn car_final_break_audio(result: &CarFinalBreakResult) -> Vec<VehicleAudioCommand> {
    let mut out = Vec::with_capacity(2);
    if let Some(handle) = result.stop_sound_handle {
        out.push(VehicleAudioCommand::StopChannel { handle: handle as i32 });
    }
    out.push(request(result.sound_id as u32, 0xff, 0x1800));
    out
}
