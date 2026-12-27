//! Stage progression. PC event records become typed wave content;
//! the Bevy game advances one valid phase at a time.
use super::content::{MotionProfile, PropKind, StageBlueprint, WaveKind, ScriptLock};
use super::enemy_combat::CombatDirector;
use super::game::world_items::WorldItems;
use super::game::{ActorNameRegistry, ActorSlots, Body, Enemy, Fighter, GamePhase, Player, Prop, spawn_enemy};
use super::camera_heading::CameraHeading;
use super::game::PlayerStride;
use super::player_heading::PlayerHeading;
use super::player_life::PlayerLives;
use crate::game_audio::SoundCueQueue;
use super::stage13_hall::Stage13Hall;
use super::world_collision::WorldCollision;
use bevy::prelude::*;
use fighting_force_pc_core::pc_stage_progression::WAVE_GATE_Z;
use fighting_force_pc_core::pc_campaign_exit::{CampaignExitState, ExitActor};
use fighting_force_pc_core::pc_player_life::PC_NEW_GAME_MAX_HEALTH;
use fighting_force_pc_core::pc_stage_control::{ScriptState, StageStartTimerStep, advance_stage_start_timer};
use fighting_force_pc_core::pc_stage_exit::{ExitFrameInput, ExitPlayer, StageExit};

#[derive(Resource, Default, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageRun {
    #[serde(with="checkpoint::index")]
    pub wave: usize,
    pub started: bool,
    pub ambient_started: bool,
    /// Aircraft door/surface opening progress; source00432680 initializes0.
    pub aircraft_door_opening: i32,
    pub aircraft_door_hold_frames: i32,
    pub aircraft_door_headings: Vec<i16>,
    pub ticks: u64,
    pub kills: u32,
    /// Shared source effect globals; retained by gameplay snapshots.
    pub prop_effect_frames: i32,
    pub prop_shake: i32,
    pub bus_breakup_requested: bool,
    pub last_object_contact_side: i32,
    /// Stage 22's opcode-3 reset has assigned source stage state one.
    pub stage22_started: bool,
    /// Shared sequence state is part of the normal stage snapshot, not a
    ///render-only camera override or a separate per-object clock.
    #[serde(with="checkpoint::SequenceHost")]
    pub scripted_sequence: fighting_force_pc_core::pc_scripted_sequence_host::ScriptedSequenceHost,
    #[serde(with="checkpoint::commands")]
    pub sequence_commands: Vec<fighting_force_pc_core::pc_scripted_sequence::SequenceCommand>,
    #[serde(deserialize_with="checkpoint::required_option")]
    pub sequence_truck_model: Option<i32>,
    /// Source DAT_00c78880, independent of helicopter sequence activation.
    #[serde(with="checkpoint::HoverTracking")]
    pub hover_bike_tracking: fighting_force_pc_core::pc_hover_bike_camera::HoverBikeTracking,
    pub(super) section: StageSection,
    pub(super) progress: StageProgress,
    /// Persistent state for the shared PC completion rule. `progress` keeps
    /// the Bevy phase; this retains source fields across completion frames.
    #[serde(with="checkpoint::ExitState")]
    exit_state: StageExit,
    /// Source exit-predicate side effects are canonical and included in saves.
    #[serde(with="checkpoint::ExitPredicate")]
    exit_predicate: CampaignExitState,
    physical_exit_crossed: bool,
    #[serde(deserialize_with="checkpoint::required_option")]
    pub(super) hall: Option<Stage13Hall>,
    pub(super) stage13_endpoint_disabled: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq,serde::Serialize,serde::Deserialize)]
#[serde(rename_all="snake_case")]
pub(super) enum StageSection {
    #[default]
    Opening,
    GateArmed,
    GateOpened,
    BeyondGate,
    VehicleComplete,
}

#[derive(Clone, Debug, Default,serde::Serialize,serde::Deserialize)]
#[serde(tag="kind",content="state",rename_all="snake_case",deny_unknown_fields)]
pub(super) enum StageProgress {
    #[default]
    WaitingForEnemies,
    Spawning(SpawnSequence),
    WaitingForSequence { #[serde(with="checkpoint::index")] wave_index: usize },
    WaitingForGate {
        #[serde(with="checkpoint::index")]
        wave_index: usize,
    },
    WaitingForHall {
        #[serde(with="checkpoint::index")]
        wave_index: usize,
    },
    /// PC 0042cce0 stage-index-six opcode 3. Unlike other opcode-3 events,
    /// its -1 header count starts a timer rather than a position gate.
    StageStartTimer { elapsed: i32, installed_at_tick: u64 },
    /// The timed 00440a40 placement has run, but the source script lock and
    /// -1 counters remain until a separate world callback releases them.
    StageStartLocked,
    /// Stage 13 opcode 6 with zero spawns, before opcode 7 can be read.
    Stage13FinalHallLock,
    /// Stage 13 opcode 7 has changed the moving-hall endpoint branch.
    Stage13Endpoint,
    Finishing {
        elapsed: u16,
        exit_open: bool,
    },
    /// The PC stage loop returned code 2. Wait for Bevy's state transition
    /// without running another completion callback in this fixed-frame batch.
    ClearRequested { exit_open: bool },
    /// A source event has completed, but its stage callback is not translated.
    SourceCallbackPending { address: u32 },
}

impl StageRun {
    /// A physical walkout, rather than timeout completion, earns the next-entry weapon.
    pub(crate) fn pending_entry_weapon_reward(&self) -> bool {
        self.exit_state.advance_flag == 1
    }

    pub(crate) fn route_selection_active(&self) -> bool {
        self.stage22_started
            && self.exit_state.completion_counter == 0
            && !matches!(self.progress,
                StageProgress::Finishing { .. } | StageProgress::ClearRequested { .. })
    }

    pub(super) fn pending_source_callback(&self) -> Option<u32> {
        match &self.progress {
            StageProgress::SourceCallbackPending { address } => Some(*address),
            _ => None,
        }
    }

    /// Shared source stage phase used by camera and scene draw callbacks.
    /// Keeping one mapping prevents geometry from lagging behind camera rules.
    pub(crate) fn source_stage_state(&self) -> i32 {
        match self.section {
            StageSection::Opening => 0,
            StageSection::GateArmed | StageSection::GateOpened => 1,
            StageSection::BeyondGate => 2,
            StageSection::VehicleComplete => 3,
        }
    }

    /// Stage 11's camera target from 00407aa0, in original map units.
    pub(super) fn camera_aim(&self, player_z_fixed: i32) -> (i32, i32) {
        match self.section {
            StageSection::Opening => (
                0x8c0,
                (-0x0a80_0000_i32)
                    .wrapping_sub(player_z_fixed)
                    .wrapping_mul(2)
                    >> 16,
            ),
            StageSection::GateArmed | StageSection::GateOpened => (0x100, 0xd40),
            StageSection::BeyondGate => (0x100, -0x700),
            StageSection::VehicleComplete if self.exit_barrier_open() => (0x80, 0xd40),
            StageSection::VehicleComplete => (0, -0x180),
        }
    }

    pub(super) fn exit_barrier_open(&self) -> bool {
        matches!(self.progress, StageProgress::Finishing { exit_open: true, .. }
            | StageProgress::ClearRequested { exit_open: true })
    }
}

#[path="stage_tail_players.rs"]
mod stage_tail_players;
pub(crate) use stage_tail_players::StagePlayers;

///The448A80 return4 gate at441216 precedes all42CCE0/completion work.
///The outer schedule guard only stops a subsequent batched tick.
pub(crate) fn source_tail_has_not_returned(terminal:Option<Res<crate::player_life::PlayerRunTerminal>>)->bool{
    !terminal.is_some_and(|terminal|terminal.emitted())
}

/// The PC stage host 00440d40 processes the current exit counter before
/// advancing it. Run before `advance_wave` so the first reward tick follows
/// the frame that starts completion.
pub fn advance_stage_exit_frame(
    stage: Res<StageBlueprint>,
    mut run: ResMut<StageRun>,
    mut player: StagePlayers,
    mut lives: ResMut<PlayerLives>,
    mut sounds: ResMut<SoundCueQueue>,
    mut next: ResMut<NextState<GamePhase>>,
    mut predicate_services: ExitPredicateServices<'_>,
) {
    if player.terminal_returned(){return}
    let StageProgress::Finishing { elapsed, exit_open } = run.progress else {
        return;
    };
    let rows=match player.snapshot(){Ok(rows)=>rows,Err(error)=>{error!("stage completion: {error}");return}};
    // The interpreter or position predicate installed counter one on the
    // preceding frame. 00440d40 now skips the interpreter and advances it.
    let stage_index = stage.stage_id.campaign_index().expect("PC campaign stage");
    let tick=run.ticks;

    let StageRun{exit_state:source,exit_predicate,physical_exit_crossed,..}=&mut *run;
    if source.completion_counter == 0 {
        source.completion_counter = i32::from(elapsed);
    }
    debug_assert_eq!(source.completion_counter, i32::from(elapsed));
    rows.read_exit_players(source,&lives);
    let effects = source.tick_stage_index_with_exit(stage_index as i32, ExitFrameInput {
        player_count: rows.count(),
        enemy_types: [-1; 6],
        //This compatibility field is unused by the live callback API.
        exit_gate_crossed:false,
        scheduler:None,
    },|players|{
        let actors=rows.exit_actors_with_health(players);
        let crossed=predicate_services.evaluate(stage_index,rows.count(),exit_predicate,actors,tick)?;
        *physical_exit_crossed=crossed;
        Ok(crossed)
    }).expect("validated PC live completion predicate");
    player.write_exit_players(&rows,source,&mut lives);
    for sound in effects.sounds {
        sounds.push(sound.sound_id, sound.volume, sound.pitch);
    }
    if effects.return_code_2 {
        run.progress = StageProgress::ClearRequested { exit_open };
        next.set(GamePhase::Cleared);
        info!("Stage {} source exit returned code 2 at tick {}", stage.stage_id.as_str(), run.ticks + 1);
    } else {
        run.progress = StageProgress::Finishing {
            elapsed: u16::try_from(source.completion_counter)
                .expect("PC stage exit counter stays within 0..=240"),
            exit_open,
        };
    }
}

#[derive(Clone, Debug,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnSequence {
    #[serde(with="checkpoint::index")]
    pub(super) wave_index: usize,
    #[serde(with="checkpoint::index")]
    pub(super) next_spawn: usize,
    #[serde(deserialize_with="checkpoint::required_option")]
    pub(super) delay_remaining: Option<u16>,
}

///Capabilities used by the post-camera interpreter. Control callbacks own
///their earlier frame slot; an installed plan makes this phase observe them.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct StageCallbackContext<'w> {
    pub(super) subway: Option<ResMut<'w, crate::stage41_host::Stage41Host>>,
    pub(super) static_plan: Option<Res<'w, crate::game::static_frame_pipeline::StaticFramePlan>>,
    pub(super) hall: Option<Res<'w, crate::game::stage13_hall_host::HallSceneBindings>>,
    pub(super) collision: Option<ResMut<'w, WorldCollision>>,
    pub(super) stage14_control: Option<Res<'w, crate::game::stage14_explosion_control::Stage14ControlPlan>>,
}

pub(super) fn advance_wave(
    mut commands: Commands,
    stage: Res<StageBlueprint>,
    motion: Res<MotionProfile>,
    mut run: ResMut<StageRun>,
    mut slots: ResMut<ActorSlots>,
    mut combat: ResMut<CombatDirector>,
    player: StagePlayers,
    enemies: Query<&Fighter, With<Enemy>>,
    enemy_positions: Query<(&Body, &Fighter), With<Enemy>>,
    mut props: Query<&mut Prop>,
    mut items: ResMut<WorldItems>,
    mut actor_names: ResMut<ActorNameRegistry>,
    mut next: ResMut<NextState<GamePhase>>,
    mut stage21: Option<ResMut<crate::stage21_object_host::Stage21ObjectHost>>,
    mut script_gates: Option<ResMut<crate::script_gate_runtime::ScriptGateRuntime>>,
    mut callbacks: StageCallbackContext,
) {
    let early_control = callbacks.static_plan.is_some() || crate::game::stage14_explosion_control::observes_control(&stage, callbacks.stage14_control.as_deref());
    if matches!(run.progress, StageProgress::ClearRequested { .. }) {
        return;
    }
    //One semantic frame commit for every stage, even when return4 suppresses
    //this frame's tail. Earlier controller/camera readers still use ticks+1.
    run.ticks+=1;
    if player.terminal_returned(){return}
    if stage.stage_id.as_str() == "13" {
        if callbacks.hall.is_none()||callbacks.collision.is_none(){error!("Stage13 interpreter requires actual earlier hall/scene/map owners");commands.queue(|world:&mut World|{world.write_message(bevy::app::AppExit::error());});return;}
        return advance_stage13(
            commands, stage, motion, run, slots, combat, player, enemies, enemy_positions, items, actor_names, next, callbacks.collision.take().unwrap(),
        );
    }
    // Stage11 has its separate gate/vehicle sequence below. Every other
    // admitted ordinary script uses this scheduler; admission belongs to the
    // content boundary, not a second list that can silently select Stage11.
    if stage.stage_id.as_str() != "11" {
        return advance_stage12(commands, stage, motion, run, slots, combat, player, enemies, items, actor_names, next, stage21, script_gates, callbacks.subway, early_control);
    }
    let tick = run.ticks;
    let players=match player.snapshot(){Ok(rows)=>rows,Err(error)=>{error!("stage interpreter: {error}");return}};
    let gate=players.gate();
    // 00432990 can start completion at the physical exit even while an
    // event still has living enemies or queued spawns. Once the counter is
    // nonzero, 00440d40 stops calling the stage script interpreter.
    if matches!(run.progress, StageProgress::Finishing { .. }) {
        // advance_stage_exit_frame owns the PC 00440d40 counter and return.
        return;
    }
    let live_enemies = enemies.iter().filter(|fighter| fighter.health > 0).count();
    if let StageProgress::Spawning(sequence) = &mut run.progress {
        let wave = &stage.waves[sequence.wave_index];
        // 0042cce0 pauses its delay clock when the current live-actor count
        // equals the event header's second word (4 in the fifth event).
        if live_enemies == wave.active_actor_threshold {
            return;
        }
        let spawn = &wave.spawns[sequence.next_spawn];
        match sequence.delay_remaining {
            None => sequence.delay_remaining = Some(spawn.delay_ticks),
            Some(remaining) if remaining > 1 => sequence.delay_remaining = Some(remaining - 1),
            Some(_) => {
                let Some(entity)=spawn_enemy(&mut commands, &spawn.enemy, &motion, &mut slots, &mut items, &mut actor_names) else {
                    warn!("wave spawn waiting for a free actor slot");
                    return;
                };
                super::game::ordinary_actor_capability::install_primary(&mut commands,entity,&spawn.enemy,spawn.behavior,
                    stage.stage_id.campaign_index().expect("ordinary source campaign stage"));
                info!(
                    "wave {} enemy {} spawned at tick {}",
                    sequence.wave_index + 1,
                    sequence.next_spawn + 1,
                    tick
                );
                sequence.next_spawn += 1;
                sequence.delay_remaining = None;
                if sequence.next_spawn == wave.spawns.len() {
                    run.progress = StageProgress::WaitingForEnemies;
                }
            }
        }
        return;
    }
    if live_enemies > 0 {
        return;
    }
    if let StageProgress::WaitingForGate { wave_index } = run.progress {
        // PC 00407aa0 runs before the script interpreter. Its strict one-player
        // gate is Z > -1536 source units. The same callback clears source
        // item-pool records south of -1792 before changing the gate object.
        if run.section == StageSection::GateArmed && gate.crossed_z(WAVE_GATE_Z) {
            run.section = StageSection::BeyondGate;
            let removed_items = items.prune_stage11_gate_ground();
            for mut prop in &mut props {
                if prop.kind == PropKind::Gate {
                    prop.collision_code = 3;
                }
            }
            info!("PC stage-one position gate opened at tick {tick}; pruned {removed_items} ground item records");
        }
        if run.section == StageSection::GateArmed {
            return;
        }
        run.progress = StageProgress::Spawning(SpawnSequence {
            wave_index,
            next_spawn: 0,
            // 0043e0e0 clears the gate lock before 0042cce0 runs on this
            // source frame. The scheduler starts the first spawn delay now.
            delay_remaining: stage.waves[wave_index].spawns.first().map(|spawn| spawn.delay_ticks),
        });
        info!("wave {} lock cleared at tick {tick}", wave_index + 1);
        return;
    }
    if run.wave >= stage.waves.len() {
        // Final PC opcode 2 has zero spawns and starts the 240-frame exit
        // sequence; 00440d40 advances to Stage 12 on the next frames.
        run.progress = StageProgress::Finishing {
            elapsed: 1,
            exit_open: true,
        };
        info!("final Stage 11 event entered at tick {tick}");
        return;
    }
    let wave_index = run.wave;
    let wave = &stage.waves[wave_index];
    run.wave += 1;
    // PC 0042cce0 copies each event header's third word into 0046f054.
    // Stage 11 uses this scheduler too: its third encounter raises the
    // allowed simultaneous primary suits from one to two.
    combat.set_source_claim_limit(wave.claim_limit);
    if let WaveKind::Locked(command) = wave.kind {
        if stage.stage_id.as_str()=="71"{
            let mut state=fighting_force_pc_core::pc_script_command20::ScriptCommandState{
                stage_state:run.scripted_sequence.state.stage_phase,script_locked:run.scripted_sequence.state.script_locked};
            command.install(&mut state);run.scripted_sequence.state.stage_phase=state.stage_state;
            run.scripted_sequence.state.script_locked=state.script_locked;
            run.section=StageSection::GateArmed;run.progress=StageProgress::WaitingForGate{wave_index};return;
        }
        assert_eq!(command, ScriptLock::Crossing, "Stage 11 crossing command");
        run.section = StageSection::GateArmed;
        run.progress = StageProgress::WaitingForGate { wave_index };
        info!(
            "wave {} PC opcode-3 lock installed at tick {tick}",
            wave_index + 1
        );
        return;
    }
    info!(
        "wave {} event started: {} delayed spawns",
        wave_index + 1,
        wave.spawns.len()
    );
    run.progress = StageProgress::Spawning(SpawnSequence {
        wave_index,
        next_spawn: 0,
        delay_remaining: None,
    });
}

fn advance_stage13(
    commands: Commands,
    stage: Res<StageBlueprint>,
    motion: Res<MotionProfile>,
    mut run: ResMut<StageRun>,
    slots: ResMut<ActorSlots>,
    combat: ResMut<CombatDirector>,
    player: StagePlayers,
    enemies: Query<&Fighter, With<Enemy>>,
    _enemy_positions: Query<(&Body, &Fighter), With<Enemy>>,
    items: ResMut<WorldItems>,
    actor_names: ResMut<ActorNameRegistry>,
    next: ResMut<NextState<GamePhase>>,
    mut collision:ResMut<WorldCollision>,
) {
    if matches!(run.progress, StageProgress::ClearRequested { .. }) {
        return;
    }
    //43B770 already advanced the sole Hall owner before actor-late. The
    //post-camera interpreter observes its lock; it must not tick it again.
    let frame=run.ticks;
    let script_locked=run.hall.as_ref().expect("Stage13 controller initialized").script_locked();
    if let StageProgress::WaitingForHall { wave_index } = run.progress {
        if !script_locked {
            // At the opening release, the interpreter installs event zero
            // after this hall callback. Later event headers were installed
            // by advance_stage12 on the preceding unlocked callback.
            if wave_index == 0 {
                run.hall.as_mut().unwrap().install_op6_lock();
            }
            run.progress = StageProgress::Spawning(SpawnSequence {
                wave_index,
                next_spawn: 0,
                //A later opcode6 header is already loaded. This same
                //unlocked42CCE0 call may read its first delay, except while
                //the actual actor-count equality gate blocks interpretation.
                delay_remaining: if wave_index>0 && enemies.iter().filter(|f|f.health>0).count()!=stage.waves[wave_index].active_actor_threshold {
                    stage.waves[wave_index].spawns.first().map(|spawn|spawn.delay_ticks)
                }else{None},
            });
            run.wave = wave_index + 1;
            info!("Stage 13 opcode-6 event {} unlocked at tick {frame}", wave_index + 1);
        }
        return;
    }
    if matches!(run.progress, StageProgress::Stage13FinalHallLock) {
        if !script_locked {
            run.hall.as_mut().unwrap().install_op7_endpoint();
            run.progress = StageProgress::Stage13Endpoint;
            info!("Stage 13 opcode-7 endpoint installed at tick {frame}");
        }
        return;
    }
    if matches!(run.progress, StageProgress::Stage13Endpoint) {
        if !script_locked {
            //Actual authored next header is zero-spawn opcode2: installs
            //counter1 now. The existing host processes it on the next frame.
            let Some(record)=collision.exit_control_record()else{error!("Stage13 opcode2 lost actual exit record");return;};
            if let Err(error)=collision.set_map_control(record,0){error!("Stage13 opcode2 endpoint: {error}");return;}
            run.hall.as_mut().unwrap().lock_script();run.stage13_endpoint_disabled=true;
            run.progress=StageProgress::Finishing{elapsed:1,exit_open:true};
            info!("Stage13 source opcode2 completion installed at tick {frame}");
        }
        return;
    }
    if matches!(run.progress, StageProgress::Finishing { .. }) {
        return advance_stage12(commands, stage, motion, run, slots, combat, player, enemies, items, actor_names, next, None, None, None, false);
    }
    if script_locked {
        return;
    }
    advance_stage12(commands, stage, motion, run, slots, combat, player, enemies, items, actor_names, next, None, None, None, false);
}

/// Stage-index-one script scheduling and the Stage 13 opening event. The
/// Stage 12 opcode-4 position gate is the 0043b000 -> 004041a0 test.
fn advance_stage12(
    mut commands: Commands,
    stage: Res<StageBlueprint>,
    motion: Res<MotionProfile>,
    mut run: ResMut<StageRun>,
    mut slots: ResMut<ActorSlots>,
    mut combat: ResMut<CombatDirector>,
    player: StagePlayers,
    enemies: Query<&Fighter, With<Enemy>>,
    mut items: ResMut<WorldItems>,
    mut actor_names: ResMut<ActorNameRegistry>,
    mut next: ResMut<NextState<GamePhase>>,
    mut stage21: Option<ResMut<crate::stage21_object_host::Stage21ObjectHost>>,
    mut script_gates: Option<ResMut<crate::script_gate_runtime::ScriptGateRuntime>>,
    mut subway: Option<ResMut<crate::stage41_host::Stage41Host>>,
    early_control: bool,
) {
    let tick = run.ticks;
    if matches!(run.progress, StageProgress::StageStartTimer { .. } | StageProgress::StageStartLocked) {
        return;
    }
    let players=match player.snapshot(){Ok(rows)=>rows,Err(error)=>{error!("stage interpreter: {error}");return}};
    let gate=players.gate();
    let live_enemies = enemies.iter().filter(|fighter| fighter.health > 0).count();
    if matches!(run.progress, StageProgress::SourceCallbackPending { .. }) {
        return;
    }
    if matches!(run.progress, StageProgress::Finishing { .. }) {
        // The shared exit owner advances the original counter before this
        // scheduler callback, as 00440d40 does.
        return;
    }
    if let StageProgress::WaitingForSequence {wave_index} = run.progress {
        if run.scripted_sequence.state.script_locked || !run.sequence_commands.is_empty(){return;}
        run.progress=StageProgress::Spawning(SpawnSequence {wave_index,next_spawn:0,
            delay_remaining:stage.waves[wave_index].spawns.first().map(|spawn|spawn.delay_ticks)});
        return;
    }
    if let StageProgress::WaitingForGate { wave_index } = run.progress {
        // Compare source fixed-point coordinates. The two source predicates
        // have opposite directions: 004041a0 is Z < -256 for Stage 12,
        // while 00404140 is Z > 32 for Stage 14.
        let crossed_source_gate = match stage.stage_id.as_str() {
            "14" | "33" | "33A" if early_control => !run.scripted_sequence.state.script_locked,
            "12" if early_control => run.section==StageSection::BeyondGate,
            "12" => players.before_z(-0x0100_0000),
            "14" => gate.crossed_z(0x0020_0000),
            "66" | "71" => !run.scripted_sequence.state.script_locked,
            "33" => {
                let state = &mut run.scripted_sequence.state;
                //Canonical43B770 may already have released this exact lock.
                !state.script_locked || fighting_force_pc_core::pc_stage_control::release_stage33_crossing(
                    &mut state.stage_phase, &mut state.script_locked,
                    &gate)
            },
            "33A" => !run.scripted_sequence.state.script_locked || release_street_crossing(&mut commands,&mut run,
                &gate),
            _ => false,
        };
        if let Some(host) = script_gates.as_ref() {
            if host.script_locked() { return; }
        } else if let Some(host) = subway.as_ref() {
            if host.runtime.world.script_locked { return; }
        } else if stage.stage_id.as_str() == "21" {
            if stage21.as_ref().expect("Stage 21 object host").script_locked { return; }
        } else if !crossed_source_gate {
            return;
        }
        if !(stage.stage_id.as_str()=="12"&&early_control){run.section = StageSection::GateOpened;}
        run.progress = StageProgress::Spawning(SpawnSequence {
            wave_index,
            next_spawn: 0,
            delay_remaining: if matches!(stage.stage_id.as_str(),"21"|"66") {
                stage.waves[wave_index].spawns.first().map(|spawn| spawn.delay_ticks)
            } else { None },
        });
        info!("Stage {} position gate unlocked at tick {tick}", stage.stage_id.as_str());
        return;
    }
    let spawn_origin = run.scripted_sequence.state;
    let retire_initialized_spawn=spawn_origin.retire_initialized_spawn(run.sequence_truck_model);
    if let StageProgress::Spawning(sequence) = &mut run.progress {
        let wave = &stage.waves[sequence.wave_index];
        if live_enemies == wave.active_actor_threshold {
            return;
        }
        let Some(spawn) = wave.spawns.get(sequence.next_spawn) else {
            run.progress = StageProgress::WaitingForEnemies;
            return;
        };
        match sequence.delay_remaining {
            None => sequence.delay_remaining = Some(spawn.delay_ticks),
            Some(remaining) if remaining > 1 => sequence.delay_remaining = Some(remaining - 1),
            Some(_) => {
                let behavior=spawn.behavior;
                let spawn = resolve_wave_spawn(&spawn.enemy, &spawn_origin);
                let Some(entity)=spawn_enemy(&mut commands, &spawn, &motion, &mut slots, &mut items, &mut actor_names) else {
                    warn!("Stage {} spawn waits for a free actor slot", stage.stage_id.as_str());
                    return;
                };
                if spawn.source_type==50 {
                    super::game::vulkan_bootstrap::queue_install(&mut commands,entity,behavior,
                        stage.stage_id.campaign_index().expect("source campaign stage"));
                }
                if spawn.source_type==48 {
                    super::game::jet_bootstrap::queue_install(&mut commands,entity,behavior,
                        stage.stage_id.campaign_index().expect("source campaign stage"));
                }
                super::game::ordinary_actor_capability::install_primary(&mut commands,entity,&spawn,behavior,
                    stage.stage_id.campaign_index().expect("ordinary source campaign stage"));
                if retire_initialized_spawn {
                    commands.queue(move |world:&mut World|super::game::retire_script_initialized_actor(world,entity));
                }
                info!(
                    "Stage {} event {} enemy {} spawned at tick {tick}",
                    stage.stage_id.as_str(),
                    sequence.wave_index + 1,
                    sequence.next_spawn + 1
                );
                sequence.next_spawn += 1;
                sequence.delay_remaining = None;
                if sequence.next_spawn == wave.spawns.len() {
                    run.progress = StageProgress::WaitingForEnemies;
                }
            }
        }
        return;
    }
    if live_enemies > 0 {
        return;
    }
    if run.wave == stage.waves.len() {
        if stage.script_ending == crate::stage_script::ScriptEnding::Exhausted {
            // 0042cce0 returns -1 without changing script/final-wave flags.
            // 00440d40 waits for actor types to retire, not just zero HP.
            // Current exhausted streams (15/41) have no type17 vehicles.
            if !enemies.is_empty() {
                return;
            }
            run.progress = StageProgress::Finishing {
                elapsed: 1,
                exit_open: false,
            };
            info!("Stage {} script exhausted and enemy slots retired at tick {tick}",stage.stage_id.as_str());
            return;
        }
        if stage.stage_id.as_str() == "13" {
            // The seventh Stage 13 record is opcode 6 with zero spawns.
            // It sets the same source lock before opcode 7 can be read.
            run.hall.as_mut().expect("Stage 13 hall state").install_op6_lock();
            run.progress = StageProgress::Stage13FinalHallLock;
            info!("Stage 13 zero-spawn opcode-6 lock installed at tick {tick}");
            return;
        }
        // Final zero-spawn opcode-2 event begins the common 240-frame
        // completion counter and clears the source map exit barrier.
        if let Some(host) = subway.as_mut() {
            host.runtime.world.script_locked = true;
            host.runtime.world.final_wave = true;
        }
        run.progress = StageProgress::Finishing {
            elapsed: 1,
            exit_open: true,
        };
        info!("Stage {} final event entered at tick {tick}", stage.stage_id.as_str());
        return;
    }
    let wave_index = run.wave;
    let wave = &stage.waves[wave_index];
    run.wave += 1;
    combat.set_source_claim_limit(wave.claim_limit);
    if let WaveKind::HoverBikeWave { pattern, paths } = &wave.kind {
        if let Err(error) = start_hover_bike_wave(&mut run, &mut items, &mut combat, *pattern, paths) {
            run.wave -= 1;
            warn!("hover-bike event waits: {error}");
            return;
        }
        run.progress = StageProgress::WaitingForSequence { wave_index };
        info!("Stage {} event{} launched {} hover-bikes",stage.stage_id.as_str(),wave_index+1,paths.len());
        return;
    }
    if matches!(wave.kind,WaveKind::FloorBoundary) {
        arm_floor_boundary(&mut commands,&mut run);
        run.progress=StageProgress::WaitingForSequence {wave_index};
        return;
    }
    if matches!(wave.kind, WaveKind::EndHoverBikeTracking) {
        run.hover_bike_tracking.timer = 0;
        run.scripted_sequence.state.pitch_override = 0;
    }
    if matches!(wave.kind,WaveKind::BusBreakup) {
        run.bus_breakup_requested=true;
        run.scripted_sequence.state.script_locked=true;
        run.progress=StageProgress::WaitingForSequence {wave_index};
        return;
    }
    if let WaveKind::Sequence(command) = wave.kind {
        if !matches!(stage.stage_id.as_str(), "61" | "64") {
            run.progress=StageProgress::SourceCallbackPending {address:0x0042cce0};
            error!("Stage {} has no native sequence objects",stage.stage_id.as_str());
            return;
        }
        run.sequence_commands.push(command);
        run.progress=if matches!(command,fighting_force_pc_core::pc_scripted_sequence::SequenceCommand::HelicopterRetarget {..}){
            StageProgress::Spawning(SpawnSequence{wave_index,next_spawn:0,delay_remaining:None})
        } else {StageProgress::WaitingForSequence{wave_index}};
        return;
    }
    if let WaveKind::StageStartTimer { header_spawn_count: -1 } = wave.kind {
        run.progress = StageProgress::StageStartTimer { elapsed: 1, installed_at_tick: tick };
        info!("Stage {} PC timed start installed at tick {tick}", stage.stage_id.as_str());
        return;
    }
    if let WaveKind::Locked(command) = wave.kind {
        if stage.stage_id.as_str()=="72" {
            let mut state=fighting_force_pc_core::pc_script_command20::ScriptCommandState {
                stage_state:run.scripted_sequence.state.stage_phase,
                script_locked:run.scripted_sequence.state.script_locked};
            command.install(&mut state);
            run.scripted_sequence.state.stage_phase=state.stage_state;
            run.scripted_sequence.state.script_locked=state.script_locked;
            if crate::stage72_motion::begin_source_completion(&mut run){return;}
        }
        if stage.stage_id.as_str()=="66" {
            crate::stage66_crossing::install(&mut run,command).expect("actual Stage66 crossing command");
            run.section=StageSection::GateArmed;
            run.progress=StageProgress::WaitingForGate{wave_index};
            return;
        }
        if matches!(stage.stage_id.as_str(),"33" | "33A" | "61") {
            let mut lock=fighting_force_pc_core::pc_script_command20::ScriptCommandState {
                stage_state:run.scripted_sequence.state.stage_phase,
                script_locked:run.scripted_sequence.state.script_locked};
            command.install(&mut lock);
            run.scripted_sequence.state.stage_phase=lock.stage_state;
            run.scripted_sequence.state.script_locked=lock.script_locked;
            run.progress=if matches!(stage.stage_id.as_str(),"33"|"33A") {
                StageProgress::WaitingForGate { wave_index }
            } else { StageProgress::WaitingForSequence{wave_index} };
            return;
        }
        if let Some(host) = subway.as_mut() {
            host.install_lock(command).expect("verified subway script lock");
            run.section = StageSection::GateArmed;
            run.progress = StageProgress::WaitingForGate { wave_index };
            info!("Stage {} {command:?} lock installed event={} state={} tick={tick}",stage.stage_id.as_str(),wave_index+1,host.runtime.world.stage_state);
            return;
        }
        if let Some(host) = script_gates.as_mut() {
            host.install_lock(command).expect("validated source callback command");
            run.section = StageSection::GateArmed;
            run.progress = StageProgress::WaitingForGate { wave_index };
            info!("Stage {} {command:?} lock installed at tick {tick}", stage.stage_id.as_str());
            return;
        }
        if stage.stage_id.as_str() == "21" {
            let host = stage21.as_mut().expect("Stage 21 object host");
            host.install_lock(command).expect("validated Stage 21 script command");
            run.section = StageSection::GateArmed;
            run.progress = StageProgress::WaitingForGate { wave_index };
            info!("Stage 21 {command:?} lock installed event={} state={} tick={tick}", wave_index+1, host.stage_state);
            return;
        }
        if stage.stage_id.as_str() == "13" {
            assert_eq!(command, ScriptLock::Hall, "Stage 13 hall command");
            run.hall.as_mut().expect("Stage 13 hall state").install_op6_lock();
            run.progress = StageProgress::WaitingForHall { wave_index };
            info!("Stage 13 opcode-6 event {} installed at tick {tick}", wave_index + 1);
            return;
        }
        run.section = StageSection::GateArmed;
        run.progress = StageProgress::WaitingForGate { wave_index };
        info!("Stage {} source lock installed at tick {tick}", stage.stage_id.as_str());
        return;
    }
    run.progress = StageProgress::Spawning(SpawnSequence {
        wave_index,
        next_spawn: 0,
        delay_remaining: None,
    });
    info!("Stage {} event {} started at tick {tick}", stage.stage_id.as_str(), wave_index + 1);
}

/// PC 0042cce0 checks the start timer before the script lock. This system
/// follows the interpreter in Bevy's fixed-frame chain, so resetting the
/// stage clock on the 31st timer callback remains visible at frame end.
pub(super) fn advance_stage_start_reset(
    stage: Res<StageBlueprint>,
    mut run: ResMut<StageRun>,
    mut camera: ResMut<CameraHeading>,
    mut actor_reset: ParamSet<(
        Query<(Entity,&super::game::ActorSlot,&mut Body,&mut PlayerHeading,&mut Fighter,Option<&mut crate::actor_elevation::ActorElevation>),With<Player>>,
        super::game::player_action_completion::CompletionInputs,
        super::game::player_stage_reset::ResetInputsAndLinks,
    )>,
    session:Option<Res<super::game::player_session::SessionPlayers>>,
    terminal:Option<Res<crate::player_life::PlayerRunTerminal>>,
    collision:Option<Res<WorldCollision>>,
) {
    if terminal.as_ref().is_some_and(|terminal|terminal.emitted()){return}
    if stage.stage_id.as_str() != "22" {
        return;
    }
    let StageProgress::StageStartTimer { elapsed, installed_at_tick } = run.progress else {
        return;
    };
    let step = stage_start_timer_step(elapsed, installed_at_tick, run.ticks);
    if step == StageStartTimerStep::Counting(elapsed) {
        return;
    }
    match step {
        StageStartTimerStep::Counting(timer) => {
            run.progress = StageProgress::StageStartTimer { elapsed: timer, installed_at_tick };
        }
        StageStartTimerStep::RestartStage => {
            // 00440a40 reads the campaign-indexed position/heading arrays
            // initialized by 0041a590. The same tables feed StageBlueprint.
            let start = stage.stage_id.source_start_pose().expect("Stage 22 PC start pose");
            let entities=if let Some(session)=session.as_ref(){session.entities().to_vec()}
                else{match actor_reset.p0().single(){Ok((entity,_,_,_,_,_))=>vec![entity],Err(_)=>{error!("Stage22 reset needs explicit pair or one Solo row");return}}};
            if !(1..=2).contains(&entities.len()){error!("Stage22 reset unsupported count");return}
            for(index,&entity)in entities.iter().enumerate(){
                match actor_reset.p0().get(entity){Ok((_,slot,_,_,_,_))if usize::from(slot.0)==index=>{},
                    _=>{error!("Stage22 reset admitted actor/slot missing");return}}
            }
            //All fallible paired table/identity reads precede either placement.
            let exe=if entities.len()==2{let Some(collision)=collision.as_ref()else{error!("Stage22 paired reset needs actual direction tables");return};collision.executable()}else{&[]};
            let layout=match fighting_force_pc_core::pc_player_startup::player_start_layout(exe,entities.len(),
                fighting_force_pc_core::pc_player_startup::StagePlayerPose{x_units:start.x_units,z_units:start.z_units,heading_index:start.heading_index as i16}){
                Ok(layout)=>layout,Err(error)=>{error!("Stage22 source placement: {error}");return}};
            let completed=match actor_reset.p1().prepare(&entities){Ok(completed)=>completed,Err(error)=>{error!("Stage22 action completion: {error}");return}};
            //440A40/449600 clears effective button latches and outgoing7A.
            //Physical held inputs, equipment and every incoming78 survive.
            let owners=(0..entities.len()).map(|index|super::game::PlayerSlot::new(index as u8).expect("prevalidated reset slot")).collect::<Vec<_>>();
            actor_reset.p2().apply(&owners);
            for(&entity,placement)in entities.iter().zip(layout.placements.as_slice()){
                let mut players=actor_reset.p0();
                let(_,_,mut body,mut heading,mut fighter,elevation)=players.get_mut(entity).expect("prevalidated Stage22 row");
                body.source_position=crate::world_collision::FixedPoint{x:placement.x_fixed,z:placement.z_fixed};
                body.position=body.source_position.world();body.velocity=Vec2::ZERO;
                *heading=PlayerHeading::new(start.heading_index);
                fighter.facing=crate::enemy_steering::facing(start.heading_index);
                if let(Some(y),Some(mut elevation))=(placement.y_reset_fixed,elevation){elevation.set_source_fixed(y);}
            }
            //42CD1C/42CD21 complete both selected actions without seeking
            //a final pose or changing source+24. Consume at real callbacks.
            actor_reset.p1().publish(completed);
            camera.apply_player_start(layout.camera);
            run.ticks = 0;
            run.stage22_started = true;
            run.progress = StageProgress::StageStartLocked;
            info!("Stage 22 timed player placement applied; source script remains locked");
        }
        StageStartTimerStep::Inactive => unreachable!("positive Stage 22 timer"),
    }
}

/// PC `00425880 -> 00449ad0` updates Stage 22 map gates before the actor
/// pass. The collision world retains the opened gates across later frames.
pub(super) fn advance_stage22_presentation(
    stage: Res<StageBlueprint>,
    run: Res<StageRun>,
    mut collision: ResMut<WorldCollision>,
) {
    if stage.stage_id.as_str() != "22" { return; }
    let completion = i32::from(matches!(run.progress,
        StageProgress::Finishing { .. } | StageProgress::ClearRequested { .. }));
    collision.advance_stage22_presentation(i32::from(run.stage22_started), completion);
    if run.stage22_started && run.ticks == 0 {
        info!("Stage 22 presentation opened MPD gates {:?}",
            collision.stage22_special_gate_values());
    }
}

/// `00440d40` checks `00432990` after the interpreter on every stage,
/// including while a stage script is locked. Run after source callbacks and
/// timed player placement so this reads their new position on that frame.
#[derive(bevy::ecs::system::SystemParam)]
pub struct ExitPredicateServices<'w> {
    route: ResMut<'w,super::campaign_route::CampaignRoute>,
    subway: Option<ResMut<'w,crate::stage41_host::Stage41Host>>,
    telemetry: ResMut<'w,super::telemetry::Telemetry>,
}
impl ExitPredicateServices<'_> {
    fn evaluate(&mut self,stage_index:usize,player_count:usize,predicate:&mut CampaignExitState,
        actors:[ExitActor;2],tick:u64)->Result<bool,String> {
        let boarding_before=self.subway.as_ref().filter(|_|stage_index==13)
            .map(|host|(host.runtime.world.selected_side,host.runtime.world.respawn_count));
        predicate.route=self.route.source_byte();
        let crossed=if stage_index==13 {
            self.subway.as_mut().ok_or("Stage42 canonical subway state absent")?.runtime
                .evaluate_exit(predicate,player_count as i32,actors)?
        }else{predicate.evaluate(stage_index,player_count as i32,actors)?};
        if let Some((side,count))=boarding_before
            && (side as u8!=predicate.route||count!=predicate.respawn_timer||crossed) {
            self.telemetry.record_event(tick,"subway_exit_predicate",&format!(
                "side {side}->{} boarding {count}->{} crossed={crossed}",predicate.route,predicate.respawn_timer));
        }
        *self.route=super::campaign_route::CampaignRoute::from_source_byte(predicate.route)
            .map_err(|error|format!("PC exit predicate route: {error}"))?;
        Ok(crossed)
    }
}

pub(super) fn advance_stage_exit(
    stage:Res<StageBlueprint>,mut run:ResMut<StageRun>,
    player:StagePlayers,
    mut predicate_services:ExitPredicateServices<'_>,
) {
    if player.terminal_returned()||matches!(run.progress,StageProgress::ClearRequested{..}){return;}
    //A completion frame already performed its one/two source calls above.
    //A newly installed opcode2/exhausted counter1 still owes the ZERO-entry
    //frame's predicate after the scheduler. Existing canonical counter state
    //distinguishes these cases; no per-frame saved latch is needed.
    let newly_installed=matches!(run.progress,StageProgress::Finishing{elapsed:1,..})
        &&run.exit_state.completion_counter==0;
    if matches!(run.progress,StageProgress::Finishing{..})&&!newly_installed{return;}
    let rows=match player.snapshot(){Ok(rows)=>rows,Err(error)=>{error!("stage exit predicate: {error}");return}};
    let stage_index=stage.stage_id.campaign_index().expect("PC campaign stage");
    let actors=rows.exit_actors();
    let tick=run.ticks;
    let crossed=predicate_services.evaluate(stage_index,rows.count(),&mut run.exit_predicate,actors,tick)
        .expect("validated PC campaign exit predicate");
    run.physical_exit_crossed=crossed;
    if newly_installed {
        //Do not reset opcode2 exit_open or advance/heal counter1 on its entryframe.
        run.exit_state.completion_counter=1;
    }else if crossed {
        run.progress=StageProgress::Finishing{elapsed:1,exit_open:false};
        run.exit_state.completion_counter=1;
        info!("Stage {} source exit reached at tick {}",stage.stage_id.as_str(),run.ticks);
    }
}

fn stage_start_timer_step(elapsed: i32, installed_at_tick: u64, tick: u64) -> StageStartTimerStep {
    // The header call assigned timer=1. The first increment belongs to the
    // *following* 0042cce0 call, not to this same fixed-frame batch.
    if tick == installed_at_tick {
        return StageStartTimerStep::Counting(elapsed);
    }
    let mut source = ScriptState {
        stage_index: 6,
        stage_start_timer: elapsed,
        wave_lock: 1,
        remaining_enemies: -1,
        spawns_remaining: -1,
        ..Default::default()
    };
    advance_stage_start_timer(&mut source)
}



/// Resolve sequence-relative encounter content at allocation time. Keep the
///blueprint immutable so later spawns use the latest moving sequence origin.
fn resolve_wave_spawn(
    spawn: &super::content::EnemySpawn,
    sequence: &fighting_force_pc_core::pc_scripted_sequence::ScriptedSequenceState,
) -> super::content::EnemySpawn {
    let mut resolved = spawn.clone();
    let local = super::world_collision::FixedPoint::from_world(spawn.position);
    let [x,z] = sequence.resolve_spawn_position([local.x,local.z]);
    resolved.position = super::world_collision::FixedPoint {x,z}.world();
    resolved
}

/// Shared commands17/18; complete capacity admission precedes RNG or lock writes.
fn start_hover_bike_wave(
    run: &mut StageRun, items: &mut WorldItems, combat: &mut CombatDirector,
    pattern: fighting_force_pc_core::pc_hover_bike_spawn::WavePattern,
    paths: &[super::content::HoverBikePath],
) -> Result<(), String> {
    use super::game::world_items::ItemLocation;
    use fighting_force_pc_core::pc_object_interactions::WORLD_ITEM_SLOTS;
    let capacity = WORLD_ITEM_SLOTS.saturating_sub(items.slots.len())
        + items.slots.iter().filter(|item|item.location == ItemLocation::Removed).count();
    if paths.len() > capacity { return Err("shared item pool lacks capacity for wave".into()); }
    let effects = fighting_force_pc_core::pc_hover_bike_spawn::wave_effects(paths.len());
    run.scripted_sequence.state.script_locked = effects.lock_script;
    if effects.start_tracking {
        run.hover_bike_tracking.timer = 1;
        run.scripted_sequence.state.pitch_override = 1;
    }
    for (index,path) in paths.iter().enumerate() {
        items.spawn_hover_bike(pattern, paths.len()-index, path.source_row(),
            || combat.shared_random_word() as u16)?.ok_or("admitted hover-bike allocation failed")?;
    }
    Ok(())
}



///0042cce0 command15 arms the retained floor before ordinary actor callbacks.
fn arm_floor_boundary(commands: &mut Commands, run: &mut StageRun) {
    run.scripted_sequence.state.script_locked=true;
    run.scripted_sequence.state.stage_phase=1;
    commands.queue(|world:&mut World| {
        world.resource_mut::<WorldCollision>().set_floor_control(0)
            .expect("source floor command requires retained map binding");
    });
}



/// PC0042c560 visits proximity controls after enemy callbacks. Door counters
/// and headings live in StageRun so quickload restores the entire transition.
pub(crate) fn advance_aircraft_doors(
    scene: Option<Res<crate::stage_scene_visual::StageSceneAssets>>,
    mut run: ResMut<super::stage_flow::StageRun>,
    enemies: Query<(&super::game::ActorSlot, &super::game::Body, &super::game::EnemyBrain), With<super::game::Enemy>>,
) {
    let Some(scene) = scene else { return; };
    let controls: Vec<_> = scene.aircraft_door_controls()
        .collect();
    if run.aircraft_door_headings.len() != controls.len() {
        run.aircraft_door_headings = controls.iter().map(|control| control.heading_u16 as i16).collect();
    }
    let mut state = fighting_force_pc_core::pc_aircraft_door::AircraftDoor {
        opening: run.aircraft_door_opening, hold_frames: run.aircraft_door_hold_frames,
    };
    let phase = run.scripted_sequence.state.stage_phase;
    for (index, control) in controls.iter().enumerate() {
        let nearest = enemies.iter()
            .filter(|(slot, _, brain)| (2..8).contains(&slot.0) && brain.source_type != -1 && (brain.spawn_grace_remaining as i16) > 0)
            .map(|(_, body, _)| fighting_force_pc_core::pc_collision_math::approximate_distance(
                control.x_fixed >> 16, control.z_fixed >> 16,
                body.source_position.x >> 16, body.source_position.z >> 16))
            .min().unwrap_or(0x7fff).min(0x7fff);
        state.update_control(nearest, phase, &mut run.aircraft_door_headings[index]);
    }
    run.aircraft_door_opening = state.opening;
    run.aircraft_door_hold_frames = state.hold_frames;
}


fn release_street_crossing(commands:&mut Commands,run:&mut StageRun,
    players:&fighting_force_pc_core::pc_stage_control::PlayerGate)->bool {
    let state=&mut run.scripted_sequence.state;
    if !fighting_force_pc_core::pc_stage_control::release_stage33a_crossing(
        &mut state.stage_phase,&mut state.script_locked,players) {return false;}
    commands.queue(|world:&mut World| {
        world.resource_mut::<WorldCollision>().set_crossing_control(3)
            .expect("Stage33A crossing requires original retained floor binding");
    });
    true
}



#[path="stage_run_checkpoint.rs"]
mod checkpoint;





