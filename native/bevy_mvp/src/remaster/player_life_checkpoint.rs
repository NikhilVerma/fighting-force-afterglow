//! Preserve the existing seven-field Solo wire object by explicitly joining
//! FIRST's durable values and the one shared terminal owner. Neither resource
//! serializes itself; callback continuations and dormant slots are not wire data.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SoloLifeCheckpoint {
    remaining: i32,
    score: i32,
    next_life_score: i32,
    death_counter: u8,
    game_over_counter: i32,
    game_over_emitted: bool,
    actor_removed: bool,
}
impl SoloLifeCheckpoint {
    pub(crate) fn capture(life: &PlayerLifeState, terminal: &PlayerRunTerminal) -> Self {
        Self {
            remaining: life.remaining,
            score: life.score,
            next_life_score: life.next_life_score,
            death_counter: life.death_counter,
            game_over_counter: terminal.game_over_counter,
            game_over_emitted: terminal.game_over_emitted,
            actor_removed: life.actor_removed,
        }
    }
    pub(crate) fn restore_solo(&self) -> (PlayerLives, PlayerRunTerminal) {
        let mut bank =
            PlayerLives::solo_continued(self.remaining, self.score, self.next_life_score);
        let life = bank.get_mut(PlayerSlot::FIRST);
        life.death_counter = self.death_counter;
        life.actor_removed = self.actor_removed;
        (
            bank,
            PlayerRunTerminal {
                game_over_counter: self.game_over_counter,
                game_over_emitted: self.game_over_emitted,
            },
        )
    }
}
/// Additional participant. The first record already includes the one shared
/// run-terminal state, so the partner must never duplicate or override it.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PartnerLifeCheckpoint {
    remaining: i32,
    score: i32,
    next_life_score: i32,
    death_counter: u8,
    actor_removed: bool,
}
impl PartnerLifeCheckpoint {
    pub(crate) fn capture(life: &PlayerLifeState) -> Self {
        Self {
            remaining: life.remaining,
            score: life.score,
            next_life_score: life.next_life_score,
            death_counter: life.death_counter,
            actor_removed: life.actor_removed,
        }
    }
    pub(crate) fn restore(&self, life: &mut PlayerLifeState) {
        *life = PlayerLifeState {
            remaining: self.remaining,
            score: self.score,
            next_life_score: self.next_life_score,
            death_counter: self.death_counter,
            actor_removed: self.actor_removed,
            callback: None,
        };
    }
}




