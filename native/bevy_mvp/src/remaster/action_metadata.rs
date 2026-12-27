//! The one shared action-metadata value written by matched animation loads.
//! A new game starts at zero; later stages overlay matches without clearing it.
use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub(crate) const ACTION_SLOTS: usize = 0x121;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ActionMetadata([u16; ACTION_SLOTS]);

impl Default for ActionMetadata {
    fn default() -> Self { Self([0; ACTION_SLOTS]) }
}

impl ActionMetadata {
    pub(crate) fn overlay(&mut self, entries: impl IntoIterator<Item = (u16, u16)>) -> Result<(), String> {
        for (slot, word) in entries {
            *self.0.get_mut(usize::from(slot))
                .ok_or_else(|| format!("unknown source action {slot:#x}"))? = word;
        }
        Ok(())
    }

    pub(crate) fn word(&self, slot: u16) -> Result<u16, String> {
        self.0.get(usize::from(slot)).copied()
            .ok_or_else(|| format!("unknown source action {slot:#x}"))
    }
}

impl Serialize for ActionMetadata {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.as_slice().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ActionMetadata {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let words = Vec::<u16>::deserialize(deserializer)?;
        let length = words.len();
        let words = words.try_into().map_err(|_| serde::de::Error::custom(
            format!("action metadata needs {ACTION_SLOTS} words, received {length}")
        ))?;
        Ok(Self(words))
    }
}
