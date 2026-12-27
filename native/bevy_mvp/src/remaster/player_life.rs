//! Canonical slot-indexed player lives, with one separate run-terminal owner.
//! Only Solo is admitted by this batch; cooperative callback ordering is separate.
use crate::game::PlayerSlot;
use bevy::prelude::Resource;
use fighting_force_pc_core::pc_player_life::{
    DeathDisposition, LifeState, SoloCallbackContinuation, solo_game_over_host_tick, solo_life_tick,
};

#[derive(Resource, Clone, Copy, Debug)]
pub struct CampaignPlayerState {
    pub entry_weapon_reward: bool,
    pub health: i32,
    pub bonus_tokens: i16,
    pub contact_grace:u16,
}

#[derive(Clone, Debug)]
pub(crate) struct PlayerLifeState {
    pub remaining: i32,
    pub score: i32,
    pub next_life_score: i32,
    death_counter: u8,
    actor_removed: bool,
    // Per-invocation handoff; never durable checkpoint state.
    callback: Option<(u64, SoloCallbackContinuation)>,
}
impl Default for PlayerLifeState {
    fn default() -> Self {
        Self::continued(2, 0, 100_000)
    }
}
impl PlayerLifeState {
    fn continued(remaining: i32, score: i32, next_life_score: i32) -> Self {
        Self {
            remaining,
            score,
            next_life_score,
            death_counter: 0,
            actor_removed: false,
            callback: None,
        }
    }
    fn dormant() -> Self {
        Self {
            remaining: 0,
            score: 0,
            next_life_score: 100_000,
            death_counter: 0,
            actor_removed: true,
            callback: None,
        }
    }
    pub(crate) fn invalidate_callback(&mut self) {
        self.callback = None;
    }
    ///Entry publication must not reuse a life row already admitted for a callback.
    pub(crate) fn has_callback_admission(&self)->bool{self.callback.is_some()}
    pub(crate) fn continues_controller_at(&self, tick: u64) -> bool {
        self.callback == Some((tick, SoloCallbackContinuation::ContinueController))
    }
    pub(crate) fn first_final_callback_at(&self, tick: u64) -> bool {
        self.is_dying()
            && self.continues_controller_at(tick)
    }
    /// Per-slot Solo transition after the caller admits shared terminal state.
    /// advance_player_lives owns the game_over_emitted early return. This method
    /// alone is not full Solo admission; cooperative44E9FB is not enabled here.
    pub(crate) fn tick_player(&mut self, health: &mut i32, held_by_actor: bool) -> LifeEvent {
        self.invalidate_callback();
        self.player_boundary(health, held_by_actor).0
    }
    pub(crate) fn tick_player_at(
        &mut self,
        health: &mut i32,
        held_by_actor: bool,
        tick: u64,
    ) -> LifeEvent {
        let (event, continuation) = self.player_boundary(health, held_by_actor);
        self.callback = Some((tick, continuation));
        event
    }
    fn player_boundary(
        &mut self,
        health: &mut i32,
        held_by_actor: bool,
    ) -> (LifeEvent, SoloCallbackContinuation) {
        use SoloCallbackContinuation::{ContinueController, SkipController};
        if self.actor_removed || held_by_actor {
            return (LifeEvent::None, SkipController);
        }
        if *health > 0 && self.death_counter == 0 {
            return (LifeEvent::None, ContinueController);
        }
        let result = solo_life_tick(
            LifeState {
                lives: self.remaining,
                next_life_score: self.next_life_score,
                health: (*health).clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                death_counter: self.death_counter,
            },
            self.score,
        );
        self.actor_removed = result.remove_actor;
        self.remaining = result.state.lives;
        self.next_life_score = result.state.next_life_score;
        self.death_counter = result.state.death_counter;
        *health = i32::from(result.state.health);
        (
            if result.disposition == Some(DeathDisposition::Respawn) {
                LifeEvent::Respawn
            } else {
                LifeEvent::Dying
            },
            result.continuation,
        )
    }
    pub fn actor_removed(&self) -> bool {
        self.actor_removed
    }
    pub fn is_dying(&self) -> bool {
        self.death_counter != 0
    }
    pub(crate) fn source_death_age(&self) -> u8 {
        self.death_counter
    }
}

#[derive(Resource, Clone, Debug)]
pub struct PlayerLives {
    slots: [PlayerLifeState; 2],
}
impl Default for PlayerLives {
    fn default() -> Self {
        Self::solo_continued(2, 0, 100_000)
    }
}
impl PlayerLives {
    /// Detached explicit count2 stage-entry boundary (43FE90); no schedule admission.
    pub(crate) fn paired_stage_entry(remaining:[i32;2],scores:[i32;2],next:[i32;2],health:[i16;2])->Self {
        Self { slots:std::array::from_fn(|index|{
            let mut row=PlayerLifeState::continued(remaining[index],scores[index],next[index]);
            row.death_counter=if health[index]>0{0}else{0x3e};
            row
        }) }
    }
    /// Admit Solo and clear the dormant second slot. No terminal state is copied.
    pub fn solo_continued(remaining: i32, score: i32, next_life_score: i32) -> Self {
        Self {
            slots: [
                PlayerLifeState::continued(remaining, score, next_life_score),
                PlayerLifeState::dormant(),
            ],
        }
    }
    pub(crate) fn get(&self, slot: PlayerSlot) -> &PlayerLifeState {
        &self.slots[slot.index()]
    }
    pub(crate) fn get_mut(&mut self, slot: PlayerSlot) -> &mut PlayerLifeState {
        &mut self.slots[slot.index()]
    }
    pub(crate) fn clear_dormant_for_solo(&mut self) {
        self.slots[1] = PlayerLifeState::dormant();
    }
    pub(crate) fn reset_solo(&mut self) {
        *self = Self::default();
    }
}

#[derive(Resource, Default, Clone, Debug)]
pub(crate) struct PlayerRunTerminal {
    game_over_counter: i32,
    game_over_emitted: bool,
}
impl PlayerRunTerminal {
    /// One448A80 outer host invocation. Only source Solo is activated.
    pub(crate) fn advance_solo(&mut self, life: &PlayerLifeState) -> bool {
        if self.game_over_emitted {
            return false;
        }
        let host = solo_game_over_host_tick(self.game_over_counter, life.source_death_age());
        self.game_over_counter = host.counter;
        if host.return_code_4 {
            self.game_over_emitted = true;
            true
        } else {
            false
        }
    }
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
    pub(crate) fn emitted(&self) -> bool {
        self.game_over_emitted
    }
    /// Solo451DD8; future cooperative admission must enforce both-player HP guard.
    pub(crate) fn note_dead_fall_completion(&mut self) {
        if self.game_over_counter == 0 {
            self.game_over_counter = 1;
        }
    }
    /// Native God policy, preserving the existing still-Playing refund.
    pub(crate) fn cancel_pending_defeat_for_god_mode(
        &mut self,
        life: &mut PlayerLifeState,
    ) -> bool {
        if life.death_counter == 0
            && !life.actor_removed
            && self.game_over_counter == 0
            && !self.game_over_emitted
        {
            return false;
        }
        life.invalidate_callback();
        life.remaining = life.remaining.max(1);
        life.death_counter = 0;
        life.actor_removed = false;
        self.reset();
        true
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LifeEvent {
    None,
    Respawn,
    Dying,
    GameOver,
}

// Detached cooperative policy only; the current Solo schedule is unchanged.
#[path = "player_life_cooperative.rs"]
mod cooperative;
pub(crate) use cooperative::{
    CooperativeLifeDisposition, CooperativeLifeOutcome, CooperativeLifePlan,
    CooperativeLifeRequest, CooperativeLifeWrite,
};

#[path = "player_life_checkpoint.rs"]
mod checkpoint;
pub(crate) use checkpoint::{PartnerLifeCheckpoint, SoloLifeCheckpoint};


