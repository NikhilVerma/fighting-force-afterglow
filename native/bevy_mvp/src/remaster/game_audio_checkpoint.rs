//!Portable logical audio state; native sink entities and sample buffers stay out.
//!The enclosing game checkpoint owns schema/content version validation.
use super::{AudioSaveState, ChannelControls, SoundCommand, SoundRequest};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AudioCheckpoint {
    controls: Vec<(u32, ChannelControls)>,
    loops: Vec<u32>,
    pending: Vec<Command>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "command", deny_unknown_fields)]
enum Command {
    Play { id: u32, volume: u32, pitch: u32 },
    RestoreLoop { id: u32 },
    Stop { handle: i32 },
    SetVolume { handle: i32, level: i32 },
    SetFrequency { handle: i32, hertz: i32 },
    SetPan { handle: i32, hundredths_db: i32 },
}
impl From<SoundCommand> for Command {
    fn from(value: SoundCommand) -> Self {
        match value {
            SoundCommand::Play(SoundRequest { id, volume, pitch }) => Self::Play { id, volume, pitch },
            SoundCommand::RestoreLoop { id } => Self::RestoreLoop { id },
            SoundCommand::Stop { handle } => Self::Stop { handle },
            SoundCommand::SetVolume { handle, level } => Self::SetVolume { handle, level },
            SoundCommand::SetFrequency { handle, hertz } => Self::SetFrequency { handle, hertz },
            SoundCommand::SetPan { handle, hundredths_db } => Self::SetPan { handle, hundredths_db },
        }
    }
}
impl From<Command> for SoundCommand {
    fn from(value: Command) -> Self {
        match value {
            Command::Play { id, volume, pitch } => Self::Play(SoundRequest { id, volume, pitch }),
            Command::RestoreLoop { id } => Self::RestoreLoop { id },
            Command::Stop { handle } => Self::Stop { handle },
            Command::SetVolume { handle, level } => Self::SetVolume { handle, level },
            Command::SetFrequency { handle, hertz } => Self::SetFrequency { handle, hertz },
            Command::SetPan { handle, hundredths_db } => Self::SetPan { handle, hundredths_db },
        }
    }
}
impl From<AudioSaveState> for AudioCheckpoint {
    fn from(value: AudioSaveState) -> Self {
        let mut controls: Vec<_> = value.controls.into_iter().collect();
        controls.sort_unstable_by_key(|(id, _)| *id);
        Self { controls, loops: value.loops.into_iter().collect(),
            pending: value.pending.into_iter().map(Command::from).collect() }
    }
}
impl TryFrom<AudioCheckpoint> for AudioSaveState {
    type Error = String;
    fn try_from(value: AudioCheckpoint) -> Result<Self, Self::Error> {
        let mut controls = std::collections::HashMap::new();
        for (id, settings) in value.controls {
            if controls.insert(id, settings).is_some() {
                return Err(format!("duplicate saved audio channel {id}"));
            }
        }
        let mut loops = std::collections::BTreeSet::new();
        for id in value.loops {
            if !loops.insert(id) { return Err(format!("duplicate saved audio loop {id}")); }
        }
        Ok(Self { controls, loops, pending: value.pending.into_iter().map(SoundCommand::from).collect() })
    }
}



pub(super) fn required_option<'de, D: serde::Deserializer<'de>, T: serde::Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    <Option<T> as serde::Deserialize>::deserialize(d)
}

impl AudioSaveState {
    ///Preserve commands even with no device owner. Never replay them during preflight.
    pub(crate) fn checkpoint_pending_queue(&self) -> Result<super::SoundCueQueue,String> {
        if !self.controls.is_empty() || !self.loops.is_empty() {return Err("no-device checkpoint contains mixer controls/loops without an audio owner".into());}
        Ok(super::SoundCueQueue(self.pending.clone()))
    }
}
