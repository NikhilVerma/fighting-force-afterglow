//! Equipped enemy event-0x400 contact from PC 00433780 -> 0042b4d0.
use fighting_force_pc_core::pc_collision_math::{approximate_distance, enemy_angle_and_distance};

use super::{hit_reaction::ReactionClip, world_collision::FixedPoint};

pub fn can_hit_player(
    hit_mask: u16,
    player_action: i32,
    point: [i32; 3],
    player_position: FixedPoint,
) -> bool {
    if hit_mask & 1 != 0 || unavailable_action(player_action) {
        return false;
    }
    approximate_distance(
        point[0] >> 16,
        point[2] >> 16,
        player_position.x >> 16,
        player_position.z >> 16,
    ) < 0x78
}

/// Actor +0x0c exclusions from 0042b4d0. Two slots may share one ADT name
/// while landing on opposite sides of this gate (GETUP1 is one example).
pub fn unavailable_action(action: i32) -> bool {
    matches!(action,
        0x93 | 0x9a | 0x95 | 0x96 | 0x29 | 0x84 |
        0xb1..=0xb3 | 0xb4..=0xbd | 0x82 | 0x83 | 0x4d |
        0xa7 | 0xa9 | 0x21 | 0x94 | 0xac
    )
}

/// 0042b4d0 uses 00430f60's full-turn bearing. A held hit chooses the
/// first light clip without an extra RNG draw, unlike an unarmed suit hit.
pub fn reaction(
    exe: &[u8],
    player_position: FixedPoint,
    player_heading: u16,
    attacker_position: FixedPoint,
    health: i16,
    accumulated_hit: i16,
) -> Result<ReactionClip, String> {
    let bearing = enemy_angle_and_distance(
        exe,
        player_position.x >> 16,
        player_position.z >> 16,
        attacker_position.x >> 16,
        attacker_position.z >> 16,
    )?.angle_u16;
    let relative = (i32::from(player_heading).wrapping_sub(0x200)
        .wrapping_mul(0x20)
        .wrapping_sub(i32::from(bearing))) as i16;
    Ok(match (health == 0 || accumulated_hit > 0x30, relative < 0) {
        (true, true) => ReactionClip::FallRear,
        (true, false) => ReactionClip::FallFront,
        (false, true) => ReactionClip::RearA,
        (false, false) => ReactionClip::FrontA,
    })
}


