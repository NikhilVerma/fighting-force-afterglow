//!Portable region-retention values; rail references are validated by the full map graph.
use super::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub(super) fn required_option<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(deserializer)
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RailValue {
    record: u64,
    heading: u16,
}
impl Serialize for RailLink {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        RailValue {
            record: u64::try_from(self.record).map_err(serde::ser::Error::custom)?,
            heading: self.heading,
        }
        .serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for RailLink {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let saved = RailValue::deserialize(deserializer)?;
        Ok(Self {
            record: usize::try_from(saved.record).map_err(serde::de::Error::custom)?,
            heading: saved.heading,
        })
    }
}

