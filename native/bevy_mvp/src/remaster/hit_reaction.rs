//! Actor hit reactions. The animation supplies each movement curve; Bevy owns
//! the actor state and advances it one simulation tick at a time.
use super::{content::RootStep, enemy_steering};
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReactionClip {
    RearA,
    RearB,
    FrontA,
    FrontB,
    FallRear,
    FallFront,
    GetUpRear,
    GetUpFront,
    ShotOne,
    ShotTwo,
    ShotDead,
    ///0042b060 rear special attacks select HIT4 without reaction RNG.
    HitFour,
}

impl ReactionClip {
    /// Original HAWK.ADT slot chosen by 00437a60.
    pub fn source_slot(self) -> i32 {
        match self {
            Self::RearA => 0x85,
            Self::RearB => 0x86,
            Self::FrontA => 0x98,
            Self::FrontB => 0x99,
            Self::FallRear => 0x93,
            Self::FallFront => 0x9a,
            Self::GetUpRear => 0x95,
            Self::GetUpFront => 0x96,
            Self::ShotOne => 0xf9,
            Self::ShotTwo => 0xfa,
            Self::ShotDead => 0xfb,
            Self::HitFour => 0x8b,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::RearA => 0,
            Self::RearB => 1,
            Self::FrontA => 2,
            Self::FrontB => 3,
            Self::FallRear => 4,
            Self::FallFront => 5,
            Self::GetUpRear => 6,
            Self::GetUpFront => 7,
            Self::ShotOne => 8,
            Self::ShotTwo => 9,
            Self::ShotDead => 10,
            Self::HitFour => 11,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::RearA => "HIT1A",
            Self::RearB => "HIT1B",
            Self::FrontA => "HIT2A",
            Self::FrontB => "HIT2B",
            Self::FallRear => "FALL1",
            Self::FallFront => "FALL2",
            Self::GetUpRear => "GETUP1",
            Self::GetUpFront => "GETUP2",
            Self::ShotOne => "SHOT1",
            Self::ShotTwo => "SHOT2",
            Self::ShotDead => "SHTDEAD",
            Self::HitFour => "HIT4",
        }
    }

    pub fn recovery(self) -> Option<Self> {
        match self {
            Self::FallRear => Some(Self::GetUpRear),
            Self::FallFront => Some(Self::GetUpFront),
            Self::ShotDead => Some(Self::GetUpRear),
            _ => None,
        }
    }

    /// PC 0042b060 skips actors in FALL1/2 and GETUP1/2 before its reach
    /// and damage checks. SHTDEAD is not in that exclusion list, so a
    /// melee contact can interrupt the projectile reaction.
    pub fn blocks_enemy_contact(self) -> bool {
        matches!(
            self,
            Self::FallRear | Self::FallFront | Self::GetUpRear | Self::GetUpFront
        )
    }

    /// PC 0042aa50 requests the suit's standing clip instead of drawing a
    /// melee choice while its target plays GETUP1/2 (slots 0x95/0x96).
    pub fn blocks_enemy_melee_choice(self) -> bool {
        !fighting_force_pc_core::pc_melee_sequence::target_action_allows_melee(self.source_slot())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct HitReaction {
    pub clip: ReactionClip,
    /// PC actor +0x81: the attacker retained for animation callbacks.
    pub owner_slot: Option<u8>,
    /// Current decoded clip frame, one-based after the selection tick.
    pub frame: usize,
    /// Tick index of selection; the entry root can move the actor in this pass.
    pub entered_tick: u64,
}

pub fn choose_random_reaction(
    player_position: Vec2,
    heading: u16,
    attacker_position: Vec2,
    word: u32,
) -> ReactionClip {
    let relative = relative_attack_bearing(player_position, heading, attacker_position);
    match (relative < 0, word & 1 == 0) {
        (true, true) => ReactionClip::RearA,
        (true, false) => ReactionClip::RearB,
        (false, true) => ReactionClip::FrontA,
        (false, false) => ReactionClip::FrontB,
    }
}

/// PC 0042b060 selects a fall without a reaction-choice RNG draw once the
/// accumulated hit total reaches 0x31 (or health reaches zero).
pub fn choose_heavy_reaction(
    player_position: Vec2,
    heading: u16,
    attacker_position: Vec2,
) -> ReactionClip {
    if relative_attack_bearing(player_position, heading, attacker_position) < 0 {
        ReactionClip::FallRear
    } else {
        ReactionClip::FallFront
    }
}

pub(crate) fn relative_attack_bearing(
    victim_position: Vec2,
    heading: u16,
    attacker_position: Vec2,
) -> i16 {
    let bearing = enemy_steering::bearing(victim_position, attacker_position);
    (i32::from(heading).wrapping_sub(0x200) * 0x20).wrapping_sub(i32::from(bearing)) as i16
}

/// The selection tick decodes frame zero without moving. The next update
/// applies its root, matching the PC actor-motion pass.
pub fn movement_step(reaction: HitReaction, steps: &[RootStep]) -> Option<RootStep> {
    if reaction.frame >= steps.len() {
        return None;
    }
    steps.get(reaction.frame.checked_sub(1)?).copied()
}
