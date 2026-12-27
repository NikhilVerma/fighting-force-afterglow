//!Portable ordered rail overrides; scene membership is checked by the full graph.
use super::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RailsValue {
    models: Vec<(u64, i32)>,
}
impl Serialize for ExtractedRails {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let models = self
            .models
            .iter()
            .map(|(&slot, &model)| u64::try_from(slot).map(|slot| (slot, model)))
            .collect::<Result<_, _>>()
            .map_err(serde::ser::Error::custom)?;
        RailsValue { models }.serialize(s)
    }
}
impl<'de> Deserialize<'de> for ExtractedRails {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let saved = RailsValue::deserialize(d)?;
        let mut models = std::collections::BTreeMap::new();
        for (slot, model) in saved.models {
            let slot = usize::try_from(slot).map_err(serde::de::Error::custom)?;
            if models.insert(slot, model).is_some() {
                return Err(serde::de::Error::custom("duplicate saved rail scene slot"));
            }
        }
        Ok(Self { models })
    }
}

