//! Sound-channel state for car object callbacks `0040bff0` and `0040c0c0`.

use crate::pc_vehicle_audio::VehicleAudioCommand;

/// PC object words +0x1c, +0x1e, and +0x20.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarLoopState {
    pub phase: i16,
    pub channel_plus_one: i16,
    pub timer: i16,
}

/// Tail of `0040bff0`, before the phase callback reads these words.
pub fn tick_body_timer(state: &mut CarLoopState, audio: &mut Vec<VehicleAudioCommand>) {
    if state.timer > 0 {
        state.timer = state.timer.wrapping_sub(1);
        if state.timer == 0 {
            audio.push(VehicleAudioCommand::StopChannel {
                handle: i32::from(state.channel_plus_one) - 1,
            });
            state.channel_plus_one = 0;
        }
    }
}

/// Audio and phase tail of `0040c0c0`, after its `0040bff0` call.
pub fn tick_broken_body(state: &mut CarLoopState, audio: &mut Vec<VehicleAudioCommand>) {
    if state.phase == 0 {
        state.timer = 0x1800;
    }
    if state.channel_plus_one > 0 {
        let handle = i32::from(state.channel_plus_one) - 1;
        audio.push(VehicleAudioCommand::SetChannelFrequency {
            handle, frequency: 0x1800,
        });
        state.timer = state.timer.wrapping_sub(0x10);
        if state.timer < 0x1000 {
            audio.push(VehicleAudioCommand::StopChannel { handle });
            state.channel_plus_one = 0;
        }
    }
    if state.phase < 4 {
        state.phase = state.phase.wrapping_add(1);
    }
}
