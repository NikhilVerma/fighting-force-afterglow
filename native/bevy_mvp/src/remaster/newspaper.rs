//! PC 44CC20 newspaper, recovered from C and disassembly.
//! Owns semantic progress only. Actual NEWSPAPR.MOD rendering, presentation,
//! controller polling and optional CD music are required host services.
use crate::finale_flow::NewspaperOutcome;
use fighting_force_pc_core::pc_scene_matrix::SceneMatrix;
pub(crate) const NEWSPAPER_MODEL: i32 = 0x1c2;
pub(crate) const NEWSPAPER_RECORD: &str = "NEWSPAPR.MOD";
const FRAME_COUNT: u16 = 210;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ControllerRoute {
    Keyboard { player: usize },
    Gamepad { device: usize },
    Suppressed,
}
/// Source 46F040/44 assignments and22BD0 routing mode, captured at each poll.
/// This is intentionally supplied by the shared input owner, not copied here.
pub(crate) fn controller_route(
    assignments: &[u32],
    slot: usize,
    in_gameplay: bool,
) -> Result<ControllerRoute, String> {
    let assignment = *assignments
        .get(slot)
        .ok_or("newspaper controller slot outside active assignment list")?;
    let index = (assignment as i32 >> 1) as usize;
    if !in_gameplay
        && index == 1
        && assignments.get(1) == Some(&2)
        && assignments.first() == Some(&0)
    {
        return Ok(ControllerRoute::Suppressed);
    }
    Ok(if assignment & 1 == 0 {
        ControllerRoute::Keyboard { player: index }
    } else {
        ControllerRoute::Gamepad { device: index }
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MusicPolicy {
    pub source_mode_high_byte: u8,
    pub enabled: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TrackPlayback {
    /// 442D80 returns milliseconds, or ffffffff when querying fails.
    pub length_millis: Option<u32>,
    pub start_timestamp: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MusicStatus {
    Disabled,
    Starting { attempt: u8 },
    RetryWait { failed_attempt: u8 },
    Playing(TrackPlayback),
    Unavailable,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Initialize,
    Music,
    Present,
    Finished(NewspaperOutcome),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Newspaper {
    phase: Phase,
    music: MusicStatus,
    frame: u16,
}
/// The matrix is CAMERA SPACE:401A90 resets identity, not Prison's authored
/// camera. Host must use a dedicated identity source view, with the real view
/// projection and texture/model geometry; never compose C11 camera again.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NewspaperFrame {
    pub ordinal: u16,
    pub model: i32,
    pub spin: u32,
    pub translation_fixed: [i32; 3],
    pub camera_space: SceneMatrix,
    /// Source447A10 runs first, then446EB0 black[0,0,320,256]. That helper
    /// adds2 to the lower edge. Render it before the newspaper, not over it.
    pub black_backdrop_source_extent: [u16; 2],
    pub black_backdrop_raster_bottom: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    ReadyToPresent,
    WaitingForMusic,
    Presented { ordinal: u16 },
    Finished(NewspaperOutcome),
}
/// All methods are required. Unsupported backend features return an error;
/// they cannot implicitly acknowledge a newspaper frame or skip its timeline.
pub(crate) trait NewspaperServices {
    /// Select track24, clear the shared playing flag, and disable looping
    /// (952398/9523B4/C52408). This is an intent, not a PCM fallback.
    fn select_music(&mut self, track: u8, looping: bool) -> Result<(), String>;
    /// Actual442930 start attempt for track24. Success includes source442D80
    /// length query,453AB0 timestamp and9523A0 elapsed reset, not an assumed
    /// music-complete flag.
    fn try_start_music(&mut self, track: u8) -> Result<Option<TrackPlayback>, String>;
    /// Nonblocking host timer for source442900(500). False retains the wait;
    /// true acknowledges the FULL500ms. No renderer-frame timing substitute.
    fn retry_wait_elapsed(&mut self, millis: u32) -> Result<bool, String>;
    /// Required order:447A10 background; black backdrop; actual model1C2 with
    /// frame.camera_space;25880(1) present (including shared fade if active).
    fn present(&mut self, frame: &NewspaperFrame) -> Result<(), String>;
    /// Shared current assignment and mode owners; polled AFTER presentation.
    fn controller_assignments(&mut self) -> Result<(Vec<u32>, bool), String>;
    /// Native input adapter maps to22BE0/22D70 raw words. Held keys are valid:
    /// 44CC20 uses raw masks, not controller22F30 edge-only skip semantics.
    fn poll_controller(&mut self, route: ControllerRoute) -> Result<u32, String>;
}
impl Newspaper {
    pub(crate) fn begin(policy: MusicPolicy) -> Self {
        let enabled = policy.source_mode_high_byte > 2 && policy.enabled;
        Self {
            phase: Phase::Initialize,
            music: if enabled {
                MusicStatus::Starting { attempt: 1 }
            } else {
                MusicStatus::Disabled
            },
            frame: 0,
        }
    }
    pub(crate) fn music(&self) -> MusicStatus {
        self.music
    }
    pub(crate) fn outcome(&self) -> Option<NewspaperOutcome> {
        if let Phase::Finished(o) = self.phase {
            Some(o)
        } else {
            None
        }
    }
    pub(crate) fn next_frame(&self, exe: &[u8]) -> Result<NewspaperFrame, String> {
        if self.phase != Phase::Present {
            return Err("newspaper is not ready to present a frame".into());
        }
        frame(exe, self.frame)
    }
    /// One source presentation iteration, or one asynchronous music action.
    /// Progress commits after render/input services succeed; callers must not
    /// advance this independently in another timer or simulation owner.
    pub(crate) fn advance(
        &mut self,
        exe: &[u8],
        services: &mut impl NewspaperServices,
    ) -> Result<Step, String> {
        match self.phase {
            Phase::Initialize => {
                services.select_music(24, false)?;
                self.phase = if matches!(self.music, MusicStatus::Starting { .. }) {
                    Phase::Music
                } else {
                    Phase::Present
                };
                return Ok(if self.phase == Phase::Present {
                    Step::ReadyToPresent
                } else {
                    Step::WaitingForMusic
                });
            }
            Phase::Finished(o) => return Ok(Step::Finished(o)),
            Phase::Music => {
                match self.music {
                    MusicStatus::Starting { attempt } => match services.try_start_music(24)? {
                        Some(playback) => {
                            self.music = MusicStatus::Playing(playback);
                            self.phase = Phase::Present;
                        }
                        None => {
                            self.music = MusicStatus::RetryWait {
                                failed_attempt: attempt,
                            }
                        }
                    },
                    MusicStatus::RetryWait { failed_attempt } => {
                        if services.retry_wait_elapsed(500)? {
                            if failed_attempt >= 12 {
                                self.music = MusicStatus::Unavailable;
                                self.phase = Phase::Present;
                            } else {
                                self.music = MusicStatus::Starting {
                                    attempt: failed_attempt + 1,
                                };
                            }
                        }
                    }
                    _ => return Err("newspaper music phase has no pending music action".into()),
                }
                return Ok(if self.phase == Phase::Present {
                    Step::ReadyToPresent
                } else {
                    Step::WaitingForMusic
                });
            }
            Phase::Present => {}
        }
        let snapshot = self.next_frame(exe)?;
        services.present(&snapshot)?;
        let (assignments, in_gameplay) = services.controller_assignments()?;
        for slot in 0..assignments.len() {
            let route = controller_route(&assignments, slot, in_gameplay)?;
            let buttons = if route == ControllerRoute::Suppressed {
                0
            } else {
                services.poll_controller(route)?
            };
            // Cancel precedes confirm within a controller. Across controllers,
            // the first matching slot returns immediately, exactly as ASM.
            let outcome = if buttons & 0x1000 != 0 {
                Some(NewspaperOutcome::Cancel)
            } else if buttons & 0x20 != 0 {
                Some(NewspaperOutcome::Continue)
            } else {
                None
            };
            if let Some(o) = outcome {
                self.phase = Phase::Finished(o);
                return Ok(Step::Finished(o));
            }
        }
        self.frame += 1;
        if self.frame == FRAME_COUNT {
            self.phase = Phase::Finished(NewspaperOutcome::Continue);
            Ok(Step::Finished(NewspaperOutcome::Continue))
        } else {
            Ok(Step::Presented {
                ordinal: snapshot.ordinal,
            })
        }
    }
}
/// Closed form of44CCAE..44CCDC's sum and deceleration, not arbitrary easing.
fn frame(exe: &[u8], ordinal: u16) -> Result<NewspaperFrame, String> {
    if ordinal >= FRAME_COUNT {
        return Err("newspaper frame beyond source endpoint".into());
    }
    let n = u32::from(ordinal + 1).min(120);
    let n = i64::from(n);
    let spin = (456960 - 7680 * n + 32 * n * (n + 1)) as u32;
    let z = ((spin & 0xfffffe00) + 0x11000) << 7;
    let translation_fixed = [0, 0, z as i32];
    let mut matrix = SceneMatrix::identity();
    matrix.translate(translation_fixed);
    matrix.rotate_x(exe, 0x8000).map_err(str::to_owned)?;
    matrix.rotate_z(exe, spin as i32).map_err(str::to_owned)?;
    Ok(NewspaperFrame {
        ordinal,
        model: NEWSPAPER_MODEL,
        spin,
        translation_fixed,
        camera_space: matrix,
        black_backdrop_source_extent: [320, 256],
        black_backdrop_raster_bottom: 258,
    })
}


#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Snapshot {
    phase: String,
    next_ordinal: u16,
    unavailable_music: bool,
}
impl Newspaper {
    pub(crate) fn semantic_snapshot(&self) -> Result<Snapshot, String> {
        let Self{phase,music,frame}=self;
        let unavailable_music = match music {
            MusicStatus::Disabled => false,
            MusicStatus::Unavailable => true,
            _ => {
                return Err("live CD transport needs a semantic transport checkpoint owner".into());
            }
        };
        let phase = match phase {
            Phase::Initialize => "initialize",
            Phase::Present => "present",
            Phase::Finished(NewspaperOutcome::Continue) => "continue",
            Phase::Finished(NewspaperOutcome::Cancel) => "cancel",
            Phase::Music => {
                return Err("pending CD timer cannot be snapshotted as a frame count".into());
            }
        };
        Ok(Snapshot {
            phase: phase.into(),
            next_ordinal: *frame,
            unavailable_music,
        })
    }
    pub(crate) fn restore_semantic(s: &Snapshot) -> Result<Self, String> {
        let phase = match s.phase.as_str() {
            "initialize" if s.next_ordinal == 0 && !s.unavailable_music => Phase::Initialize,
            "present" if s.next_ordinal < FRAME_COUNT => Phase::Present,
            "continue" if s.next_ordinal <= FRAME_COUNT => {
                Phase::Finished(NewspaperOutcome::Continue)
            }
            "cancel" if s.next_ordinal < FRAME_COUNT => Phase::Finished(NewspaperOutcome::Cancel),
            _ => return Err("invalid newspaper semantic phase/ordinal".into()),
        };
        Ok(Self {
            phase,
            music: if s.unavailable_music {
                MusicStatus::Unavailable
            } else {
                MusicStatus::Disabled
            },
            frame: s.next_ordinal,
        })
    }
    pub(crate) fn last_presented_frame(
        &self,
        exe: &[u8],
    ) -> Result<Option<NewspaperFrame>, String> {
        let ordinal = match self.phase {
            Phase::Initialize | Phase::Music => None,
            Phase::Present => self.frame.checked_sub(1),
            Phase::Finished(_) if self.frame == FRAME_COUNT => Some(FRAME_COUNT - 1),
            Phase::Finished(_) => Some(self.frame),
        };
        ordinal.map(|n| frame(exe, n)).transpose()
    }
}


