//! Actor-pair transition from PC 0044e7f0 after the walking X gate.
//!
//! The caller supplies the selected nearby actor and its current effective
//! action. Item release, sound playback, and animation selection are returned
//! as ordered requests for their respective world subsystems.

use crate::pc_actor_spawn::ACTOR_BYTES;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrappleRequests {
    pub player_slot: usize,
    pub target_slot: usize,
    pub drop_actors: [usize; 2],
    pub sound: Option<GrappleSound>,
    pub animation_slots: [(usize, u32); 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrappleSound {
    pub id: u32,
    pub channel: u32,
    pub volume: u32,
}

fn i16_at(actor: &[u8; ACTOR_BYTES], offset: usize) -> i16 {
    i16::from_le_bytes(actor[offset..offset + 2].try_into().unwrap())
}
fn i32_at(actor: &[u8; ACTOR_BYTES], offset: usize) -> i32 {
    i32::from_le_bytes(actor[offset..offset + 4].try_into().unwrap())
}

/// Source-level guard inputs for `0044e7f0`. The ECS supplies these from
/// named actor state; only the PC boundary below reads raw actor offsets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GrappleCandidate {
    pub angle_error: i16,
    pub target_type: i16,
    pub target_locked: bool,
    pub target_health: i16,
    pub target_held: bool,
    pub effective_action: i32,
    pub default_action: i32,
}

pub fn can_grapple(candidate: GrappleCandidate) -> bool {
    (-0x2000..=0x2000).contains(&candidate.angle_error)
        && candidate.target_type != 0x32
        && !candidate.target_locked
        && candidate.target_health > 0
        && !candidate.target_held
        && (candidate.effective_action == candidate.default_action
            || (0x39..=0x40).contains(&candidate.effective_action)
            || matches!(candidate.effective_action, 0xec | 0x52 | 0x67 | 0x71 | 0x6c))
}

/// Return `None` when an original `0044e7f0` gate rejects the selected actor.
pub fn begin_grapple(
    actors: &[[u8; ACTOR_BYTES]; 8],
    player_slot: usize,
    target_slot: usize,
    angle_error: i16,
    target_action: i32,
) -> Result<Option<GrappleRequests>, String> {
    if player_slot >= actors.len() || target_slot >= actors.len() || player_slot == target_slot {
        return Err("PC grapple actor slot outside paired actor pool".into());
    }
    let target = &actors[target_slot];
    if !can_grapple(GrappleCandidate {
        angle_error,
        target_type: i16_at(target, 0x34),
        target_locked: i16_at(target, 0x58) != -1,
        target_health: i16_at(target, 0x42),
        target_held: target[0x78] != 0xff,
        effective_action: target_action,
        default_action: i32_at(target, 0xc8),
    }) {
        return Ok(None);
    }

    let kind = i16_at(&actors[player_slot], 0x34);
    // 0044e7f0 calls 00432330 for target, then holder, before links/sound.
    let sound_id = match kind {
        0 => Some(0x30),
        1 => Some(0x44),
        2 => Some(0x54),
        3 => Some(0x68),
        _ => None,
    };
    Ok(Some(GrappleRequests {
        player_slot,
        target_slot,
        drop_actors: [target_slot, player_slot],
        sound: sound_id.map(|id| GrappleSound {
            id,
            channel: 0xff,
            volume: 0x1800,
        }),
        animation_slots: [(player_slot, 0xa6), (target_slot, 0xab)],
    }))
}

/// Apply the paired link writes after both `drop_actors` have released items.
pub fn apply_grapple_links(actors: &mut [[u8; ACTOR_BYTES]; 8], requests: &GrappleRequests) {
    let (player_slot, target_slot) = (requests.player_slot, requests.target_slot);
    actors[player_slot][0x79] = 0;
    actors[player_slot][0x7a] = target_slot as u8;
    actors[target_slot][0x78] = player_slot as u8;
    actors[target_slot][0x79] = 0;
    actors[target_slot][0x7b] = 0x7f;
}
