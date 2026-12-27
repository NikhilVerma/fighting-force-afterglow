//! Ordered PC animation-bank binding at the asset boundary.
//! Source00418f00 aliases actor tables;00431ad0 overwrites individual slots.
use crate::{
    pc_actor_animation::slot_definitions,
    pc_campaign_character_registry::{AnimationBankBinding, LoadedAnimationBank},
};
use std::{collections::BTreeMap, sync::Arc};



/// Opaque source table identity. Engine callers use actor/slot identities.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct AnimationTableId(pub(crate) u32);

impl AnimationTableId {
    ///439A60's immediate HIT4 placement uses actual animation-table identity.
    pub fn held_punch_contact_offset(self) -> i32 {
        if matches!(self.0,0x00c5ba08 | 0x00c5be90 | 0x00c5c7a0 | 0x00c5d9c0) {24}
        else if self.0==0x00c5d538 {64} else {-64}
    }

    ///00435000: these four forward-facing THROW1 banks keep their heading
    ///at completion. Other banks reverse before the common close decision.
    pub fn reverses_heading_after_forward_throw(self) -> bool {
        !matches!(self.0,0x00c5ba08 | 0x00c5be90 | 0x00c5c7a0 | 0x00c5d9c0)
    }

    /// 00435060: these animation banks finish low kick 0x1c in get-up 0x95.
    pub fn low_kick_requires_get_up(self) -> bool {
        matches!(self.0, 0x00c5ba08 | 0x00c5be90 | 0x00c5c7a0 | 0x00c5d9c0)
    }
}

#[cfg(feature = "owner-data")]
pub fn actor_table(actor: u16) -> Result<AnimationTableId, String> {
    crate::pc_local_catalog::get()?.characters.actor_tables.get(&actor)
        .copied().map(AnimationTableId)
        .ok_or_else(|| format!("No animation table for actor {actor}"))
}

fn selector_table(selector: u32) -> Result<AnimationTableId, String> {
    match selector {
        u32::MAX => Ok(AnimationTableId(0x00c5_d0b0)),
        0xffff_fffe => Ok(AnimationTableId(0x00c5_d538)),
        0xffff_fffd => Ok(AnimationTableId(0x00c5_d9c0)),
        kind => {
            actor_table(u16::try_from(kind).map_err(|_| "animation selector exceeds actor range")?)
        }
    }
}

/// Keep repeated selectors in callback order. Later clips can replace earlier ones.
#[cfg(feature = "owner-data")]
pub fn ordered_banks(stage: &str) -> Result<Vec<AnimationBankBinding>, String> {
    let (_, entry) = crate::pc_local_catalog::get()?.stage(stage)?;
    Ok(entry.banks.iter().map(|&(selector, adt_record)| {
        AnimationBankBinding { selector, adt_record }
    }).collect())
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BoundAnimationClip {
    pub bank_index: usize,
    pub clip_index: usize,
    pub name: String,
    /// Byte offset within the ADT record, before its name/header.
    pub offset: usize,
    pub frame_count: u32,
    pub metadata_flags: u16,
}

/// Cold table projection. It does not model stale pointers into reused WAD
/// memory on a warm stage handoff; callers must verify that lifetime separately.
pub struct ColdAnimationBindings {
    tables: BTreeMap<AnimationTableId, BTreeMap<u16, BoundAnimationClip>>,
    flags: BTreeMap<u16, u16>,
}

impl ColdAnimationBindings {
    pub fn resolve(exe: &[u8], banks: &[LoadedAnimationBank]) -> Result<Self, String> {
        let definitions = slot_definitions(exe)?;
        let mut result = Self {
            tables: BTreeMap::new(),
            flags: BTreeMap::new(),
        };
        for (bank_index, bank) in banks.iter().enumerate() {
            let table = selector_table(bank.selector)?;
            let bytes = bank
                .region
                .get(..bank.declared_len)
                .ok_or("ADT region is shorter than declared length")?;
            let mut cursor = 0usize;
            let mut clip_index = 0usize;
            loop {
                let first = *bytes.get(cursor).ok_or("ADT lacks a declared terminator")?;
                if first == 0 {
                    break;
                }
                let header = bytes
                    .get(cursor..cursor.checked_add(16).ok_or("ADT cursor overflow")?)
                    .ok_or("short ADT header")?;
                let name_len = header[..8].iter().position(|b| *b == 0).unwrap_or(8);
                let name = &header[..name_len];
                let length = u32::from_le_bytes(header[8..12].try_into().unwrap()) as usize;
                let frames = u32::from_le_bytes(header[12..16].try_into().unwrap());
                let minimum = (frames as usize)
                    .checked_mul(4)
                    .and_then(|n| n.checked_add(8))
                    .ok_or("ADT frame count overflow")?;
                if frames == 0 || length < minimum {
                    return Err("invalid ADT clip length/frame count".into());
                }
                let end = cursor
                    .checked_add(8)
                    .and_then(|n| n.checked_add(length))
                    .ok_or("ADT length overflow")?;
                if end > bytes.len() {
                    return Err("ADT clip exceeds declared record".into());
                }
                for definition in definitions.iter().filter(|row| row.name == name) {
                    result
                        .flags
                        .insert(definition.slot, definition.metadata_flags);
                    result.tables.entry(table).or_default().insert(
                        definition.slot,
                        BoundAnimationClip {
                            bank_index,
                            clip_index,
                            name: String::from_utf8(name.to_vec()).map_err(|e| e.to_string())?,
                            offset: cursor,
                            frame_count: frames,
                            metadata_flags: definition.metadata_flags,
                        },
                    );
                }
                cursor = end;
                clip_index += 1;
            }
        }
        // The original metadata flag table is global, even for distinct
        // actor pointer tables. A later binding owns its final slot flags.
        for table in result.tables.values_mut() {
            for (slot, clip) in table.iter_mut() {
                clip.metadata_flags = *result.flags.get(slot).expect("bound slot has metadata");
            }
        }
        Ok(result)
    }

    pub fn bindings(
        &self,
        actor: u16,
    ) -> Result<impl Iterator<Item = (u16, &BoundAnimationClip)>, String> {
        let table = actor_table(actor)?;
        Ok(self
            .tables
            .get(&table)
            .into_iter()
            .flat_map(|rows| rows.iter().map(|(&slot, clip)| (slot, clip))))
    }

    pub fn binding(&self, actor: u16, slot: u16) -> Result<Option<&BoundAnimationClip>, String> {
        Ok(self
            .tables
            .get(&actor_table(actor)?)
            .and_then(|rows| rows.get(&slot)))
    }

    /// Decode only the clips actually bound for this actor, with the angle
    /// count copied by PC00443680 from ACH+24 to its runtime header+20.
    /// Keep each bank's complete region: sparse angle reads can cross the
    /// declared clip or record boundary in PC004488f0.
    pub fn decode_actor(
        &self,
        actor: u16,
        ach: &[u8],
        banks: &[LoadedAnimationBank],
    ) -> Result<BTreeMap<u16, Arc<crate::pc_assets::AnimationClip>>, String> {
        let angle_count = u32::from_le_bytes(
            ach.get(24..28)
                .ok_or("short ACH animation header")?
                .try_into()
                .unwrap(),
        ) as usize;
        let mut decoded = BTreeMap::new();
        let mut cache = BTreeMap::new();
        for (slot, binding) in self.bindings(actor)? {
            let key = (binding.bank_index, binding.offset);
            if !cache.contains_key(&key) {
                let bank = banks
                    .get(binding.bank_index)
                    .ok_or("bound ADT bank is unavailable")?;
                let region = bank
                    .region
                    .get(binding.offset..)
                    .ok_or("bound ADT offset is unavailable")?;
                let length = u32::from_le_bytes(
                    region
                        .get(8..12)
                        .ok_or("short bound ADT header")?
                        .try_into()
                        .unwrap(),
                ) as usize;
                let record_len = length.checked_add(8).ok_or("bound ADT size overflow")?;
                let mut clips =
                    crate::pc_assets::animation_clips_region(region, record_len, angle_count)
                        .map_err(|e| {
                            format!(
                                "actor {actor} slot {slot:#x} {}/{}: {e}",
                                bank.adt_record, binding.name
                            )
                        })?;
                if clips.len() != 1 {
                    return Err("bound ADT decode did not produce one clip".into());
                }
                let clip = clips.remove(0);
                if clip.name != binding.name || clip.frames.len() != binding.frame_count as usize {
                    return Err("bound ADT metadata changed before decode".into());
                }
                cache.insert(key, Arc::new(clip));
            }
            decoded.insert(slot, Arc::clone(&cache[&key]));
        }
        Ok(decoded)
    }

    ///Only names actually matched by431AD0, preserving matched-zero writes.
    pub fn metadata_entries(&self)->impl Iterator<Item=(u16,u16)>+'_ {
        self.flags.iter().map(|(&slot,&flags)|(slot,flags))
    }

    pub fn metadata_flags(&self, slot: u16) -> u16 {
        self.flags.get(&slot).copied().unwrap_or(0)
    }
}
