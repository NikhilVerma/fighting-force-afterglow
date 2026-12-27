//! Player-requested exits from light strikes. The animation bank, and never
//! a fixed number of milliseconds, tells us when a blow can connect.
use super::{AttackClip, AttackKind, CharacterAssets, CharacterId, Fighter, PlayerEquipment};
use crate::game::PlayerIntent;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
enum Strike {
    Punch1,
    Punch2,
    Punch3,
    Kick1,
    Kick2,
    Kick3,
    Bat1,
    Bat2,
    Bat3,
    Knife2,
    Knife3,
}

impl Strike {
    fn from_player(clip: &str) -> Option<Self> {
        Some(match clip {
            "PUNCH1" => Self::Punch1,
            "PUNCH2" => Self::Punch2,
            "PUNCH3" => Self::Punch3,
            "KICK1" => Self::Kick1,
            "KICK2" => Self::Kick2,
            "KICK3" => Self::Kick3,
            _ => return None,
        })
    }

    fn from_weapon(clip: &str) -> Option<Self> {
        Some(match clip {
            "BAT1" => Self::Bat1,
            "BAT2" => Self::Bat2,
            "BAT3" => Self::Bat3,
            "KNIFE2" => Self::Knife2,
            "KNIFE3" => Self::Knife3,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PendingTurn {
    strike: Strike,
    frame: usize,
    next_tick: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Phase {
    Windup,
    Contact,
    Recovery,
}

pub(super) struct ActiveStrike {
    strike: Strike,
    pub clip: &'static str,
    pub frame: usize,
    pub held: bool,
    kind: AttackKind,
}

impl ActiveStrike {
    pub fn current(fighter: &Fighter, equipment: &PlayerEquipment) -> Option<Self> {
        match (fighter.attack, equipment.held_action) {
            (Some(action), None) if matches!(action.kind, AttackKind::Punch | AttackKind::Kick) => {
                let AttackClip::Named(clip) = action.clip else {
                    return None;
                };
                Some(Self {
                    strike: Strike::from_player(clip)?,
                    clip,
                    frame: action.frame.into(),
                    held: false,
                    kind: action.kind,
                })
            }
            (None, Some(action)) => Some(Self {
                strike: Strike::from_weapon(action.clip)?,
                clip: action.clip,
                frame: action.frame,
                held: true,
                kind: AttackKind::Punch,
            }),
            // Shooting, throwing, running attacks, grapples and specials
            // must finish their own event, ammunition and release paths.
            _ => None,
        }
    }

    pub fn phase(&self, art: &CharacterAssets, character: CharacterId) -> Option<Phase> {
        let animation = art.clip(character, self.clip).ok()?;
        let mask = if self.held { 0x400 } else { 0x1f };
        let mut contacts = animation
            .frames
            .iter()
            .enumerate()
            .filter_map(|(index, step)| (step.events & mask != 0).then_some(index));
        let first = contacts.next()?;
        let last = contacts.next_back().unwrap_or(first);
        // The PC callback can dispatch the next frame on this same tick.
        Some(if self.frame.saturating_add(1) < first {
            Phase::Windup
        } else if self.frame > last.saturating_add(1) {
            Phase::Recovery
        } else {
            Phase::Contact
        })
    }

    pub fn defer(&self, tick: u64) -> PendingTurn {
        PendingTurn {
            strike: self.strike,
            frame: self.frame,
            next_tick: tick.saturating_add(1),
        }
    }

    pub fn resumes(&self, pending: Option<PendingTurn>, tick: u64) -> bool {
        pending.is_some_and(|turn| {
            turn.next_tick == tick && turn.strike == self.strike && self.frame >= turn.frame
        })
    }

    // Repeating the same attack goes to the normal authored combo window.
    // K on a weapon is a throw, and must retain the weapon's own timing.
    pub fn follow_up(&self, intent: &PlayerIntent, tick: u64) -> bool {
        (intent.queued_jump && tick < intent.queued_jump_expires_at)
            || (!self.held
                && tick < intent.queued_attack_expires_at
                && matches!(
                    (self.kind, intent.queued_attack),
                    (AttackKind::Punch, Some(AttackKind::Kick))
                        | (AttackKind::Kick, Some(AttackKind::Punch))
                ))
    }
}
