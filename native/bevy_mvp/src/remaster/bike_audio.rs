//!Type51's allocation-owned channels from42CAB0 and435CC0. No movement clock.
use super::*;
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BikeAudioState {
    pub engine_channel_plus_one: i32,
    pub secondary_channel_plus_one: i32,
    pub turn_channel_plus_one: i32,
}
impl BikeAudioState {
    pub(crate) fn allocate(sounds: &mut SoundCueQueue) -> Self {
        let engine_channel_plus_one = sounds.play(0x90, 0, 0x1800).wrapping_add(1);
        let secondary_channel_plus_one = sounds.play(0x91, 0, 0x1800).wrapping_add(1);
        Self {
            engine_channel_plus_one,
            secondary_channel_plus_one,
            turn_channel_plus_one: 0,
        }
    }
    pub(crate) fn stop_all(&self, sounds: &mut SoundCueQueue) {
        sounds.stop(self.engine_channel_plus_one.wrapping_sub(1));
        sounds.stop(self.secondary_channel_plus_one.wrapping_sub(1));
        if self.turn_channel_plus_one != 0 {
            sounds.stop(self.turn_channel_plus_one.wrapping_sub(1));
        }
    }
    pub(crate) fn update(
        &self,
        exe: &[u8],
        sounds: &mut SoundCueQueue,
        listener: fighting_force_pc_core::pc_vehicle_audio::ListenerPose,
        position: FixedPoint,
        speed: i32,
        word: u32,
    ) -> Result<(), String> {
        let pitch =
            speed
                .wrapping_mul(4)
                .wrapping_add(if word & 15 == 0 { 0x1000 } else { 0x1800 });
        sounds.set_frequency(self.engine_channel_plus_one.wrapping_sub(1), pitch);
        sounds.set_frequency(
            self.secondary_channel_plus_one.wrapping_sub(1),
            speed.wrapping_mul(4).wrapping_add(0x1400),
        );
        let (volume, pan) = fighting_force_pc_core::pc_vehicle_audio::spatialize_vehicle_loop(
            exe, listener, position.x, position.z,
        )?;
        let volume = volume as i32;
        let first = (96i32.wrapping_sub(speed >> 1)).wrapping_mul(volume) / 176;
        let second = speed.wrapping_sub(64).wrapping_mul(volume) / 48;
        for (handle, level) in [
            (
                self.engine_channel_plus_one.wrapping_sub(1),
                first.wrapping_add(60).clamp(0, 255),
            ),
            (
                self.secondary_channel_plus_one.wrapping_sub(1),
                second.clamp(0, 255),
            ),
        ] {
            sounds.push_vehicle_command(
                fighting_force_pc_core::pc_vehicle_audio::VehicleAudioCommand::UpdateChannel {
                    handle,
                    volume: level as u32,
                    pan,
                },
            );
        }
        Ok(())
    }
}
