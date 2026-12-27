//! Actor eligibility and hit radius from BIKE callback 00435cc0 -> 00435b30.

use crate::pc_collision_math::approximate_distance;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BikeContactCandidate {
    pub actor_type: i16,
    pub action: i32,
    pub health: i16,
    /// Actor +0x50 must be zero before the bike can contact it.
    pub pending_hit: i16,
    /// Actor +0x78 must be -1 (no owner/held link).
    pub owner_link: i8,
    pub x: i32,
    pub z: i32,
}

/// The PC scan is in actor-slot order and checks strict distance below 0x40.
pub fn reaches(front_x: i32, front_z: i32, target: BikeContactCandidate) -> bool {
    target.pending_hit == 0
        && target.owner_link == -1
        && !matches!(target.actor_type, -1 | 0x11 | 0x33)
        && !matches!(target.action, 0x93 | 0x94 | 0xa7)
        && target.health > 0
        && approximate_distance(front_x, front_z, target.x, target.z) < 0x40
}


