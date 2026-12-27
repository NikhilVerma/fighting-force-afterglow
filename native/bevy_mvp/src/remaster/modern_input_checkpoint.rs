//!The remembered input edge must survive load without an extra cancellation.
use super::*;
use serde::{Deserialize, Deserializer};
pub(super) fn required_option<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
pub(super) mod movement {
    use bevy::prelude::Vec2;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub(crate) fn serialize<S: Serializer>(value: &Vec2, s: S) -> Result<S::Ok, S::Error> {
        value.to_array().map(f32::to_bits).serialize(s)
    }
    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec2, D::Error> {
        Ok(Vec2::from_array(
            <[u32; 2]>::deserialize(d)?.map(f32::from_bits),
        ))
    }
}

