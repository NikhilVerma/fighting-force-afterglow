//! Stage-zero exit sequence translated from PC FFORCE.EXE 0044129c..004415c4.
//!
//! The scheduler and the exit-position predicate are separate PC subsystems.
//! Their results enter this boundary in the same order as the level loop.

pub const PC_STAGE11_INDEX: i32 = 0;
pub const PC_STAGE12_INDEX: i32 = 1;
pub const EXIT_FADE_START: i32 = 1;
pub const EXIT_TIMEOUT: i32 = 0xf0;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ExitPlayer {
    pub health: i16,          // actor +0x42
    pub maximum_health: i16,  // actor +0x48
    pub bonus_remaining: i16, // actor +0x8a
    pub bonus_copy: i16,      // actor +0x8c
    pub score: i32,           // 00c6bf10[index]
    pub next_life_score: i32, // 00c689e0[index]
    pub lives: i32,           // 00c78890[index], also decremented on death
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SchedulerExit {
    /// 0042cce0's return value. -1 means script exhausted.
    pub return_value: i32,
    /// 00c6bf18 after 0042cce0; opcode 2 can set it to one.
    pub completion_counter: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExitFrameInput {
    pub player_count: usize,
    pub enemy_types: [i16; 6],
    /// Result of the PC position predicate 00432990 for this frame.
    pub exit_gate_crossed: bool,
    /// Required only while the completion counter is zero.
    pub scheduler: Option<SchedulerExit>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SoundRequest {
    pub sound_id: i32,
    pub volume: i32,
    pub pitch: i32,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ExitEffects {
    /// Argument to 0044e1b0 for the per-frame fade call.
    pub fade_alpha: Option<i32>,
    /// Player indices passed to 0044a930 for a +250 score award.
    pub award_callbacks: Vec<usize>,
    /// Ordered 00442600 calls made inside the completion branch.
    pub sounds: Vec<SoundRequest>,
    /// Number of 00432990 calls made by the PC branch.
    pub exit_gate_calls: usize,
    pub return_code_2: bool,
    pub started_this_frame: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct StageExit {
    pub completion_counter: i32, // 00c6bf18
    pub players: [ExitPlayer; 2],
    pub advance_flag: i32, // 00c5a6c4
    pub effect_state: i32, // 00c6bea0
}

impl StageExit {
    pub fn tick_stage11(&mut self, input: ExitFrameInput) -> Result<ExitEffects, String> {
        self.tick_stage_index(PC_STAGE11_INDEX, input)
    }

    /// Shared `00440d40` exit branch. Stage-specific `00432990` is supplied
    /// by the caller; only the source's stage-index exceptions live here.
    pub fn tick_stage_index(
        &mut self,
        stage_index: i32,
        input: ExitFrameInput,
    ) -> Result<ExitEffects, String> {
        self.tick_stage_index_with_exit(stage_index,input,|_|Ok(input.exit_gate_crossed))
    }

    ///Execute the live source predicate at each actual440D40 call site.
    ///It observes completion health/score writes and may update route/boarding.
    pub fn tick_stage_index_with_exit(
        &mut self, stage_index:i32, input:ExitFrameInput,
        mut predicate:impl FnMut(&[ExitPlayer;2])->Result<bool,String>,
    )->Result<ExitEffects,String> {
        if !(1..=2).contains(&input.player_count) {
            return Err("PC player count must be one or two".into());
        }
        let mut effects = ExitEffects::default();
        if self.completion_counter == 0 {
            let scheduler = input.scheduler.ok_or("missing PC scheduler outcome")?;
            self.completion_counter = scheduler.completion_counter;
            if scheduler.return_value == -1
                && self.completion_counter == 0
                && input
                    .enemy_types
                    .iter()
                    .all(|kind| *kind == -1 || *kind == 0x11)
            {
                self.completion_counter = EXIT_FADE_START;
            }
            effects.exit_gate_calls += 1;
            if predicate(&self.players)? && self.completion_counter == 0 {
                self.completion_counter = EXIT_FADE_START;
            }
            effects.started_this_frame = self.completion_counter != 0;
            return Ok(effects);
        }

        let old_frame = self.completion_counter;
        if old_frame == EXIT_FADE_START {
            for player in &mut self.players {
                player.bonus_copy = player.bonus_remaining;
            }
            for player in self.players.iter_mut().take(input.player_count) {
                if player.health > 0 {
                    let healed = if matches!(stage_index, 6 | 13 | 20 | 21) {
                        i32::from(player.maximum_health)
                    } else {
                        i32::from(player.health) + (i32::from(player.maximum_health) >> 2)
                    };
                    let cap = i32::from(player.maximum_health) - 4;
                    player.health = healed.min(cap) as i16;
                }
            }
        }

        effects.fade_alpha = Some(0xff - (old_frame * 8).min(0x20));
        if old_frame > 90 && old_frame & 3 == 0 {
            let mut any_bonus = false;
            for (index, player) in self.players.iter_mut().take(input.player_count).enumerate() {
                if player.health > 0 {
                    if player.bonus_remaining > 0 {
                        any_bonus = true;
                        player.bonus_remaining -= 1;
                        player.score = player.score.wrapping_add(250);
                        effects.award_callbacks.push(index);
                    }
                    if player.score > player.next_life_score {
                        player.lives = player.lives.wrapping_add(1);
                        player.next_life_score = player.score.wrapping_add(100_000);
                        for pitch in [0x1c00, 0x1b00, 0x1a00] {
                            effects.sounds.push(SoundRequest {
                                sound_id: 0x2f,
                                volume: 0xff,
                                pitch,
                            });
                        }
                        self.effect_state = 4;
                    }
                }
                if any_bonus {
                    effects.sounds.push(SoundRequest {
                        sound_id: 0x2f,
                        volume: 0xff,
                        pitch: 0x1c00,
                    });
                }
            }
        }

        self.completion_counter = self.completion_counter.wrapping_add(1);
        let timeout = self.completion_counter == EXIT_TIMEOUT;
        let return_requested=if timeout {true}else{
            effects.exit_gate_calls+=1;
            predicate(&self.players)?
        };
        if return_requested {
            effects.exit_gate_calls+=1;
            let crossed=predicate(&self.players)?;
            if crossed && stage_index != 13 {
                self.advance_flag = 1;
                for pitch in [0x1c00, 0x1b00, 0x1a00] {
                    effects.sounds.push(SoundRequest {
                        sound_id: 0x2f,
                        volume: 0xff,
                        pitch,
                    });
                }
                self.effect_state = 4;
            }
            effects.return_code_2 = true;
        }
        Ok(effects)
    }
}

/// 00441c60's ordinary PC first-stage branch after 00440d40 returns 2.
pub fn stage11_handoff(current_stage: i32, loop_return_code: i32) -> Option<i32> {
    (current_stage == PC_STAGE11_INDEX && loop_return_code == 2).then_some(PC_STAGE12_INDEX)
}


