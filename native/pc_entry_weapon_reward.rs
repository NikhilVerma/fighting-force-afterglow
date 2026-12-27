//! Walkout reward at the next PC stage entry (0044102D..004410C4).
//! The caller consumes the entitlement and draws once per configured player,
//! before checking health. Allocation and hand ownership belong to the game.
use crate::{pc_level_data::pe_offset, pc_stage_initial_state::item_default_use_count};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RewardHand { Left, Right }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntryWeaponReward {
    pub model: i32,
    pub uses: i16,
    pub hand: RewardHand,
}

#[derive(Clone, Copy, Debug)]
pub struct EntryWeaponChoices { models: [i16; 4] }

impl EntryWeaponChoices {
    pub fn from_executable(exe: &[u8]) -> Result<Self, String> {
        let offset = pe_offset(exe, 0x0046_e668)?;
        let bytes = exe.get(offset..offset + 8).ok_or("short entry weapon reward table")?;
        Ok(Self { models: std::array::from_fn(|i| i16::from_le_bytes([bytes[i*2], bytes[i*2+1]])) })
    }

    pub fn choose(self, word: u32) -> EntryWeaponReward {
        let model = self.models[(word & 3) as usize];
        EntryWeaponReward {
            model: i32::from(model),
            uses: i16::from(item_default_use_count(model)),
            // Source +7D is the native left-hand link; +7E is right.
            hand: if model == 0x1f8 { RewardHand::Left } else { RewardHand::Right },
        }
    }
}
