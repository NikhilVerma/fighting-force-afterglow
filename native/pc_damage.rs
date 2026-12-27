//! Actor damage bookkeeping translated from PC FFORCE.EXE 0043c380.
//!
//! This is the damage step after 00439a60 has already found a contact.
//! Profile bytes are the selected eight-byte row at actor +0xb4/+0xb8.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DamageInput {
    pub attacker_index: i32,
    pub victim_index: i32,
    pub base_damage: i32,
    pub difficulty: i32,
    pub game_mode: i32,
    pub game_flags: u8,
    pub attacker_attack_stat: Option<u8>,
    pub victim_defense_stat: Option<u8>,
    pub victim_health: i16,
    pub victim_hit_total: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DamageResult {
    pub applied: i32,
    pub health: i16,
    pub hit_total: i16,
    pub last_attacker: u8,
    pub attacker_last_victim: Option<u8>,
}

pub fn apply_damage(input: DamageInput) -> DamageResult {
    let mut damage = input.base_damage;
    let mut record_victim = true;
    if damage < 1 {
        damage = damage.wrapping_neg();
        record_victim = false;
    } else {
        let modifier = if input.attacker_index < 2 && input.victim_index >= 2 {
            let scale = (3_i32.wrapping_sub(input.difficulty)).wrapping_mul(0x80);
            input
                .attacker_attack_stat
                .map_or(scale, |stat| (i32::from(stat).wrapping_mul(scale)) >> 8)
        } else if input.attacker_index >= 2 && input.victim_index < 2 {
            let scale = input.difficulty.wrapping_add(1).wrapping_mul(0x80);
            input
                .attacker_attack_stat
                .map_or(scale, |stat| (i32::from(stat).wrapping_mul(scale)) >> 8)
        } else {
            input
                .attacker_attack_stat
                .map_or(input.victim_index, i32::from)
        };
        let modifier = modifier.max(1);
        damage = ((modifier as u32).wrapping_mul(damage as u32) >> 8) as i32;
    }
    let defense = input
        .victim_defense_stat
        .map_or(input.victim_index, i32::from);
    let mut applied = ((defense as u32).wrapping_mul(damage as u32) >> 8) as i32;
    applied = applied.max(1);
    let hit_total = input.victim_hit_total.wrapping_add(applied as i16);
    let mut health = input.victim_health;
    if input.game_mode == 2 || input.victim_index >= 2 || input.game_flags & 1 == 0 {
        health = health.wrapping_sub(applied as i16).max(0);
    }
    DamageResult {
        applied,
        health,
        hit_total,
        last_attacker: input.attacker_index as u8,
        attacker_last_victim: record_victim.then_some(input.victim_index as u8),
    }
}
