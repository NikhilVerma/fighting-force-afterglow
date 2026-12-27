//! Fallible terminal preparation precedes canonical saved-domain publication.
//! PC 440D40/44D820 flow remains in PostGameFlow; no new score submission.
use super::*;

///Prepared semantic phase projection. No executable, personal score store,
///settings, device, or source host is replaced by this token.
pub(crate) struct PreparedCheckpointPhase {
    phase: GamePhase,
    entry_teardown: bool,
    host: Option<PreparedHost>,
}
struct PreparedHost {
    baseline: HighScores,
    session: Option<PostGameSession>,
    draw: Vec<ScoreDrawCommand>,
}
pub(crate) fn prepare_checkpoint_phase(
    world: &World,
    captured: GamePhase,
    phase: GamePhase,
    session: Option<PostGameSession>,
) -> Result<PreparedCheckpointPhase, String> {
    if !matches!(
        phase,
        GamePhase::Playing | GamePhase::Paused | GamePhase::Lost | GamePhase::Cleared | GamePhase::Cinematic
    ) {
        return Err("disk checkpoint phase has no admitted ordinary/terminal projection".into());
    }
    if world.contains_resource::<PendingCheckpointRestore>() {
        return Err("another checkpoint phase publication is pending".into());
    }
    if !world.contains_resource::<State<GamePhase>>()
        || !world.contains_resource::<NextState<GamePhase>>()
    {
        return Err("checkpoint phase needs installed state-transition owners".into());
    }
    validate_checkpoint_session(world, phase, session.as_ref())?;
    let host = match world.get_resource::<PostGameHost>() {
        Some(host) => {
            if !world.contains_resource::<PostGameScreen>() {
                return Err("checkpoint phase lacks terminal screen owner".into());
            }
            if !world.contains_resource::<FrameCount>() {
                return Err("checkpoint phase lacks presentation frame owner".into());
            }
            let baseline = host
                .replay_baseline
                .as_ref()
                .or(host.scores_before.as_ref())
                .unwrap_or(&host.flow.scores)
                .clone();
            let draw = match session.as_ref() {
                Some(saved) => saved.display.draw(&host.exe, &host.language)?,
                None => Vec::new(),
            };
            Some(PreparedHost {
                baseline,
                session,
                draw,
            })
        }
        None if session.is_none() => None,
        None => return Err("saved terminal phase requires live source host".into()),
    };
    Ok(PreparedCheckpointPhase {
        phase,
        entry_teardown: captured != GamePhase::Lost && phase == GamePhase::Lost,
        host,
    })
}
impl PreparedCheckpointPhase {
    ///In the exclusive canonical commit, before StateTransition OnEnter runs.
    ///Caller must retain admitted live host/screen/frame/state owners until finish.
    ///No source/session validation, draw generation, score or file writes here.
    pub(crate) fn publish(self, world: &mut World) {
        let phase = self.phase;
        crate::modern_menu::cancel_pending_entry(world);
        if let Some(mut lifecycle) = world.get_resource_mut::<SuccessfulScoreLifecycle>() {
            *lifecycle = Default::default();
        }
        world.insert_resource(PendingCheckpointRestore {
            phase,
            session: None,
            entry_teardown: false,
            prepared: Some(self),
        });
        world
            .resource_mut::<NextState<GamePhase>>()
            .set_if_different(phase);
    }
    pub(super) fn finish(self, world: &mut World) {
        //A captured pending Lost transition still owes the original terminal
        //entry teardown. An already-entered Lost session must keep saved queues.
        if self.entry_teardown {
            clear_terminal_entry(world);
        }
        let diagnostic_replay = self.host.as_ref().is_some_and(|h| h.session.is_some());
        if let Some(prepared) = self.host {
            let frame = world.resource::<FrameCount>().0;
            world.resource_scope(|world, mut host: Mut<PostGameHost>| {
                let mut screen = world.resource_mut::<PostGameScreen>();
                match prepared.session {
                    Some(saved) => {
                        host.flow = saved.flow;
                        host.cadence = saved.cadence;
                        host.display = saved.display;
                        host.replay_baseline = Some(prepared.baseline);
                        host.scores_before = saved.scores_before;
                        host.source_input = saved.source_input;
                        host.source_edges = saved.source_edges;
                        host.latest_input = saved.source_input;
                        host.presented_frames = saved.presented_frames;
                        host.submitted_score = saved.submitted_score;
                        host.submitted_marker = saved.submitted_marker;
                        host.submitted_rank = saved.submitted_rank;
                        host.last_update = Some(frame);
                        host.published_final_clear = saved.final_clear_pending.then_some(frame);
                        screen.showing = true;
                        screen.draw = prepared.draw;
                    }
                    None => {
                        //Use the pre-admitted baseline even if outgoing OnExit
                        //already cancelled a provisional live/replay session.
                        host.flow.scores = prepared.baseline;
                        host.flow.phase = PostGamePhase::Inactive;
                        host.replay_baseline = None;
                        host.scores_before = None;
                        host.display = PostGameDisplay::Clear;
                        host.cadence.reset();
                        host.last_update = None;
                        host.published_final_clear = None;
                        screen.showing = false;
                        screen.draw = prepared.draw;
                    }
                }
            });
        }
        if diagnostic_replay && self.phase == GamePhase::Cleared {
            world.init_resource::<SuccessfulScoreLifecycle>();
            world.resource_mut::<SuccessfulScoreLifecycle>().arm();
        }
        if let Some(mut menu) = world.get_resource_mut::<crate::modern_menu::MenuState>() {
            menu.restore_checkpoint_phase(self.phase);
        }
        let tick = world
            .get_resource::<crate::game::StageRun>()
            .map_or(0, |r| r.ticks);
        if let Some(mut telemetry) = world.get_resource_mut::<crate::telemetry::Telemetry>() {
            telemetry.record_event(
                tick,
                "checkpoint_phase_restore",
                &format!(
                    "phase={:?} terminal_policy={}",
                    self.phase,
                    if diagnostic_replay {
                        "non_persisting_diagnostic_replay"
                    } else {
                        "resume_saved_phase"
                    }
                ),
            );
        }
    }
}


