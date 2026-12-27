//! Suit defensive decisions recovered from PC 00435270 and 004355d0.
//! This module owns the guard rule; the game loop owns actors and clip playback.
use super::{enemy_navigation::EnemyMotion, enemy_steering};
use bevy::prelude::*;

#[derive(Clone, Copy)]
pub struct GuardContext {
    pub enemy: Vec2,
    pub enemy_heading: u16,
    pub target: Vec2,
    pub target_heading: u16,
    pub target_guardable_attack: bool,
    pub eligible_tick: u64,
    pub tick: u64,
}

/// Target action categories 1, 3, and 4 include punches, GRAB1, and kicks. PC
/// 00435270 requires both actors within +/-0x3000 of the opposing bearing
/// and the 00430f60 approximate distance at most 0x1c0 source units.
pub fn can_guard(context: GuardContext) -> bool {
    if !context.target_guardable_attack || context.tick < context.eligible_tick {
        return false;
    }
    let target_error = enemy_steering::bearing(context.target, context.enemy)
        .wrapping_sub(context.target_heading.wrapping_mul(32));
    let enemy_error = enemy_steering::bearing(context.enemy, context.target)
        .wrapping_sub(context.enemy_heading.wrapping_mul(32));
    within_guard_arc(target_error)
        && within_guard_arc(enemy_error)
        && enemy_steering::approximate_distance(context.enemy, context.target) <= 0x1c0
}

fn within_guard_arc(error: u16) -> bool {
    (error as i16).unsigned_abs() <= 0x3000
}

/// A failed chance draw delays the next opportunity by the original integer
/// expression; success starts the first defensive clip.
pub fn chance_passes(chance: u8, random_word: u32) -> bool {
    (random_word & 0xff) <= u32::from(chance)
}

pub fn retry_delay(chance: u8) -> u64 {
    u64::from((255 - chance) >> 5)
}

/// 00435270 excludes BLOCKIN1 and BLOCKHT1. ATTACK1 excludes another chance
/// only until its ADT event exposes bit 0x200.
pub fn permits_chance(motion: EnemyMotion, event_flags: u16) -> bool {
    match motion {
        EnemyMotion::BlockIn | EnemyMotion::BlockHit => false,
        EnemyMotion::CounterAttack | EnemyMotion::CounterGrab | EnemyMotion::CounterKick => {
            event_flags & 0x200 != 0
        }
        _ => true,
    }
}

/// PC 00435270 consumes a second shared RNG word only when the suit owns
/// the primary player claim. Even words select ATTACK1 against category 1
/// and ATTACK3 against category 4 (KICK1/KICK2).
pub fn successful_motion(
    primary: bool,
    variant_word: Option<u32>,
    target_category: u8,
) -> EnemyMotion {
    // PC 00435270 chooses ATTACK2 for GRAB1 without a variant RNG draw.
    if target_category == 3 {
        return EnemyMotion::CounterGrab;
    }
    if primary && variant_word.is_some_and(|word| word & 1 == 0) {
        if target_category == 4 {
            EnemyMotion::CounterKick
        } else {
            EnemyMotion::CounterAttack
        }
    } else {
        EnemyMotion::BlockIn
    }
}

/// The actor callback uses the previous decoded ATTACK1/ATTACK3 frame's ADT event.
/// `motion_frame` has already advanced in the native movement system.
pub fn counter_contact(contacts: &[(u16, u8)], motion_frame: usize) -> Option<(usize, u8)> {
    let event_frame = motion_frame.checked_sub(1)?;
    contacts
        .iter()
        .find(|(frame, _)| usize::from(*frame) == event_frame)
        .map(|(frame, joint)| (usize::from(*frame) - 1, *joint))
}

/// PC 004355d0 advances the three guard clips at their completion callback.
pub fn next_clip(completed: EnemyMotion) -> Option<EnemyMotion> {
    match completed {
        EnemyMotion::BlockIn => Some(EnemyMotion::BlockHold),
        EnemyMotion::BlockHit => Some(EnemyMotion::BlockHold),
        EnemyMotion::BlockHold => Some(EnemyMotion::BlockOut),
        _ => None,
    }
}


