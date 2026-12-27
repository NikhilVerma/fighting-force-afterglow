//!Shared logical source channels; no audio device handles or source pointers.
use super::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
#[derive(Serialize, Deserialize)]
#[serde(remote = "AudioState", deny_unknown_fields)]
pub(super) struct AudioValue {
    engine: i32,
    contact: i32,
    charge: i32,
    intensity: i32,
}
pub(super) fn save_index<S: Serializer>(value: &Option<usize>, s: S) -> Result<S::Ok, S::Error> {
    value
        .map(u64::try_from)
        .transpose()
        .map_err(serde::ser::Error::custom)?
        .serialize(s)
}
pub(super) fn load_index<'de, D: Deserializer<'de>>(d: D) -> Result<Option<usize>, D::Error> {
    Option::<u64>::deserialize(d)?
        .map(usize::try_from)
        .transpose()
        .map_err(serde::de::Error::custom)
}
