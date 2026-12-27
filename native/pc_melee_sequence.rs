//! PC `0042d820` LEV11.MVS melee tables and `0042aa50` sequence choices.
//!
//! The MVS block stores a random-choice table followed by triples. The
//! middle word of each triple is an executable class ID, replaced at load
//! time by the PC action slot; item classification bits are packed into the
//! high half of corresponding random choices. Keep those PC words at this
//! boundary so the decision function can use the original table verbatim.

use crate::pc_level_data::pe_offset;

const CLASS_TABLE: u32 = 0x0046_bf50;

fn word(bytes: &[u8], at: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(
        bytes
            .get(at..at + 4)
            .ok_or("short PC melee table word")?
            .try_into()
            .unwrap(),
    ))
}

fn exe_word(exe: &[u8], va: u32) -> Result<u32, String> {
    word(exe, pe_offset(exe, va)?)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeleeSequence {
    /// PC `00c5de70`: number of entries in the random choice table.
    pub choices: Vec<u32>,
    /// PC `00c5de78`: loaded action/timer words, addressed by choice index.
    pub actions: Vec<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeleeSequences {
    pub profiles: Vec<MeleeSequence>,
}

impl MeleeSequences {
    /// Translate the same LEV11.MVS blocks transformed by PC `0042d820`.
    pub fn from_mvs(exe: &[u8], mvs: &[u8]) -> Result<Self, String> {
        let mut profiles = Vec::new();
        let mut at = 0usize;
        while at < mvs.len() {
            let words = word(mvs, at)? as usize;
            let count = word(mvs, at + 4)? as usize;
            if words < 2 || count == 0 {
                return Err("invalid PC melee profile header".into());
            }
            let end = at
                .checked_add(
                    words
                        .checked_mul(4)
                        .ok_or("PC melee profile size overflow")?,
                )
                .ok_or("PC melee profile size overflow")?;
            let actions_at = at
                .checked_add(8 + count.checked_mul(4).ok_or("PC melee offset overflow")?)
                .ok_or("PC melee offset overflow")?;
            if end > mvs.len() || actions_at > end {
                return Err("PC melee profile extends outside MVS".into());
            }
            let mut choices = (0..count)
                .map(|index| word(mvs, at + 8 + index * 4))
                .collect::<Result<Vec<_>, _>>()?;
            let raw_actions = (actions_at..end)
                .step_by(4)
                .map(|cursor| word(mvs, cursor).map(|value| value as i32))
                .collect::<Result<Vec<_>, _>>()?;
            let mut actions = raw_actions.clone();
            for choice in &mut choices {
                let mut action_index = *choice as usize;
                loop {
                    let class_id = u32::try_from(
                        *raw_actions
                            .get(action_index)
                            .ok_or("PC melee choice points outside action table")?,
                    )
                    .map_err(|_| "negative PC melee class ID")?;
                    let mask = exe_word(exe, CLASS_TABLE + class_id * 8 + 4)?;
                    if mask != 0 {
                        *choice |= (mask | 0xffff_8000).wrapping_shl(16);
                    }
                    if *raw_actions
                        .get(action_index + 2)
                        .ok_or("PC melee choice lacks continuation word")?
                        == 0
                    {
                        break;
                    }
                    action_index += 3;
                }
            }
            for action_index in (1..actions.len()).step_by(3) {
                let class_id = u32::try_from(actions[action_index])
                    .map_err(|_| "negative PC melee class ID")?;
                let action = exe_word(exe, CLASS_TABLE + class_id * 8)?;
                actions[action_index] = action as i32;
            }
            profiles.push(MeleeSequence { choices, actions });
            at = end;
        }
        Ok(Self { profiles })
    }

    pub fn profile(&self, index: u8) -> Result<&MeleeSequence, String> {
        self.profiles
            .get(index as usize)
            .ok_or_else(|| "PC melee sequence index outside MVS".into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnarmedSequenceInput {
    pub current_slot: i32,
    pub current_frame: i32,
    pub idle_slot: i32,
    pub timer: i32,
    pub cursor: i32,
    pub tick: i32,
    pub target_eligible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnarmedSequenceDecision {
    pub requested_slot: Option<i32>,
    pub timer: i32,
    pub cursor: i32,
    pub random_consumed: usize,
}

/// The unarmed `0042aa50` path. Item-dependent choices and the `0xa6`
/// geometry special case are explicit boundaries rather than approximations.
pub fn advance_unarmed(
    sequence: &MeleeSequence,
    input: UnarmedSequenceInput,
    random_words: &[u32],
) -> Result<UnarmedSequenceDecision, String> {
    advance_with_item_mask(sequence, input, random_words, None)
}

/// `0042aa50` choice filtering with an equipped item's executable class
/// mask (`0046e8f0[model]`). `None` is the original unarmed branch.
pub fn advance_with_item_mask(
    sequence: &MeleeSequence,
    input: UnarmedSequenceInput,
    random_words: &[u32],
    item_mask: Option<u32>,
) -> Result<UnarmedSequenceDecision, String> {
    let mut source = crate::pc_rng_stream::ObservedDrawWords::new(random_words);
    advance_with_source(sequence, input, &mut source, item_mask)
}

/// Same PC branch, requesting each word when the sequence reaches its
/// original `00453610` call.
pub fn advance_with_source(
    sequence: &MeleeSequence,
    input: UnarmedSequenceInput,
    source: &mut dyn crate::pc_rng_stream::RandomWordSource,
    item_mask: Option<u32>,
) -> Result<UnarmedSequenceDecision, String> {
    advance_with_grab_adapter(sequence, input, source, item_mask,
        || Err("PC unarmed 0xa6 geometry choice needs 0042a180 adapter".into()))
}

/// 0042aa50 calls 0042a180 only for an unarmed random GRAB1 candidate.
/// A rejected pair retries immediately; an accepted pair has already been
/// installed by the host before the action/timer words are consumed.
pub fn advance_with_grab_adapter(
    sequence: &MeleeSequence,
    input: UnarmedSequenceInput,
    source: &mut dyn crate::pc_rng_stream::RandomWordSource,
    item_mask: Option<u32>,
    mut try_grab: impl FnMut() -> Result<bool, String>,
) -> Result<UnarmedSequenceDecision, String> {
    let mut result = UnarmedSequenceDecision {
        requested_slot: None,
        timer: input.timer,
        cursor: input.cursor,
        random_consumed: 0,
    };
    let idle_request = || {
        if input.current_slot == input.idle_slot && input.current_frame != -1 {
            None
        } else {
            Some(input.idle_slot)
        }
    };
    if input.tick < input.timer || !input.target_eligible {
        result.requested_slot = idle_request();
        return Ok(result);
    }
    let cursor = usize::try_from(input.cursor).map_err(|_| "negative PC melee cursor")?;
    let threshold = *sequence
        .actions
        .get(cursor)
        .ok_or("PC melee cursor outside action table")?;
    let first = source.draw(crate::pc_rng_stream::DrawSource::MeleeEntryChoice)?;
    result.random_consumed = 1;
    let action_index = if ((first & 3) as i32) < threshold {
        cursor + 1
    } else {
        loop {
            let random = source.draw(crate::pc_rng_stream::DrawSource::MeleeFollowupChoice)?;
            result.random_consumed += 1;
            let choice = *sequence
                .choices
                .get(random as usize % sequence.choices.len())
                .ok_or("PC melee random choice outside table")?;
            if choice & 0x8000_0000 != 0 {
                let class_bits = (choice >> 16) & 0x3fff;
                if !item_mask.is_some_and(|mask| mask & class_bits != 0) {
                    continue;
                }
            } else if item_mask.is_some() {
                continue;
            }
            let selected = (choice & 0xffff) as usize;
            let action = *sequence
                .actions
                .get(selected)
                .ok_or("PC melee choice points outside action table")?;
            if action == 0xa6 && item_mask.is_none() {
                if !try_grab()? { continue; }
            }
            break selected;
        }
    };
    let action = *sequence
        .actions
        .get(action_index)
        .ok_or("PC melee selected action outside table")?;
    result.requested_slot = if action == 0x45 {
        idle_request()
    } else {
        Some(action)
    };
    let duration = *sequence
        .actions
        .get(action_index + 1)
        .ok_or("PC melee action lacks duration")?;
    result.timer = input.tick.wrapping_add(duration);
    result.cursor = i32::try_from(action_index + 2).map_err(|_| "PC melee cursor exceeds i32")?;
    Ok(result)
}



/// PC0042aa50 excludes these target actions before consuming sequence RNG.
/// 0044e2a0 normalizes locomotion aliases, but none alias to these six slots.
/// This gate controls new melee choices, not existing contacts or firearms.
pub fn target_action_allows_melee(action: i32) -> bool {
    !matches!(action, 0x21 | 0x9e | 0x27 | 0x95 | 0x96 | 0x97)
}
