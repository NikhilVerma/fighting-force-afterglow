//! Bounded player-death writes from original PC `0044e970`.
//!
//! The caller must already have reached the death branch. This module does
//! not claim to reproduce the animation, held-item, score-display, or actor
//! reset calls that surround these writes.

/// `004406d0` writes 0x180 to actor +0x48 at new-game initialization.
/// Current health starts at 0x17c; the stage-exit heal uses this maximum.
pub const PC_NEW_GAME_MAX_HEALTH: i32 = 0x180;
/// 004406d0 writes current health 0x17c independently of the maximum.
pub const PC_NEW_GAME_HEALTH: i32 = 0x17c;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LifeState {
    pub lives: i32,
    pub next_life_score: i32,
    pub health: i16,
    pub death_counter: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeathDisposition {
    GameOver,
    Respawn,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeathWrite {
    pub state: LifeState,
    pub disposition: DeathDisposition,
}

/// Solo `0044ebe3..0044ec73` before the pickup and input paths. A nonzero
/// death counter advances even while the player actor has zero health.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SoloLifeTick {
    /// Admission for THIS callback, before any resulting death-age write.
    pub continuation: SoloCallbackContinuation,
    pub state: LifeState,
    pub disposition: Option<DeathDisposition>,
    pub remove_actor: bool,
}

/// Solo44EC31 falls through44EC73 on the first final-life transition.
/// Existing nonzero age instead exits451F37. This is not a pose clock.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SoloCallbackContinuation {
    ContinueController,
    SkipController,
}

pub fn solo_life_tick(mut state: LifeState, score: i32) -> SoloLifeTick {
    if state.death_counter != 0 {
        let counter = state.death_counter.wrapping_add(1);
        if (counter as i8) > 0x3e {
            state.death_counter = 0x3e;
            return SoloLifeTick { state, disposition: None, remove_actor: true,
                continuation: SoloCallbackContinuation::SkipController };
        }
        state.death_counter = counter;
        return SoloLifeTick { state, disposition: None, remove_actor: false,
            continuation: SoloCallbackContinuation::SkipController };
    }
    let write = solo_death_write(state, score);
    SoloLifeTick {
        continuation: SoloCallbackContinuation::ContinueController,
        state: write.map_or(state, |write| write.state),
        disposition: write.map(|write| write.disposition),
        remove_actor: false,
    }
}

/// `00448a80` at the start of the outer game tick, followed by
/// `00440d40`'s post-actor game-over exit gate. In the PC, counter
/// `00c5b564` keeps running after the player actor type becomes -1.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SoloGameOverHostTick {
    pub counter: i32,
    pub return_code_4: bool,
}

pub fn solo_game_over_host_tick(counter: i32, death_counter: u8) -> SoloGameOverHostTick {
    let counter = if death_counter == 0x3e {
        counter.wrapping_add(2)
    } else {
        counter
    };
    SoloGameOverHostTick { counter, return_code_4: counter > 0x100 }
}

/// PC `0044ec1a..0044ec51`, reached only by player zero in solo mode.
/// `score` is the live `00c6bf10[0]` word.
pub fn solo_death_write(mut state: LifeState, score: i32) -> Option<DeathWrite> {
    if state.health > 0 {
        return None;
    }
    state.lives = state.lives.wrapping_sub(1);
    if state.lives == 0 {
        state.death_counter = 1;
        Some(DeathWrite {
            state,
            disposition: DeathDisposition::GameOver,
        })
    } else {
        state.health = 0x17c;
        state.next_life_score = score.wrapping_add(100_000);
        Some(DeathWrite {
            state,
            disposition: DeathDisposition::Respawn,
        })
    }
}

/// PC `0044ea31..0044ea88`, after the two-player branch's death-counter gate.
/// An outgoing held-victim link is cleared by the source before these writes.
pub fn coop_death_write(mut state: LifeState) -> Option<DeathWrite> {
    if state.health > 0 {
        return None;
    }
    state.lives = state.lives.wrapping_sub(1);
    if state.lives == 0 {
        state.death_counter = 1;
        Some(DeathWrite {
            state,
            disposition: DeathDisposition::GameOver,
        })
    } else {
        state.health = 0x17c;
        state.death_counter = 0;
        state.next_life_score = 100_000;
        Some(DeathWrite {
            state,
            disposition: DeathDisposition::Respawn,
        })
    }
}

/// Cooperative 44E9FB..44EAB7 runs BEFORE electrical and incoming-held
/// admission. A life transition always ends this player's callback.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CooperativeCallbackContinuation {
    ContinueController,
    SkipController,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CooperativeLifeTick {
    pub state: LifeState,
    pub continuation: CooperativeCallbackContinuation,
    /// GameOver here means this player exhausted its lives, not shared exit.
    pub disposition: Option<DeathDisposition>,
    pub remove_actor: bool,
    /// 44EA3C..44EA57 must execute before publishing the returned life writes.
    pub release_outgoing_pair: bool,
}

pub fn cooperative_life_tick(mut state: LifeState, has_outgoing_pair: bool) -> CooperativeLifeTick {
    use CooperativeCallbackContinuation::{ContinueController, SkipController};
    if state.death_counter != 0 {
        let incremented = state.death_counter.wrapping_add(1);
        let remove_actor = (incremented as i8) > 0x3e;
        state.death_counter = if remove_actor { 0x3e } else { incremented };
        return CooperativeLifeTick {
            state,
            continuation: SkipController,
            disposition: None,
            remove_actor,
            release_outgoing_pair: false,
        };
    }
    if state.health > 0 {
        return CooperativeLifeTick {
            state,
            continuation: ContinueController,
            disposition: None,
            remove_actor: false,
            release_outgoing_pair: false,
        };
    }
    // The signed32 decrement wraps; source tests exactly new_lives == 0.
    let write =
        coop_death_write(state).expect("nonpositive source health entered cooperative death");
    CooperativeLifeTick {
        state: write.state,
        continuation: SkipController,
        disposition: Some(write.disposition),
        remove_actor: false,
        release_outgoing_pair: has_outgoing_pair,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CooperativeGameOverHostTick {
    pub counter: i32,
    pub return_code_4: bool,
}

/// One 448A80 invocation for an explicitly cooperative session, not one per
/// player. Removed actors retain their age bytes; do not count live actors.
pub fn cooperative_game_over_host_tick(
    counter: i32,
    death_counters: [u8; 2],
) -> CooperativeGameOverHostTick {
    let counter = if death_counters == [0x3e; 2] {
        counter.wrapping_add(2)
    } else {
        counter
    };
    CooperativeGameOverHostTick {
        counter,
        return_code_4: counter > 0x100,
    }
}

/// Separate 451E1F..451E45 dead-fall arm gate. The caller has completed the
/// dead fall and must separately perform source's shared C5A6AC=0 write.
pub fn cooperative_dead_fall_can_arm(counter: i32, health: [i16; 2]) -> bool {
    counter == 0 && health.into_iter().all(|hp| hp <= 0)
}


