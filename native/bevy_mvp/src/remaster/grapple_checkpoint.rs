//!Retained and released victims are independent directed link state.
use super::*;
use serde::{Deserialize, Serialize};
pub(super) fn required_option<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GrappleValue {
    #[serde(deserialize_with = "required_option")]
    active: Option<GrappledEnemy>,
    retained_victims: Vec<(u8, GrappledEnemy)>,
    released: Vec<(u8, ReleasedThrow)>,
}
impl serde::Serialize for PlayerGrapple {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        //Keep the existing Solo wire EXACT. Never discard a second active row.
        if self.active[1].is_some()
            || self
                .retained_victims
                .values()
                .any(|pair| pair.holder != PlayerSlot::FIRST)
            || self
                .released
                .values()
                .any(|pair| pair.holder != PlayerSlot::FIRST)
        {
            return Err(serde::ser::Error::custom(
                "paired player-grapple save is unsupported by the Solo relationship wire",
            ));
        }
        GrappleValue::from(self.clone()).serialize(serializer)
    }
}
impl From<PlayerGrapple> for GrappleValue {
    fn from(value: PlayerGrapple) -> Self {
        Self {
            active: value.active[0],
            retained_victims: value.retained_victims.into_iter().collect(),
            released: value.released.into_iter().collect(),
        }
    }
}
impl TryFrom<GrappleValue> for PlayerGrapple {
    type Error = String;
    fn try_from(value: GrappleValue) -> Result<Self, String> {
        let validate_pair = |pair: &GrappledEnemy| -> Result<(), String> {
            if pair.holder != PlayerSlot::FIRST || pair.slot.0 >= 8 || pair.slot.0 == 0 {
                return Err("saved Solo pair has an invalid holder or victim endpoint".into());
            }
            Ok(())
        };
        if let Some(pair) = &value.active {
            validate_pair(pair)?;
        }
        let mut retained_victims = BTreeMap::new();
        for (key, pair) in value.retained_victims {
            validate_pair(&pair)?;
            if !pair.attachment.victim_is_held() || pair.attachment.holder_holds_victim() {
                return Err("saved retained victim must have only its incoming link".into());
            }
            if value.active.is_some_and(|active| active.slot == pair.slot) {
                return Err("saved victim has conflicting active and retained rows".into());
            }
            if key != pair.slot.0 || retained_victims.insert(key, pair).is_some() {
                return Err("saved retained victim has a duplicate or mismatched slot".into());
            }
        }
        let mut released = BTreeMap::new();
        for (key, throw) in value.released {
            if throw.holder != PlayerSlot::FIRST || throw.slot.0 >= 8 || throw.slot.0 == 0 {
                return Err("saved Solo throw has an invalid holder or victim endpoint".into());
            }
            if value.active.is_some_and(|active| active.slot == throw.slot)
                || retained_victims.contains_key(&throw.slot.0)
            {
                return Err("saved victim has conflicting live and released rows".into());
            }
            if key != throw.slot.0 || released.insert(key, throw).is_some() {
                return Err("saved released victim has a duplicate or mismatched slot".into());
            }
        }
        Ok(Self {
            active: [value.active, None],
            retained_victims,
            released,
        })
    }
}


#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GrappledEnemyWire {
    slot: ActorSlot,
    phase: GrapplePhase,
    attachment: PairAttachment,
    /// Last PC GRAB-1 selection for the held actor.
    selected_tick: u64,
    /// Last holder action transition (GRAB1 to STBY7).
    phase_tick: u64,
    /// Completed PUNCH4C loops in the currently linked player combo.
    completed_repeats: i16,
    /// PC held victim +0x7b, initialized by 0044e7f0.
    escape_remaining: i8,
    escaping: bool,
    /// Escape selection skips only this callback's holder-follow operation.
    #[serde(deserialize_with = "checkpoint::required_option")]
    skip_follow_tick: Option<u64>,
}
impl serde::Serialize for GrappledEnemy {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.holder != crate::game::PlayerSlot::FIRST {
            return Err(serde::ser::Error::custom(
                "Solo relationship wire cannot encode a non-Solo endpoint",
            ));
        }
        GrappledEnemyWire::from(self).serialize(serializer)
    }
}
impl<'de> serde::Deserialize<'de> for GrappledEnemy {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = GrappledEnemyWire::deserialize(deserializer)?;
        Ok(value.row(crate::game::PlayerSlot::FIRST))
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReleasedThrowWire {
    slot: ActorSlot,
    kind: ThrowKind,
    selected_tick: u64,
    callback_timer: u16,
    #[serde(deserialize_with = "checkpoint::required_option")]
    recovery_at: Option<u64>,
}
impl serde::Serialize for ReleasedThrow {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.holder != crate::game::PlayerSlot::FIRST {
            return Err(serde::ser::Error::custom(
                "Solo relationship wire cannot encode a non-Solo endpoint",
            ));
        }
        ReleasedThrowWire::from(self).serialize(serializer)
    }
}
impl<'de> serde::Deserialize<'de> for ReleasedThrow {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = ReleasedThrowWire::deserialize(deserializer)?;
        Ok(value.row(crate::game::PlayerSlot::FIRST))
    }
}

impl From<&GrappledEnemy> for GrappledEnemyWire {
    fn from(row: &GrappledEnemy) -> Self {
        GrappledEnemyWire {
            slot: row.slot,
            phase: row.phase,
            attachment: row.attachment,
            selected_tick: row.selected_tick,
            phase_tick: row.phase_tick,
            completed_repeats: row.completed_repeats,
            escape_remaining: row.escape_remaining,
            escaping: row.escaping,
            skip_follow_tick: row.skip_follow_tick,
        }
    }
}
impl GrappledEnemyWire {
    fn row(self, holder: crate::game::PlayerSlot) -> GrappledEnemy {
        let value = self;
        GrappledEnemy {
            holder,
            slot: value.slot,
            phase: value.phase,
            attachment: value.attachment,
            selected_tick: value.selected_tick,
            phase_tick: value.phase_tick,
            completed_repeats: value.completed_repeats,
            escape_remaining: value.escape_remaining,
            escaping: value.escaping,
            skip_follow_tick: value.skip_follow_tick,
        }
    }
}

impl From<&ReleasedThrow> for ReleasedThrowWire {
    fn from(row: &ReleasedThrow) -> Self {
        ReleasedThrowWire {
            slot: row.slot,
            kind: row.kind,
            selected_tick: row.selected_tick,
            callback_timer: row.callback_timer,
            recovery_at: row.recovery_at,
        }
    }
}
impl ReleasedThrowWire {
    fn row(self, holder: crate::game::PlayerSlot) -> ReleasedThrow {
        let value = self;
        ReleasedThrow {
            holder,
            slot: value.slot,
            kind: value.kind,
            selected_tick: value.selected_tick,
            callback_timer: value.callback_timer,
            recovery_at: value.recovery_at,
        }
    }
}

/// V1–4 are the exact legacy solo graph. V5 names every retained/released
/// holder and stores the two active holders in seat order.
#[derive(Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(crate) enum SavedGrapples {
    Solo(PlayerGrapple),
    Paired {
        active: [Option<GrappledEnemyWire>; 2],
        retained_victims: Vec<(u8, GrappledEnemyWire)>,
        released: Vec<(u8, ReleasedThrowWire)>,
    },
}
impl SavedGrapples {
    pub(crate) fn capture(graph: &PlayerGrapple, paired: bool) -> Self {
        if !paired {
            return Self::Solo(graph.clone());
        }
        Self::Paired {
            active: graph.active.each_ref().map(|a| a.as_ref().map(Into::into)),
            retained_victims: graph
                .retained_victims
                .values()
                .map(|p| (p.holder.index() as u8, p.into()))
                .collect(),
            released: graph
                .released
                .values()
                .map(|p| (p.holder.index() as u8, p.into()))
                .collect(),
        }
    }

    pub(crate) fn restore(self, paired: bool) -> Result<PlayerGrapple, String> {
        let (active, retained, released) = match self {
            Self::Solo(graph) if !paired => return Ok(graph),
            Self::Paired {
                active,
                retained_victims,
                released,
            } if paired => (active, retained_victims, released),
            _ => return Err("Player grapple data and session disagree on player count".into()),
        };
        let mut graph = PlayerGrapple::default();
        let mut victims = [false; 8];
        let mut claim = |slot: ActorSlot| -> Result<(), String> {
            if !(2..8).contains(&slot.0) || std::mem::replace(&mut victims[slot.0 as usize], true) {
                return Err("Duplicate or invalid co-op grapple victim".into());
            }
            Ok(())
        };
        for (i, row) in active.into_iter().enumerate() {
            if let Some(row) = row {
                claim(row.slot)?;
                graph.active[i] = Some(row.row(PlayerSlot::new(i as u8)?));
            }
        }
        for (owner, row) in retained {
            claim(row.slot)?;
            if row.attachment != PairAttachment::VictimOnly {
                return Err("Retained grapple victim requires an incoming link only".into());
            }
            graph
                .retained_victims
                .insert(row.slot.0, row.row(PlayerSlot::new(owner)?));
        }
        for (owner, row) in released {
            claim(row.slot)?;
            graph
                .released
                .insert(row.slot.0, row.row(PlayerSlot::new(owner)?));
        }
        Ok(graph)
    }
}


