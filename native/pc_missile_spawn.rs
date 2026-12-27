//! Missile creation requested by PC 0040e0d0. Pool allocation, posing,
//! movement, impact, and rendering remain separate systems.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MissileSpawn {
    pub model_id: i32,
    pub position: [i32; 3],
    /// PC item record +0x10 uses the player's heading multiplied by 32.
    pub heading: i16,
    pub speed: i16,
    /// Actor slot chosen by PC 0042b9a0, or -1 without a front target lock.
    pub target_actor: i16,
    pub owner: i16,
}

/// The source asks the item pool for a free slot *before* playing sound 0x15.
/// Call this only when allocation succeeded; the caller owns that ordering.
pub fn launch(
    weapon_model: i32,
    hand_point: [i32; 3],
    heading_index: i16,
    owner: i16,
    target_locked: bool,
    selected_actor: i16,
) -> MissileSpawn {
    let seeking = weapon_model == 0x1f9;
    MissileSpawn {
        model_id: if seeking { 0x23e } else { 0x23c },
        position: hand_point,
        heading: heading_index.wrapping_shl(5),
        speed: if seeking { 0x80 } else { 0x100 },
        target_actor: if target_locked { selected_actor } else { -1 },
        owner,
    }
}
