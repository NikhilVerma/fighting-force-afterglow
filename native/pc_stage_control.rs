//! Bounded translation of the PC first-stage event scheduler.
//!
//! Sources: FFORCE.EXE 0042cce0 (event header, delay, spawn dispatch),
//! 00404140/004040e0 (player position gates), and 00407aa0 (stage-one unlock).
//! Actor allocation and the remaining seven spawn words belong to actor setup.

/// The eight stage-11 events use only opcodes 1, 2 and 3. The shared header
/// path also accepts the checked Stage 22 opcode-3 sentinel.
pub const STAGE11_SCRIPT_VA: u32 = 0x0046_3890;
pub const STAGE11_GATE_Z: i32 = -0x0600_0000; // -1536 in 16.16
pub const STAGE11_PRUNE_Z: i32 = -0x0700_0000; // -1792 in 16.16

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerGate {
    /// Runtime player count, 00c745a0.
    pub player_count: i32,
    /// X/Z coordinates at 00c6a528/00c6a530 and 00c6a61c/00c6a624.
    pub positions: [(i32, i32); 2],
    /// Health shorts at 00c6a542 and 00c6a636.
    pub health: [i16; 2],
}

impl PlayerGate {
    /// 00404140: advance if each living player has crossed the Z threshold.
    pub fn crossed_z(&self, threshold: i32) -> bool {
        if self.player_count == 1 {
            threshold < self.positions[0].1
        } else {
            !(self.health[0] > 0 && self.positions[0].1 < threshold)
                && !(self.health[1] > 0 && self.positions[1].1 < threshold)
        }
    }

    /// 004040e0: advance if each living player has passed the X threshold.
    pub fn past_x(&self, threshold: i32) -> bool {
        if self.player_count == 1 {
            self.positions[0].0 < threshold
        } else {
            !(self.health[0] > 0 && threshold < self.positions[0].0)
                && !(self.health[1] > 0 && threshold < self.positions[1].0)
        }
    }
}

/// 00407aa0 state 1 changes the gate after the player reaches its Z trigger.
/// The caller applies the original object and collision-map side effects.
pub fn stage11_unlock(stage_state: i32, wave_lock: u8, players: &PlayerGate) -> bool {
    stage_state == 1 && wave_lock == 1 && players.crossed_z(STAGE11_GATE_Z)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScriptState {
    /// Offset in 16-bit words from 00463890, mirroring 00c602d0.
    pub cursor: usize,
    /// 00c5a6e4, decremented by enemy death handling elsewhere.
    pub remaining_enemies: i32,
    /// 00c5a6e8, decremented after each actor allocation.
    pub spawns_remaining: i32,
    /// 00c5a6ec, the current spawn's delay countdown.
    pub delay: i32,
    /// 0046f058, the live non-player actor count that stalls the interpreter.
    pub active_actor_threshold: i32,
    /// 0046f054 and 00c6beac both receive the third event-header word.
    pub header_word_2: i32,
    /// 00c5b56c.
    pub wave_lock: u8,
    /// 00c5a6c0.
    pub stage_state: i32,
    /// 00c5a6b8. Stage six has a distinct opcode-three branch.
    pub stage_index: i32,
    /// 00c5a6a0, assigned one by opcode three on stage six.
    pub stage_start_timer: i32,
    /// 00c6a4e0.
    pub final_wave_flag: u8,
    /// 00c6bf18.
    pub completion_flag: i32,
}

/// The timer branch at the start of PC `0042cce0`, before the script lock.
/// `RestartStage` means the host must reset the stage clock, invoke its stage
/// restart owner (`00440a40` in the PC), then clear the timer and both player
/// animation-frame words through `finish_stage_start_reset` and its actor owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageStartTimerStep {
    Inactive,
    Counting(i32),
    RestartStage,
}

pub fn advance_stage_start_timer(state: &mut ScriptState) -> StageStartTimerStep {
    if state.stage_start_timer <= 0 {
        return StageStartTimerStep::Inactive;
    }
    state.stage_start_timer += 1;
    if state.stage_start_timer > 0x1e {
        state.stage_state = 1;
        StageStartTimerStep::RestartStage
    } else {
        StageStartTimerStep::Counting(state.stage_start_timer)
    }
}

pub fn finish_stage_start_reset(state: &mut ScriptState) {
    state.stage_start_timer = 0;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpawnRequest {
    /// Address of the 12 data words after the delay word.
    pub record_va: u32,
    pub actor_type: i16,
    pub x_fixed: i32,
    pub z_fixed: i32,
    pub heading: i16,
    pub actor_arg_1: i16,
    pub actor_arg_2: i16,
    /// The six post-allocation words consumed by 0042cce0. Their behavior
    /// depends on inventory, attachment and animation state; kept raw here.
    pub post_allocation: [i16; 6],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptStep {
    Waiting,
    Event { opcode: i16, spawn_count: i32 },
    Spawn(SpawnRequest),
    End,
}

fn word(script: &[i16], cursor: usize) -> Result<i16, String> {
    script
        .get(cursor)
        .copied()
        .ok_or_else(|| format!("short stage script at word {cursor}"))
}

/// One 0042cce0 script-body call, restricted to opcodes 1, 2, and 3.
/// The stage-start timer runs before this body and is exposed separately above.
/// `live_actors` is the count of slots 2..7 whose character is neither -1 nor
/// 0x33 and whose health at actor+0x42 is positive.
pub fn tick_stage11(
    state: &mut ScriptState,
    script: &[i16],
    live_actors: i32,
) -> Result<ScriptStep, String> {
    if state.wave_lock != 0 || live_actors == state.active_actor_threshold {
        return Ok(ScriptStep::Waiting);
    }
    if state.remaining_enemies == 0 {
        let opcode = word(script, state.cursor)?;
        if opcode == -1 {
            return Ok(ScriptStep::End);
        }
        if !matches!(opcode, 1..=3) {
            return Err(format!(
                "untraced stage-11 opcode {opcode} at word {}",
                state.cursor
            ));
        }
        match opcode {
            2 => {
                state.wave_lock = 1;
                state.final_wave_flag = 1;
                state.completion_flag = 1;
                // 0042cce0 may also change a map control when the object
                // pointer is non-null; that side effect is not owned here.
            }
            3 => {
                state.wave_lock = 1;
                if state.stage_index == 6 {
                    state.stage_start_timer = 1;
                } else {
                    state.stage_state = 1;
                }
            }
            _ => {}
        }
        let count = i32::from(word(script, state.cursor + 1)?);
        // Stage-index-six opcode 3 ends with -1. The source interpreter
        // copies this sentinel into both counters and never spawns from it.
        if !(0..=64).contains(&count) && !(opcode == 3 && state.stage_index == 6 && count == -1) {
            return Err(format!(
                "invalid spawn count {count} at word {}",
                state.cursor
            ));
        }
        state.active_actor_threshold = i32::from(word(script, state.cursor + 2)?);
        state.header_word_2 = i32::from(word(script, state.cursor + 3)?);
        state.remaining_enemies = count;
        state.spawns_remaining = count;
        state.cursor += 4;
        return Ok(ScriptStep::Event {
            opcode,
            spawn_count: count,
        });
    }
    if state.spawns_remaining < 1 {
        return Ok(ScriptStep::Waiting);
    }
    if state.delay == 0 {
        state.delay = i32::from(word(script, state.cursor)?);
        state.cursor += 1;
        return Ok(ScriptStep::Waiting);
    }
    state.delay -= 1;
    if state.delay != 0 {
        return Ok(ScriptStep::Waiting);
    }
    let start = state.cursor;
    let read = |offset| word(script, start + offset);
    let post_allocation = [read(6)?, read(7)?, read(8)?, read(9)?, read(10)?, read(11)?];
    let request = SpawnRequest {
        record_va: STAGE11_SCRIPT_VA + (start * 2) as u32,
        actor_type: read(0)?,
        x_fixed: i32::from(read(1)?) << 16,
        z_fixed: i32::from(read(2)?) << 16,
        heading: read(3)?,
        actor_arg_1: read(4)?,
        actor_arg_2: read(5)?,
        post_allocation,
    };
    state.cursor += 12;
    state.spawns_remaining -= 1;
    Ok(ScriptStep::Spawn(request))
}

/// Stage-index10 branch of0043b770. The phase and lock are independent
/// retained state; no timer or enemy count participates in this release.
pub fn release_stage33_crossing(phase: &mut i32, locked: &mut bool, players: &PlayerGate) -> bool {
    if *locked && *phase == 1 && players.crossed_z(0xe6800000u32 as i32) {
        *locked = false;
        *phase = 2;
        true
    } else {
        false
    }
}

/// Stage-index11 branch of0043b770. On true the host writes3 to the
/// retained floor control (00c6f988); its identity comes from the map loader.
pub fn release_stage33a_crossing(phase:&mut i32,locked:&mut bool,players:&PlayerGate)->bool {
    if *locked && *phase==1 && players.crossed_z(0x07800000) {
        *phase=2;*locked=false;true
    } else {false}
}
