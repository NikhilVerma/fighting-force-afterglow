//!Preserve the paired controller's only frame and callback clocks.
use super::*;
use serde::{Deserialize, Serialize};
pub(super) mod index {
    use serde::{Deserialize, Deserializer, Serializer};
    pub(crate) fn serialize<S: Serializer>(value: &usize, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u64(u64::try_from(*value).map_err(serde::ser::Error::custom)?)
    }
    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<usize, D::Error> {
        usize::try_from(u64::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}


#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PairWire {
    holder: ActorSlot,
    character: CharacterId,
    actor_type: i16,
    attachment: PairAttachment,
    #[serde(deserialize_with = "crate::game::checkpoint_actor_common::required_option")]
    holder_action: Option<PairedAction>,
    #[serde(deserialize_with = "crate::game::checkpoint_actor_common::required_option")]
    victim_action: Option<PairedAction>,
}
impl serde::Serialize for Pair {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.victim != crate::game::PlayerSlot::FIRST {
            return Err(serde::ser::Error::custom(
                "Solo relationship wire cannot encode a non-Solo endpoint",
            ));
        }
        PairWire::from(self).serialize(serializer)
    }
}
impl<'de> serde::Deserialize<'de> for Pair {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = PairWire::deserialize(deserializer)?;
        Ok(value.row(crate::game::PlayerSlot::FIRST))
    }
}

impl From<&Pair> for PairWire {
    fn from(row: &Pair) -> Self {
        PairWire {
            holder: row.holder,
            character: row.character,
            actor_type: row.actor_type,
            attachment: row.attachment,
            holder_action: row.holder_action,
            victim_action: row.victim_action,
        }
    }
}
impl PairWire {
    fn row(self, victim: crate::game::PlayerSlot) -> Pair {
        let value = self;
        Pair {
            victim,
            holder: value.holder,
            character: value.character,
            actor_type: value.actor_type,
            attachment: value.attachment,
            holder_action: value.holder_action,
            victim_action: value.victim_action,
        }
    }
}

/// Each row in v5 names the actual victim. The vector preserves independent
/// action clocks and directed links when a holder moves on to a new victim.
#[derive(Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(crate) enum SavedEnemyGrabs {
    Solo(EnemyGrab),
    Paired { pairs: Vec<(u8, PairWire)> },
}
impl SavedEnemyGrabs {
    pub(crate) fn capture(graph: &EnemyGrab, paired: bool) -> Self {
        if !paired {
            return Self::Solo(graph.clone());
        }
        Self::Paired {
            pairs: graph
                .iter()
                .map(|p| (p.victim.index() as u8, p.into()))
                .collect(),
        }
    }

    pub(crate) fn restore(self, paired: bool) -> Result<EnemyGrab, String> {
        let rows = match self {
            Self::Solo(graph) if !paired => return Ok(graph),
            Self::Paired { pairs } if paired => pairs,
            _ => return Err("Enemy grab data and session disagree on player count".into()),
        };
        let mut graph = EnemyGrab::default();
        for (slot, row) in rows {
            let pair = row.row(crate::game::PlayerSlot::new(slot)?);
            if graph
                .iter()
                .any(|p| p.holder == pair.holder && p.victim == pair.victim)
            {
                return Err("Duplicate co-op enemy grab".into());
            }
            graph.replace_pair(pair)?;
        }
        Ok(graph)
    }
}


