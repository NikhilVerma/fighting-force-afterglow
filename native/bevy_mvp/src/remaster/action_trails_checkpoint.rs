//!Retained ribbon rows survive independently of current actor allocation.
use super::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Value {
    actors: Vec<(u8, ActionTrail)>,
}
impl Serialize for ActionTrails {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Value {
            actors: self
                .actors
                .iter()
                .map(|(&slot, trail)| (slot, trail.clone()))
                .collect(),
        }
        .serialize(s)
    }
}
impl<'de> Deserialize<'de> for ActionTrails {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let saved = Value::deserialize(d)?;
        let mut actors = BTreeMap::new();
        for (slot, trail) in saved.actors {
            if slot >= 8 || actors.insert(slot, trail).is_some() {
                return Err(serde::de::Error::custom(
                    "saved action trail has invalid or duplicate actor slot",
                ));
            }
        }
        Ok(Self { actors })
    }
}

