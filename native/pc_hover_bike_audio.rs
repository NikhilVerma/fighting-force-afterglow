//! Ordered sound requests around0040d2c0/0040d4d0 flight motion.
use crate::{
    pc_audio::SoundRequest,
    pc_collision_math::approximate_distance,
    pc_hover_bike_motion::FlightPhase,
    pc_vehicle_audio::{spatialize_vehicle_loop, ListenerPose, VehicleAudioCommand},
};

pub fn before_motion(
    exe: &[u8],
    phase: FlightPhase,
    engine_started: bool,
    listener: ListenerPose,
    position: [i32; 3],
) -> Result<Vec<VehicleAudioCommand>, String> {
    use VehicleAudioCommand::*;
    if phase == FlightPhase::Removed {
        return Ok(Vec::new());
    }
    if phase == FlightPhase::Approaching && !engine_started {
        return Ok(vec![Request(SoundRequest {
            id: 6,
            volume: 255,
            pitch: 6144,
        })]);
    }
    let handle = if engine_started { 6 } else { -1 };
    let (volume, pan) = spatialize_vehicle_loop(exe, listener, position[0], position[2])?;
    let mut commands = vec![UpdateChannel {
        handle,
        volume,
        pan,
    }];
    if phase == FlightPhase::Approaching {
        let distance = approximate_distance(
            listener.x >> 16,
            listener.z >> 16,
            position[0] >> 16,
            position[2] >> 16,
        );
        commands.push(SetChannelFrequency {
            handle,
            frequency: 6144i32.wrapping_sub(distance >> 2) as u32,
        });
    }
    Ok(commands)
}

pub fn after_motion(
    deployed: bool,
    retired: bool,
    engine_started: bool,
) -> Vec<VehicleAudioCommand> {
    let mut commands = Vec::new();
    if deployed {
        commands.push(VehicleAudioCommand::Request(SoundRequest {
            id: 200,
            volume: 255,
            pitch: 6144,
        }));
    }
    if retired {
        commands.push(VehicleAudioCommand::StopChannel {
            handle: if engine_started { 6 } else { -1 },
        });
    }
    commands
}
