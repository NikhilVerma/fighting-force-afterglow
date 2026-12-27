//! Suit close-range attack decision from PC FFORCE.EXE FUN_00435270.
//!
//! The caller owns animation selection and item-drop side effects. This
//! function returns the requested slot and records the exact decision gates.

use crate::pc_collision_math::enemy_angle_and_distance;

#[derive(Clone, Copy, Debug)]
pub struct AttackInput {
    pub global_flags: u8,
    pub tick: i32,
    pub cooldown: i32,
    pub slot: i32,
    pub slot_variant: i32,
    pub slot_variant_cc: i32,
    pub event_flags: u32,
    pub frame: i32,
    pub target_index: i32,
    pub mode: i32,
    pub x: i32,
    pub z: i32,
    pub heading: i16,
    pub target_slot: i32,
    pub target_x: i32,
    pub target_z: i32,
    pub target_heading: i16,
    pub target_enabled: bool,
    pub chance: u8,
    pub random_chance: u32,
    pub random_variant: u32,
    pub active_attacks: i32,
    pub attack_limit: i32,
    pub attack_budget: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttackDecision {
    pub attacked: bool,
    pub selected_slot: Option<i32>,
    pub cooldown: i32,
    pub active_attacks: i32,
    pub attack_budget: i32,
    pub budget_expiry: Option<i32>,
    pub drop_held_items: bool,
}

pub fn effective_slot(slot: i32, variant: i32, variant_cc: i32) -> i32 {
    match slot {
        0x4f | 0x50 | 0x51 | 0x46 | 0x49 | 0x4a | 0x4c => variant,
        0x55 | 0x53 => variant_cc,
        0x64 | 0x66 => 0x62,
        0x69 | 0x6b => 0x67,
        0x73 | 0x75 => 0x71,
        0x6e | 0x70 => 0x6c,
        0xa1 => 0x9f,
        0xa2 => 0xa0,
        0x3d => 0x39,
        0x3f => 0x3b,
        0x40 => 0x3c,
        0x3e => 0x3a,
        0x31 => 0x24,
        _ => slot,
    }
}

pub fn target_category(slot: i32) -> u8 {
    match slot {
        0..=5 | 0x20 | 0x23..=0x27 | 0x42 => 1,
        0x18 | 0x19 => 2,
        0xa6 => 3,
        0x1a | 0x1b => 4,
        0x43 => 5,
        _ => 0,
    }
}

fn can_attack_from_slot(slot: i32) -> bool {
    !matches!(slot, 0..=5 | 0x1a..=0x1e | 0xea..=0xed)
}

pub fn decide(
    exe: &[u8],
    input: AttackInput,
    has_held_item: bool,
) -> Result<AttackDecision, String> {
    let mut result = AttackDecision {
        attacked: false,
        selected_slot: None,
        cooldown: input.cooldown,
        active_attacks: input.active_attacks,
        attack_budget: input.attack_budget,
        budget_expiry: None,
        drop_held_items: false,
    };
    if !attack_preconditions(exe, input)? {
        return Ok(result);
    }
    let slot = effective_slot(input.slot, input.slot_variant, input.slot_variant_cc);
    let category = target_category(input.target_slot);
    if u32::from(input.chance) < input.random_chance & 0xff {
        result.cooldown = input.tick.wrapping_add(i32::from(255 - input.chance) >> 5);
        return Ok(result);
    }
    result.attacked = true;
    if slot == 0x3c {
        if input.frame == -1 {
            result.selected_slot = Some(0x3c);
        }
        return Ok(result);
    }
    let mode_one = input.mode == 1 && input.target_index != -1;
    result.selected_slot = Some(match category {
        1 => {
            if mode_one && input.random_variant & 1 == 0 {
                0xe6
            } else {
                0x39
            }
        }
        2 => 0x39,
        3 => 0xe7,
        4 => {
            if mode_one && input.random_variant & 1 == 0 {
                0xe8
            } else {
                0x39
            }
        }
        5 => {
            result.drop_held_items = has_held_item;
            0xd0
        }
        _ => unreachable!(),
    });
    let count = input.active_attacks.wrapping_add(1);
    if count > 2 {
        result.attack_budget = input
            .attack_budget
            .wrapping_add(1)
            .min(input.attack_limit.wrapping_add(1));
        result.budget_expiry = Some(input.tick.wrapping_add(100));
        result.active_attacks = input.active_attacks.wrapping_sub(1);
    } else {
        result.active_attacks = count;
    }
    Ok(result)
}

/// PC `00435270` gates before its first `00453610` random draw. A caller can
/// inspect this boundary without consuming or inventing RNG state.
pub fn attack_preconditions(exe: &[u8], input: AttackInput) -> Result<bool, String> {
    if input.global_flags & 4 != 0 || input.tick < input.cooldown {
        return Ok(false);
    }
    let slot = effective_slot(input.slot, input.slot_variant, input.slot_variant_cc);
    if matches!(slot, 0x39 | 0x3b | 0xd0 | 0xd2)
        || (matches!(slot, 0xe6..=0xe8) && input.event_flags & 0x200 == 0)
        || input.target_index == -1
        || input.mode == 4
        || !can_attack_from_slot(input.slot)
    {
        return Ok(false);
    }
    let category = target_category(input.target_slot);
    if category == 0 {
        return Ok(false);
    }
    let target_to_enemy = enemy_angle_and_distance(
        exe,
        input.target_x >> 16,
        input.target_z >> 16,
        input.x >> 16,
        input.z >> 16,
    )?;
    let mut target_error = target_to_enemy
        .angle_u16
        .wrapping_sub((input.target_heading as u16).wrapping_mul(0x20));
    if category == 2 {
        target_error ^= 0x8000;
    }
    if !(-0x3000..=0x3000).contains(&(target_error as i16)) {
        return Ok(false);
    }
    let enemy_to_target = enemy_angle_and_distance(
        exe,
        input.x >> 16,
        input.z >> 16,
        input.target_x >> 16,
        input.target_z >> 16,
    )?;
    let enemy_error = enemy_to_target
        .angle_u16
        .wrapping_sub((input.heading as u16).wrapping_mul(0x20)) as i16;
    Ok((-0x3000..=0x3000).contains(&enemy_error)
        && enemy_to_target.approximate_distance <= 0x1c0
        && input.target_enabled)
}
