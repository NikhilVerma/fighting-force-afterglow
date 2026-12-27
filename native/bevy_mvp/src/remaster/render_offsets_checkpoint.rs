//!All retained model offsets, including unloaded aliases, survive a save.
use super::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OffsetValue {
    values: Vec<i32>,
}
impl Serialize for RenderOffsets {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        OffsetValue {
            values: self.values.to_vec(),
        }
        .serialize(s)
    }
}
impl<'de> Deserialize<'de> for RenderOffsets {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let saved = OffsetValue::deserialize(d)?;
        let values = saved.values.try_into().map_err(|v: Vec<i32>| {
            serde::de::Error::custom(format!(
                "saved render offset table has{} values, expected{COUNT}",
                v.len()
            ))
        })?;
        Ok(Self { values })
    }
}

