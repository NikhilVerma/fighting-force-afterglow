//! Single-target actor contact gate from PC FFORCE.EXE 00439a60.
//!
//! The caller supplies the point made by 00438fb0 and the character radius
//! loaded from 00c77740. Stage-object contact in 004391c0 runs first and is
//! outside this actor predicate.

use crate::pc_collision_math::approximate_distance;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContactCandidate {
    pub attacker_index: i32,
    pub target_index: i32,
    pub extra_player_enabled: bool,
    pub target_type: i16,
    pub target_health: i16,
    pub target_slot: i32,
    /// Actor +0x2c vertical position tested by 00439a60.
    pub target_y_fixed_16_16: i32,
    pub target_lock: i16,
    pub prior_hit_mask: u16,
    pub target_animation_loaded: bool,
    pub point_x_fixed_16_16: i32,
    pub point_z_fixed_16_16: i32,
    pub target_x_fixed_16_16: i32,
    pub target_z_fixed_16_16: i32,
    pub target_radius: i16,
}

/// 0042afd0 rejects actor animation states that cannot receive this contact.
pub fn untouchable_slot(slot: i32) -> bool {
    matches!(slot, 0x93 | 0x9a | 0x95 | 0x96 | 0x29 | 0x84
        | 0xb1..=0xb3 | 0xb4..=0xbd | 0x82 | 0x83 | 0x4d
        | 0xa7 | 0xa9 | 0x21 | 0x94 | 0xac)
}

pub fn hits_candidate(input: ContactCandidate) -> bool {
    if !(0..8).contains(&input.target_index)
        || (!input.extra_player_enabled && input.target_index < 2)
        || input.target_index == input.attacker_index
        || input.target_type == -1
        || input.target_health <= 0
        || matches!(input.target_type, 0x11 | 0x33)
        || matches!(input.target_slot, 0xcd | 0xcb)
        || input.target_y_fixed_16_16 < 0
        || input.target_lock != 0
        || (input.prior_hit_mask & (1u16 << (input.target_index as u32 & 0x1f))) != 0
        || untouchable_slot(input.target_slot)
        || !input.target_animation_loaded
    {
        return false;
    }
    approximate_distance(
        input.point_x_fixed_16_16 >> 16,
        input.point_z_fixed_16_16 >> 16,
        input.target_x_fixed_16_16 >> 16,
        input.target_z_fixed_16_16 >> 16,
    ) <= i32::from(input.target_radius)
}
