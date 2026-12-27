//! Complete mutable combat-director checkpoint; stage MVS profiles remain content.
use super::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CombatCheckpoint {
    random: u32,
    claims: ClaimCheckpoint,
    profile_cycle_counter: i32,
    #[serde(default, skip_serializing_if = "PlayerHitGrace::empty")]
    hit_grace: PlayerHitGrace,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ClaimCheckpoint {
    active_attacks: u8,
    capacity: u64,
    base_capacity: u64,
    #[serde(deserialize_with = "required_option")]
    expires_at: Option<u64>,
}
fn required_option<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(deserializer)
}
impl Serialize for CombatSaveState {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        CombatCheckpoint {
            random: self.random.state(),
            claims: ClaimCheckpoint {
                active_attacks: self.claims.active_attacks,
                capacity: u64::try_from(self.claims.capacity).map_err(serde::ser::Error::custom)?,
                base_capacity: u64::try_from(self.claims.base_capacity)
                    .map_err(serde::ser::Error::custom)?,
                expires_at: self.claims.expires_at,
            },
            profile_cycle_counter: self.profile_cycle_counter,
            hit_grace: self.hit_grace,
        }
        .serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for CombatSaveState {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let saved = CombatCheckpoint::deserialize(deserializer)?;
        Ok(Self {
            random: PcRng::new(saved.random),
            claims: ClaimBudget {
                active_attacks: saved.claims.active_attacks,
                capacity: usize::try_from(saved.claims.capacity)
                    .map_err(serde::de::Error::custom)?,
                base_capacity: usize::try_from(saved.claims.base_capacity)
                    .map_err(serde::de::Error::custom)?,
                expires_at: saved.claims.expires_at,
            },
            profile_cycle_counter: saved.profile_cycle_counter,
            hit_grace: saved.hit_grace,
        })
    }
}

