//!Logical boss channels only; device sinks are owned by GameAudio.
use super::*;
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(remote = "AudioState", deny_unknown_fields)]
pub(super) struct AudioValue {
    engine: i32,
    contact: i32,
    charge: i32,
    intensity: i32,
}

