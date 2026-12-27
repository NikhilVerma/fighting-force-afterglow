//! Fixed-ID PC sound-buffer commands, independent of a host audio device.
//!
//! Translates `00442600`/`00428010`, `00442670`/`00428090`, and
//! `00442740`/`004281c0`/`004281e0`. One descriptor ID addresses one
//! DirectSound buffer; the request path restarts that buffer rather than
//! allocating a new voice. Sample bytes remain in `PcSoundBank`.

use crate::pc_audio::{pc_direct_sound_volume, PcSoundBank, SoundChannelInfo, SoundRequest};
use crate::pc_vehicle_audio::VehicleAudioCommand;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixerAction {
    SetVolume { id: u32, hundredths_db: i32 },
    Rewind { id: u32 },
    Start { id: u32, looped: bool },
    Stop { id: u32 },
    SetPan { id: u32, hundredths_db: i32 },
    SetFrequency { id: u32, hertz: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelState {
    pub info: SoundChannelInfo,
    /// The PC descriptor row at +8, +12, +16. Only a request writes it.
    pub descriptor_status: i32,
    pub descriptor_volume: i32,
    pub descriptor_pitch: i32,
    /// Last values sent to the DirectSound buffer. These do not represent
    /// automatic one-shot completion by the device.
    pub device_volume: i32,
    pub device_pan: i32,
    pub device_frequency: u32,
    pub device_position: u32,
    pub playing: bool,
    pub looped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixerOutcome {
    /// `00442600` returns the requested ID even when no sample is loaded.
    pub returned_handle: Option<i32>,
    pub actions: Vec<MixerAction>,
}

pub struct PcMixerState {
    channels: Vec<Option<ChannelState>>,
}

fn device_volume(value: i32) -> i32 {
    value.clamp(-10_000, 0)
}

fn device_pan(value: i32) -> i32 {
    value.clamp(-10_000, 10_000)
}

/// `00442740` performs one final `004535d0` conversion after multiplying
/// requested level by the master byte and the two PC double constants.
pub fn pc_update_sound_volume(master_sound_word: u32, level: u32) -> i32 {
    let master = (master_sound_word & 0x00ff_0000) as f64;
    let gain = master * f64::from_bits(0x3e70_1010_1010_1010);
    (level as i32 as f64 * gain * f64::from_bits(0x401f_5f5f_5f5f_5f5f) - 2000.0)
        .trunc() as i32
}

impl PcMixerState {
    pub fn from_bank(bank: &PcSoundBank<'_>) -> Self {
        Self {
            channels: bank.channel_info().into_iter().map(|info| info.map(|info| {
                ChannelState {
                    info,
                    descriptor_status: 0,
                    descriptor_volume: 0,
                    descriptor_pitch: 0,
                    device_volume: 0,
                    device_pan: 0,
                    device_frequency: 0,
                    device_position: 0,
                    playing: false,
                    looped: false,
                }
            })).collect(),
        }
    }

    pub fn channel(&self, id: u32) -> Option<&ChannelState> {
        self.channels.get(id as usize)?.as_ref()
    }

    pub fn apply(
        &mut self,
        command: VehicleAudioCommand,
        master_sound_word: u32,
    ) -> Result<MixerOutcome, String> {
        let mut actions = Vec::with_capacity(3);
        let mut returned_handle = None;
        match command {
            VehicleAudioCommand::Request(SoundRequest { id, volume, pitch }) => {
                returned_handle = Some(id as i32);
                if (id as i32) < 0 {
                    return Ok(MixerOutcome { returned_handle, actions });
                }
                let channel = self.channels.get_mut(id as usize)
                    .and_then(Option::as_mut)
                    .ok_or_else(|| format!("PC sound ID {id} has no loaded descriptor row"))?;
                let converted = pc_direct_sound_volume(master_sound_word, volume);
                if channel.info.loaded {
                    let adjusted = device_volume(converted);
                    channel.device_volume = adjusted;
                    channel.device_position = 0;
                    channel.playing = true;
                    channel.looped = channel.info.looped;
                    actions.push(MixerAction::SetVolume { id, hundredths_db: adjusted });
                    actions.push(MixerAction::Rewind { id });
                    actions.push(MixerAction::Start { id, looped: channel.info.looped });
                }
                channel.descriptor_status = 0;
                channel.descriptor_volume = converted;
                channel.descriptor_pitch = pitch as i32;
            }
            VehicleAudioCommand::StopChannel { handle } => {
                if handle >= 0 {
                    let id = handle as u32;
                    let channel = self.channels.get_mut(id as usize)
                        .and_then(Option::as_mut)
                        .ok_or_else(|| format!("PC sound ID {id} has no loaded descriptor row"))?;
                    if channel.info.loaded {
                        channel.playing = false;
                        actions.push(MixerAction::Stop { id });
                    }
                }
            }
            VehicleAudioCommand::SetChannelFrequency { handle, frequency } => {
                if handle >= 0 {
                    let id = handle as u32;
                    let channel = self.channels.get_mut(id as usize)
                        .and_then(Option::as_mut)
                        .ok_or_else(|| format!("PC sound ID {id} has no loaded descriptor row"))?;
                    if channel.info.loaded {
                        let hertz = frequency.clamp(100, 100_000);
                        channel.device_frequency = hertz;
                        actions.push(MixerAction::SetFrequency { id, hertz });
                    }
                }
            }
            VehicleAudioCommand::UpdateChannel { handle, volume, pan } => {
                if handle >= 0 {
                    let id = handle as u32;
                    let channel = self.channels.get_mut(id as usize)
                        .and_then(Option::as_mut)
                        .ok_or_else(|| format!("PC sound ID {id} has no loaded descriptor row"))?;
                    if channel.info.loaded {
                        let pan = device_pan(128i32.wrapping_sub(pan as i32).wrapping_mul(78));
                        let volume = device_volume(pc_update_sound_volume(master_sound_word, volume));
                        channel.device_pan = pan;
                        channel.device_volume = volume;
                        actions.push(MixerAction::SetPan { id, hundredths_db: pan });
                        actions.push(MixerAction::SetVolume { id, hundredths_db: volume });
                    }
                }
            }
        }
        Ok(MixerOutcome { returned_handle, actions })
    }
}
