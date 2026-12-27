//! Loop-audio portion of00409750, before flight, using shared00420ca0.
use crate::{
    pc_audio::SoundRequest,
    pc_scene_static_initializer::SourceSceneObject,
    pc_vehicle_audio::{spatialize_vehicle_loop, ListenerPose, VehicleAudioCommand},
};

pub fn update_loop(
    exe: &[u8],
    listener: ListenerPose,
    object: &mut SourceSceneObject,
) -> Result<VehicleAudioCommand, String> {
    if object.initializer.at_1e == 0 {
        //00442600 returns the fixed sound ID; the object stores it plus one.
        object.initializer.at_1e = 245;
        Ok(VehicleAudioCommand::Request(SoundRequest {
            id: 244,
            volume: 0,
            pitch: 0x1800,
        }))
    } else {
        let (volume, pan) =
            spatialize_vehicle_loop(exe, listener, object.position.x, object.position.z)?;
        //0041dae0 adds64 and clamps to0..255. The shared spatial volume is unsigned.
        Ok(VehicleAudioCommand::UpdateChannel {
            handle: i32::from(object.initializer.at_1e) - 1,
            volume: (volume + 64).min(255),
            pan,
        })
    }
}
