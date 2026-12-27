//!The compatibility feedback pool has its own bounded mutable lifetime state.
use super::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Value {
    particles: Vec<ImpactParticle>,
}
impl Serialize for ImpactEffects {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if self.particles.len() > MAX_PARTICLES || self.particles.iter().any(|p| p.lifetime == 0) {
            return Err(serde::ser::Error::custom(
                "saved impact feedback has invalid capacity or zero lifetime",
            ));
        }
        Value {
            particles: self.particles.clone(),
        }
        .serialize(s)
    }
}
impl<'de> Deserialize<'de> for ImpactEffects {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let saved = Value::deserialize(d)?;
        if saved.particles.iter().any(|p| p.lifetime == 0) {
            return Err(serde::de::Error::custom(
                "saved impact particle must survive at least one decrement",
            ));
        }
        if saved.particles.len() > MAX_PARTICLES {
            return Err(serde::de::Error::custom(
                "saved impact feedback exceeds111 particles",
            ));
        }
        Ok(Self {
            particles: saved.particles,
        })
    }
}

