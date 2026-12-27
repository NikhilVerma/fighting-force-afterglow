//! Suit corpse lifetime from FFORCE.EXE `00433780`.
//!
//! `00438ef0` enters death and sets actor+0x77 to one. This function covers
//! subsequent callback ticks only. The caller's actor dispatch must stop
//! visiting a slot once its type becomes -1.

use crate::pc_level_data::pe_offset;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CorpseState {
    pub first_word: i32,      // actor+0x00
    pub character_type: i16,  // actor+0x34
    pub death_ticks: i8,      // actor+0x77
    pub animation_flags: u32, // actor+0x1c
    pub animation_frame: i16, // actor+0x54
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CorpseGlobals {
    pub removal_count: i32,    // 00952364; low word increments on removal
    pub drop_pattern: [u8; 8], // 0046e2b8
}

impl CorpseGlobals {
    pub fn from_exe(exe: &[u8]) -> Result<Self, String> {
        let at = pe_offset(exe, 0x0046_e2b8)?;
        let drop_pattern = exe
            .get(at..at + 8)
            .ok_or("PC corpse drop pattern outside FFORCE.EXE")?
            .try_into()
            .map_err(|_| "PC corpse drop pattern has wrong length")?;
        Ok(Self { removal_count: 0, drop_pattern })
    }

    /// PC `00433780` consumes a word only for odd removal counts. The
    /// caller draws that word first, at return site `0043387d`.
    pub fn finish_removal(&mut self, random_word: Option<u32>) -> Result<Option<i32>, String> {
        let drop_item_id = if self.removal_count & 1 != 0 {
            let word = random_word.ok_or("PC corpse removal needs one RNG word")? as i32;
            let pattern_index = ((self.removal_count >> 1) & 7) as usize;
            Some(if self.drop_pattern[pattern_index] == 0 {
                0x251 + word % 4
            } else {
                0x24e + (word & 1)
            })
        } else {
            if random_word.is_some() {
                return Err("even PC corpse removal must not draw RNG".into());
            }
            None
        };
        let low = (self.removal_count as u16).wrapping_add(1);
        self.removal_count = (self.removal_count & !0xffff) | i32::from(low);
        Ok(drop_item_id)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CorpseEvents {
    pub removed: bool,
    pub drop_item_id: Option<i32>,
    pub run_animation_callback: bool,
}

/// One PC suit callback after death entry. `random_value` is the signed return
/// from `00453610`; consumed only if the removal count is odd.
pub fn tick_corpse(
    actor: &mut CorpseState,
    globals: &mut CorpseGlobals,
    random_value: i32,
) -> CorpseEvents {
    if actor.death_ticks == 0 {
        return CorpseEvents::default();
    }
    actor.death_ticks = actor.death_ticks.wrapping_add(1);
    let mut out = CorpseEvents::default();
    if actor.death_ticks > 60 {
        actor.first_word = 0;
        actor.character_type = -1;
        out.removed = true;
        out.drop_item_id = globals
            .finish_removal((globals.removal_count & 1 != 0).then_some(random_value as u32))
            .expect("corpse callback supplies a word on odd removals");
    }
    if actor.animation_flags & 0x1000 != 0 {
        out.run_animation_callback = true;
        actor.animation_frame = actor.animation_frame.wrapping_add(1);
    }
    out
}


