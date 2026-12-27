//! Explicit cooperative life policy, detached from the Solo schedule.
//! Plans are ephemeral callback handoffs, never resources or checkpoint state.
use super::*;
use crate::game::ActorSlot;
use fighting_force_pc_core::pc_player_life::{
    CooperativeCallbackContinuation, CooperativeLifeTick, cooperative_dead_fall_can_arm,
    cooperative_game_over_host_tick, cooperative_life_tick,
};

#[derive(Debug)]
pub(crate) struct CooperativeLifePlan {
    slot: PlayerSlot,
    before: LifeState,
    result: CooperativeLifeTick,
    outgoing: Option<ActorSlot>,
}
/// A release-prefix acknowledgement; only release_outgoing_pair can create it.
#[derive(Debug)]
pub(crate) struct CooperativeLifeWrite(CooperativeLifePlan);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CooperativeLifeRequest {
    RefreshScoreHud(PlayerSlot),
    /// 440B80: 2F/FF at pitches1C00,1B00,1A00, in that order.
    PlaySpareLifeSounds,
    /// Reset the shared separation pass count, then438950(slot); no teleport.
    SeparateActorFromFreshPass(PlayerSlot),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CooperativeLifeDisposition {
    Respawn,
    Exhausted,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct CooperativeLifeOutcome {
    pub continuation: CooperativeCallbackContinuation,
    /// Per-player result; only PlayerRunTerminal can request shared exit.
    pub disposition: Option<CooperativeLifeDisposition>,
    pub remove_actor: bool,
    slot: PlayerSlot,
}
impl CooperativeLifeOutcome {
    /// These run after life writes, in the source call order. Ordinary living,
    /// aging and final-life callbacks produce no respawn service requests.
    pub(crate) fn requests(self) -> impl Iterator<Item = CooperativeLifeRequest> {
        let respawn = self.disposition == Some(CooperativeLifeDisposition::Respawn);
        [
            respawn.then_some(CooperativeLifeRequest::RefreshScoreHud(self.slot)),
            respawn.then_some(CooperativeLifeRequest::PlaySpareLifeSounds),
            respawn.then_some(CooperativeLifeRequest::SeparateActorFromFreshPass(
                self.slot,
            )),
        ]
        .into_iter()
        .flatten()
    }
}
impl CooperativeLifePlan {
    ///Read-only service admission before outgoing links or life rows change.
    pub(crate) fn requests(&self) -> impl Iterator<Item = CooperativeLifeRequest> {
        let respawn = self.result.disposition == Some(DeathDisposition::Respawn);
        [
            respawn.then_some(CooperativeLifeRequest::RefreshScoreHud(self.slot)),
            respawn.then_some(CooperativeLifeRequest::PlaySpareLifeSounds),
            respawn.then_some(CooperativeLifeRequest::SeparateActorFromFreshPass(self.slot)),
        ].into_iter().flatten()
    }
    /// Clear holder+7A and this victim's+78 ONLY; caller owns the actual pair
    /// resource. This executes before a life-write token can be committed.
    pub(crate) fn release_outgoing_pair(
        self,
        mut release: impl FnMut(PlayerSlot, ActorSlot) -> Result<(), String>,
    ) -> Result<CooperativeLifeWrite, String> {
        if self.result.release_outgoing_pair {
            release(
                self.slot,
                self.outgoing
                    .expect("source release request has an outgoing victim"),
            )?;
        }
        Ok(CooperativeLifeWrite(self))
    }
}
impl PlayerLives {
    /// Commit an explicitly admitted44E9FB invocation and publish its existing
    /// per-slot controller handoff. Incoming-held admission follows this source
    /// branch; it must not prevent this life transition. No clock advances here.
    pub(crate) fn commit_cooperative_life_at(
        &mut self,
        write: CooperativeLifeWrite,
        health: &mut i32,
        tick: u64,
    ) -> Result<CooperativeLifeOutcome, String> {
        let outcome = self.commit_cooperative_life(write, health)?;
        let continuation = match outcome.continuation {
            CooperativeCallbackContinuation::ContinueController => {
                SoloCallbackContinuation::ContinueController
            }
            CooperativeCallbackContinuation::SkipController => {
                SoloCallbackContinuation::SkipController
            }
        };
        self.get_mut(outcome.slot).callback = Some((tick, continuation));
        Ok(outcome)
    }
    /// Caller admits an explicit cooperative callback after the shared outer
    /// host and actor prefix. Incoming-held links deliberately do not gate it.
    /// No player count, membership or bank residency is inferred here.
    pub(crate) fn plan_cooperative_life(
        &self,
        slot: PlayerSlot,
        health: i32,
        outgoing: Option<ActorSlot>,
    ) -> Result<Option<CooperativeLifePlan>, String> {
        let row = self.get(slot);
        if row.actor_removed {
            return Ok(None);
        }
        let health =
            i16::try_from(health).map_err(|_| "cooperative health exceeds source signed16")?;
        if outgoing.is_some_and(|victim| victim.0 >= 8) {
            return Err("outgoing cooperative victim exceeds source actor slots".into());
        }
        let before = LifeState {
            lives: row.remaining,
            next_life_score: row.next_life_score,
            health,
            death_counter: row.death_counter,
        };
        Ok(Some(CooperativeLifePlan {
            slot,
            before,
            result: cooperative_life_tick(before, outgoing.is_some()),
            outgoing,
        }))
    }
    /// Consume only a completed release-prefix token. A stale plan is rejected
    /// rather than overwriting newer row/health state. No extra state owner.
    pub(crate) fn commit_cooperative_life(
        &mut self,
        write: CooperativeLifeWrite,
        health: &mut i32,
    ) -> Result<CooperativeLifeOutcome, String> {
        let plan = write.0;
        let row = self.get_mut(plan.slot);
        let current_health =
            i16::try_from(*health).map_err(|_| "cooperative health exceeds source signed16")?;
        let before = LifeState {
            lives: row.remaining,
            next_life_score: row.next_life_score,
            health: current_health,
            death_counter: row.death_counter,
        };
        if row.actor_removed || before != plan.before {
            return Err("cooperative life plan no longer matches its row and health".into());
        }
        row.invalidate_callback();
        row.remaining = plan.result.state.lives;
        row.next_life_score = plan.result.state.next_life_score;
        row.death_counter = plan.result.state.death_counter;
        row.actor_removed = plan.result.remove_actor;
        *health = i32::from(plan.result.state.health);
        Ok(CooperativeLifeOutcome {
            slot: plan.slot,
            continuation: plan.result.continuation,
            disposition: plan
                .result
                .disposition
                .map(|disposition| match disposition {
                    DeathDisposition::Respawn => CooperativeLifeDisposition::Respawn,
                    DeathDisposition::GameOver => CooperativeLifeDisposition::Exhausted,
                }),
            remove_actor: plan.result.remove_actor,
        })
    }
}
impl PlayerRunTerminal {
    /// Invoke once per explicitly cooperative outer host tick, for BOTH ages.
    /// The calling schedule is not enabled by this detached method.
    pub(crate) fn advance_cooperative(&mut self, bank: &PlayerLives) -> bool {
        if self.game_over_emitted {
            return false;
        }
        let host = cooperative_game_over_host_tick(
            self.game_over_counter,
            [
                bank.get(PlayerSlot::FIRST).death_counter,
                bank.get(PlayerSlot::new(1).expect("second player slot"))
                    .death_counter,
            ],
        );
        self.game_over_counter = host.counter;
        if host.return_code_4 {
            self.game_over_emitted = true;
            true
        } else {
            false
        }
    }
    /// Separate451E1F both-HP guard, not an outer-host tick. true requests the
    /// caller's remaining shared C5A6AC=0 write; this owner only stores counter.
    pub(crate) fn arm_cooperative_dead_fall(&mut self, health: [i16; 2]) -> bool {
        if !cooperative_dead_fall_can_arm(self.game_over_counter, health) {
            return false;
        }
        self.game_over_counter = 1;
        true
    }
}


