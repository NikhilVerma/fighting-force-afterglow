//!Complete mutable pools and retained presentations, never source-table payloads.
use super::*;
use fighting_force_pc_core::{pc_jet_trail::JetTrailView, pc_line_effect::LineView};
use serde::{Deserialize, Serialize};

fn required_option<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WorldEffectsSnapshot {
    records: Vec<Vec<u8>>,
    casing_records: Vec<Vec<u8>>,
    next_casing: u8,
    #[serde(deserialize_with = "required_option")]
    table_revision: Option<[u8; 32]>,
    line_presentations: Vec<LineValue>,
    jet_presentations: Vec<JetValue>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LineValue {
    slot: u32,
    descriptor: i16,
    start: [i32; 3],
    end: [i32; 3],
    endpoint_widths: [i16; 2],
    color: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct JetValue {
    slot: u32,
    model: i32,
    position: [i32; 3],
    end: [i32; 3],
    variant: i16,
    age: i16,
}
fn encode_rows<const BYTES: usize, const COUNT: usize>(
    rows: &[[u8; BYTES]; COUNT],
) -> Vec<Vec<u8>> {
    rows.iter().map(|row| row.to_vec()).collect()
}
fn decode_rows<const BYTES: usize, const COUNT: usize>(
    rows: Vec<Vec<u8>>,
) -> Result<[[u8; BYTES]; COUNT], String> {
    if rows.len() != COUNT {
        return Err(format!(
            "saved effect pool has {} rows, expected {COUNT}",
            rows.len()
        ));
    }
    let rows: Vec<[u8; BYTES]> = rows
        .into_iter()
        .map(|row| {
            row.try_into().map_err(|row: Vec<u8>| {
                format!("saved effect row has {} bytes, expected {BYTES}", row.len())
            })
        })
        .collect::<Result<_, _>>()?;
    rows.try_into()
        .map_err(|_| "saved effect pool dimensions changed".into())
}
fn presentation_slot(
    slot: u32,
    seen: &mut std::collections::BTreeSet<u32>,
) -> Result<usize, String> {
    if usize::try_from(slot).map_or(true, |slot| slot >= EFFECT_SLOTS) || !seen.insert(slot) {
        return Err("saved effect presentation has an invalid or repeated pool slot".into());
    }
    usize::try_from(slot).map_err(|_| "saved effect presentation exceeds host index".into())
}
impl WorldEffects {
    fn checkpoint_table_revision(&self) -> Option<[u8; 32]> {
        self.tables.as_ref().map(|tables| {
            let mut digest = blake3::Hasher::new();
            digest.update(b"fighting-force-impact-tables-v1");
            let (sine, cosine) = tables.source_words();
            for words in [sine, cosine] {
                digest.update(&(words.len() as u64).to_le_bytes());
                for word in words {
                    digest.update(&word.to_le_bytes());
                }
            }
            *digest.finalize().as_bytes()
        })
    }
    pub(crate) fn checkpoint_value(&self) -> Result<WorldEffectsSnapshot, String> {
        if self.action_effects.next_index
            >= fighting_force_pc_core::pc_player_action_effect::EFFECT_COUNT
        {
            return Err("live casing ring cursor exceeds its16 slots".into());
        }
        Ok(WorldEffectsSnapshot {
            records: encode_rows(&self.pool.records),
            casing_records: encode_rows(&self.action_effects.records),
            next_casing: u8::try_from(self.action_effects.next_index)
                .map_err(|_| "saved casing ring cursor exceeds disk field")?,
            table_revision: self.checkpoint_table_revision(),
            line_presentations: self
                .line_presentations
                .iter()
                .map(|v| {
                    Ok(LineValue {
                        slot: u32::try_from(v.slot).map_err(|_| "line slot exceeds disk field")?,
                        descriptor: v.descriptor,
                        start: v.start,
                        end: v.end,
                        endpoint_widths: v.endpoint_widths,
                        color: v.color,
                    })
                })
                .collect::<Result<_, String>>()?,
            jet_presentations: self
                .jet_presentations
                .iter()
                .map(|v| {
                    Ok(JetValue {
                        slot: u32::try_from(v.slot).map_err(|_| "Jet slot exceeds disk field")?,
                        model: v.model,
                        position: v.position,
                        end: v.end,
                        variant: v.variant,
                        age: v.age,
                    })
                })
                .collect::<Result<_, String>>()?,
        })
    }
    ///Use a source-prepared baseline whose enclosing content receipts were checked.
    ///All conversion and validation is detached; no reset/tick/allocation runs.
    pub(crate) fn with_checkpoint_value(
        &self,
        saved: WorldEffectsSnapshot,
    ) -> Result<Self, String> {
        if saved.table_revision != self.checkpoint_table_revision() {
            return Err("saved immutable effect tables differ from prepared source".into());
        }
        if usize::from(saved.next_casing)
            >= fighting_force_pc_core::pc_player_action_effect::EFFECT_COUNT
        {
            return Err("saved casing ring cursor exceeds its16 slots".into());
        }
        if saved.line_presentations.len() > EFFECT_SLOTS
            || saved.jet_presentations.len() > EFFECT_SLOTS
        {
            return Err("saved effect presentations exceed shared pool capacity".into());
        }
        let records = decode_rows(saved.records)?;
        let casing_records = decode_rows(saved.casing_records)?;
        let mut seen = std::collections::BTreeSet::new();
        let line_presentations = saved
            .line_presentations
            .into_iter()
            .map(|v| {
                Ok(LineView {
                    slot: presentation_slot(v.slot, &mut seen)?,
                    descriptor: v.descriptor,
                    start: v.start,
                    end: v.end,
                    endpoint_widths: v.endpoint_widths,
                    color: v.color,
                })
            })
            .collect::<Result<_, String>>()?;
        let jet_presentations = saved
            .jet_presentations
            .into_iter()
            .map(|v| {
                Ok(JetTrailView {
                    slot: presentation_slot(v.slot, &mut seen)?,
                    model: v.model,
                    position: v.position,
                    end: v.end,
                    variant: v.variant,
                    age: v.age,
                })
            })
            .collect::<Result<_, String>>()?;
        Ok(Self {
            pool: ImpactParticlePool { records },
            action_effects: PlayerActionEffects {
                records: casing_records,
                next_index: usize::from(saved.next_casing),
            },
            tables: self.tables.clone(),
            line_presentations,
            jet_presentations,
        })
    }
}

