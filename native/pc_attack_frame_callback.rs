//! PC `00410210` and `00410350` animation callbacks, including their shared
//! flagged player branch.
//!
//! The caller supplies the actor selected by the original callback table.
//! `0044a6c0`'s transform-table reset is returned to the asset owner; this
//! module only mutates fields in the actor record itself.

use crate::pc_actor_spawn::ACTOR_BYTES;
use crate::pc_audio::{generic_swoosh_sound, player_attack_sound, SoundRequest};

/// Slots whose PC `00c61ae0` callback entry is `00410350` for HAWK.ADT.
/// Source binding: `0041a590` and `0046c8b0` animation slot table.
pub fn generic_swoosh_callback_slot(slot: i32) -> bool {
    matches!(slot, 0x23 | 0x25 | 0x26 | 0x2b | 0x2c)
}

/// Hawk slots whose PC `00c61ae0` callback entry is `00410210`.
/// Verified against `0041a590` and HAWK.ADT in
/// `PC_PLAYER_ANIMATION_CALLBACK_AUDIT.md`.
pub fn unarmed_attack_callback_slot(slot: i32) -> bool {
    matches!(slot, 0 | 1 | 2 | 0x0b | 0x18 | 0x19
        | 0x1a | 0x1b | 0x1c | 0x22 | 0x9f | 0xa1)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttackFrameCallbackOutcome {
    pub sound: Option<SoundRequest>,
    /// The argument passed to PC `0044a6c0`; the asset owner resets its
    /// corresponding 18 transform rows.
    pub reset_transform_index: Option<u32>,
}

fn flagged_player_reset(
    actor_slot: usize,
    actor: &mut [u8; ACTOR_BYTES],
) -> Option<AttackFrameCallbackOutcome> {
    let flags = u32::from_le_bytes(actor[0x1c..0x20].try_into().unwrap());
    if flags & 0x8000 != 0 {
        if actor_slot < 2 {
            actor[0x62..0x64].copy_from_slice(&1i16.to_le_bytes());
            actor[0x64..0x66].copy_from_slice(&2i16.to_le_bytes());
            return Some(AttackFrameCallbackOutcome {
                sound: None,
                reset_transform_index: Some(actor_slot as u32 + 0x363),
            });
        }
        return Some(AttackFrameCallbackOutcome {
            sound: None,
            reset_transform_index: None,
        });
    }
    None
}

/// Apply `00410210` to one actor. Flag `0x8000` takes priority over sound.
pub fn apply_attack_frame_callback(
    actor_slot: usize,
    actor: &mut [u8; ACTOR_BYTES],
) -> AttackFrameCallbackOutcome {
    if let Some(effect) = flagged_player_reset(actor_slot, actor) {
        return effect;
    }
    let flags = u32::from_le_bytes(actor[0x1c..0x20].try_into().unwrap());
    let kind = i16::from_le_bytes(actor[0x34..0x36].try_into().unwrap());
    AttackFrameCallbackOutcome {
        sound: player_attack_sound(kind, flags),
        reset_transform_index: None,
    }
}

/// Apply `00410350`, including the same flagged player reset branch.
pub fn apply_generic_swoosh_callback(
    actor_slot: usize,
    actor: &mut [u8; ACTOR_BYTES],
) -> AttackFrameCallbackOutcome {
    if let Some(effect) = flagged_player_reset(actor_slot, actor) {
        return effect;
    }
    let flags = u32::from_le_bytes(actor[0x1c..0x20].try_into().unwrap());
    AttackFrameCallbackOutcome {
        sound: generic_swoosh_sound(flags),
        reset_transform_index: None,
    }
}
