//! Actor selection for PC 00439440 after its ordered stage-object scan.
//! The caller owns damage, sound, particles, inventory, and reaction state.

use crate::pc_collision_math::approximate_distance;
use crate::pc_held_item_actor_contact::base_damage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FreeItemActor {
    pub slot: u8,
    pub kind: i16,
    pub action: i32,
    pub grace: i16,
    /// Kept for the host damage continuation; 00439440's selector itself
    /// relies on actor type/action/grace and a vertical gate.
    pub health: i16,
    pub position: [i32; 2],
    /// PC actor +0x2c plus +0x10; the callback rejects values below
    /// -0x1000000 before its horizontal distance test.
    pub vertical_sum: i32,
    /// Whether PC character-type table 00c79780 has a loaded entry.
    pub loaded: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FreeItemHitPlan {
    /// `00439440` skips `0043c380` altogether for models outside its
    /// constant and executable-table ranges.
    pub base_damage: Option<i32>,
    /// Heavy models clear the victim's held-item state a second time.
    pub release_victim_item: bool,
    pub nonlethal_reaction_slot: i32,
}

/// Model and loaded-animation decisions after 00439440 selects an actor.
/// A lethal result always chooses slot 0x93 after the separate damage step.
pub fn hit_plan(
    exe: &[u8], model: i32, has_fall_slot: bool, has_dizzy_slot: bool,
) -> Result<FreeItemHitPlan, String> {
    let base_damage = (matches!(model, 0x23c | 0x23e | 0x25c | 0x2b7 | 0x2c4..=0x2c6 | 0x198)
        || (0x1dc..=0x233).contains(&model))
        .then(|| base_damage(exe, model)).transpose()?;
    let release_victim_item = model >= 0x20a
        || matches!(model, 0x2b7 | 0x2c4..=0x2c6 | 0x198);
    let nonlethal_reaction_slot = if !release_victim_item {
        0x85
    } else if has_fall_slot {
        0x93
    } else if has_dizzy_slot {
        0xea
    } else {
        0x85
    };
    Ok(FreeItemHitPlan { base_damage, release_victim_item, nonlethal_reaction_slot })
}

/// PC 00418f00 initializes 54 runtime radii, overriding types 16 and 17.
pub fn actor_radius(kind: i16) -> Option<i32> {
    (0..54)
        .contains(&kind)
        .then_some(if matches!(kind, 16 | 17) { 0x1a0 } else { 0x78 })
}

/// PC 0042afd0's action filter, called by 00439440 before the distance test.
pub fn excludes_item_contact(action: i32) -> bool {
    matches!(
        action,
        0x93 | 0x9a | 0x95 | 0x96 | 0x29 | 0x84 | 0xb1
            ..=0xbd | 0x82 | 0x83 | 0x4d | 0xa7 | 0xa9 | 0x21 | 0x94 | 0xac
    )
}

/// 00439440 skips its victim response for these in-range actions and
/// continues scanning later actor slots. It returns zero if none is hit.
pub fn suppresses_item_damage(action: i32) -> bool {
    matches!(
        action,
        0xfd | 0x9c | 0xfc | 0x9b | 0x93 | 0x9a | 0xbf | 0x95 | 0x96 | 0x94
    )
}

/// Select the first eligible original actor slot. Mode two checks only the
/// two player slots; the normal solo game scans all eight.
pub fn first_actor_contact(
    owner: i16,
    point: [i32; 3],
    game_mode: i32,
    actors: &[FreeItemActor],
) -> Option<u8> {
    (0..8).find_map(|slot| {
        actors
            .iter()
            .find(|actor| actor.slot == slot)
            .and_then(|actor| {
                if actor.slot >= 8 {
                    return None;
                }
                if i16::from(actor.slot) == owner
                    || (game_mode == 2 && actor.slot > 1)
                    || actor.kind == -1
                    || matches!(actor.kind, 0x11 | 0x33)
                    || actor.grace != 0
                    || !actor.loaded
                    || matches!(actor.action, 0xcd | 0xcb)
                    || actor.vertical_sum <= -0x1000001
                    || excludes_item_contact(actor.action)
                    || suppresses_item_damage(actor.action)
                {
                    return None;
                }
                let radius = actor_radius(actor.kind)?;
                let distance = approximate_distance(
                    point[0] >> 16,
                    point[2] >> 16,
                    actor.position[0] >> 16,
                    actor.position[1] >> 16,
                );
                (distance <= radius).then_some(actor.slot)
            })
    })
}


