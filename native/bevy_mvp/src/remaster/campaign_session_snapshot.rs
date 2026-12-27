//!Actual CampaignSession snapshot association. Shared canonical pools/clock owner
//!are restored once; last accepted pre-late presentation is retained separately.
use crate::{
    campaign_scene_assets::{CampaignScene, CampaignSceneResources},
    campaign_scene_runtime::{CampaignPublishedSnapshot, CampaignSession, RenderContext},
    campaign_scene_snapshot::{
        AdmissionContext, DrawCopyContext, DrawCopyReceipt, Snapshot as SceneSnapshot,
    },
    campaign_scene_state::CampaignSceneState,
    cinematic_playback_order::{CampaignPlayback, PlaybackStatus},
    cinematic_session_snapshot::{CanonicalOwnerReceipt, PresentedPools},
    cinematic_track::CameraSample,
    finale_flow::SceneOutcome,
    game::{world_effects::WorldEffects, world_items::WorldItems},
    intro_c1_actor_assets::IntroActorAssets,
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
enum Clock {
    Running,
    Finished { skipped: bool },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Camera {
    position: [i32; 3],
    yaw: i16,
    pitch: i16,
}
impl Camera {
    fn of(c: CameraSample) -> Self {
        let CameraSample {
            position,
            yaw,
            pitch,
        } = c;
        Self {
            position,
            yaw,
            pitch,
        }
    }
    fn source(self) -> CameraSample {
        CameraSample {
            position: self.position,
            yaw: self.yaw,
            pitch: self.pitch,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Context {
    stage_progress: i32,
    matrix_mode: i32,
    player0_xz: [i32; 2],
}
impl Context {
    fn of(c: RenderContext) -> Self {
        let RenderContext {
            stage_progress,
            matrix_mode,
            player0_xz,
        } = c;
        Self {
            stage_progress,
            matrix_mode,
            player0_xz,
        }
    }
    fn source(self) -> RenderContext {
        RenderContext {
            stage_progress: self.stage_progress,
            matrix_mode: self.matrix_mode,
            player0_xz: self.player0_xz,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Presented {
    timeline_tick: usize,
    draw_frame: usize,
    camera: Camera,
    scene: SceneSnapshot,
    pools: PresentedPools,
    draw_copy: DrawCopyReceipt,
    context: Context,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SessionSnapshot {
    version: u32,
    next_tick: usize,
    clock: Clock,
    scene: SceneSnapshot,
    #[serde(deserialize_with = "required_option")]
    presented: Option<Presented>,
    canonical: CanonicalOwnerReceipt,
}
fn required_option<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
fn association(
    assets: &CampaignSceneResources,
    next_tick: usize,
    status: PlaybackStatus,
) -> Result<Option<u16>, String> {
    //Use the actual generic clock validator; never copy its endpoint rules.
    CampaignPlayback::restore_semantic(assets.scene, next_tick, status)?;
    if next_tick == 0 {
        Ok(None)
    } else {
        Ok(Some(u16::try_from(next_tick).map_err(
            |_| "campaign checkpoint frame exceeds source word",
        )?))
    }
}
fn camera(assets: &CampaignSceneResources, tick: usize) -> Result<CameraSample, String> {
    let name = match assets.scene {
        CampaignScene::Introduction => crate::intro_c1_descriptor::CAMERA_TRACK,
        CampaignScene::Transition(kind) => {
            crate::interstage_descriptors::INTERSTAGE
                .iter()
                .find(|d| d.scene == kind)
                .ok_or("campaign descriptor missing")?
                .tracks[0]
        }
    };
    let mut c = assets
        .resources
        .tracks
        .get(name)
        .ok_or("campaign camera missing")?
        .camera(tick, assets.camera_limit)?;
    match assets.scene {
        CampaignScene::Introduction => c.pitch = c.pitch.wrapping_sub(0x400),
        CampaignScene::Transition(crate::interstage_timeline::InterstageScene::CityChase) => {
            c.position[1] >>= 1
        }
        CampaignScene::Transition(crate::interstage_timeline::InterstageScene::NavalEscape) => {
            c.position[1] = c.position[1].min(-0xd00000)
        }
        CampaignScene::Transition(crate::interstage_timeline::InterstageScene::WingDeparture) => {
            c.pitch = c.pitch.wrapping_sub(0x800)
        }
        CampaignScene::Transition(
            crate::interstage_timeline::InterstageScene::IslandArrival
            | crate::interstage_timeline::InterstageScene::WingCrash,
        ) => {}
    }
    Ok(c)
}
impl SessionSnapshot {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn capture(
        session: &CampaignSession,
        exe: &[u8],
        assets: &CampaignSceneResources,
        actors: Option<&IntroActorAssets>,
        active_intro_kinds: &[u8],
        items: &WorldItems,
        effects: &WorldEffects,
        rng: u32,
    ) -> Result<Self, String> {
        let CampaignSession {
            scene,
            playback,
            last_published,
        } = session;
        let (kind, next_tick, status) = playback.checkpoint_fields();
        if kind != assets.scene || scene.scene != kind {
            return Err("campaign checkpoint clock/scene/assets mismatch".into());
        }
        let completed = association(assets, next_tick, status)?;
        let clock = match status {
            PlaybackStatus::Running => Clock::Running,
            PlaybackStatus::Finished(o) => Clock::Finished {
                skipped: o == SceneOutcome::Skipped,
            },
            PlaybackStatus::Failed => {
                return Err("partial failed campaign frame cannot be checkpointed".into());
            }
        };
        let c = AdmissionContext {
            executable: exe,
            completed_draw_frame: completed,
            active_intro_kinds,
            intro_assets: actors,
        };
        let current = SceneSnapshot::capture(scene, assets, &c)?;
        let presented = match (last_published, completed) {
            (None, None) => None,
            (Some(p), Some(frame)) => {
                let CampaignPublishedSnapshot {
                    timeline_tick,
                    draw_frame,
                    camera: cam,
                    scene: state,
                    pools,
                    draw_rows,
                    context,
                } = p;
                if *draw_frame != usize::from(frame)
                    || timeline_tick.checked_add(1) != Some(*draw_frame)
                    || *timeline_tick >= assets.duration
                {
                    return Err("campaign published/clock boundary mismatch".into());
                }
                if *cam != camera(assets, *timeline_tick)? {
                    return Err(
                        "campaign published camera differs from source track/timeline".into(),
                    );
                }
                let saved = SceneSnapshot::capture(state, assets, &c)?;
                //Late source effect/item passes cannot alter canonical static/actor state.
                if saved != current {
                    return Err(
                        "campaign presented scene differs from current post-late scene owner"
                            .into(),
                    );
                }
                if let Some(a) = state.intro_actors.as_ref() {
                    let p = a.players.first().ok_or("C1 published player missing")?;
                    if context.player0_xz != [p.position[0], p.position[2]] {
                        return Err(
                            "campaign published player context differs from canonical intro owner"
                                .into(),
                        );
                    }
                }
                let draw = DrawCopyContext {
                    exe,
                    camera: *cam,
                    matrix_mode: context.matrix_mode,
                    player0_xz: context.player0_xz,
                };
                Some(Presented {
                    timeline_tick: *timeline_tick,
                    draw_frame: *draw_frame,
                    camera: Camera::of(*cam),
                    scene: saved,
                    pools: PresentedPools::capture(pools)?,
                    draw_copy: DrawCopyReceipt::capture(assets, state, &c, &draw, draw_rows)?,
                    context: Context::of(*context),
                })
            }
            _ => return Err("campaign accepted publication absent or invented".into()),
        };
        Ok(Self {
            version: 1,
            next_tick,
            clock,
            scene: current,
            presented,
            canonical: CanonicalOwnerReceipt::capture(items, effects, rng)?,
        })
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare(
        &self,
        exe: &[u8],
        assets: &CampaignSceneResources,
        actors: Option<&IntroActorAssets>,
        active_intro_kinds: &[u8],
        items: &WorldItems,
        effects: &WorldEffects,
        rng: u32,
    ) -> Result<CampaignSession, String> {
        if self.version != 1 {
            return Err("unsupported campaign session snapshot version".into());
        }
        let status = match self.clock {
            Clock::Running => PlaybackStatus::Running,
            Clock::Finished { skipped } => PlaybackStatus::Finished(if skipped {
                SceneOutcome::Skipped
            } else {
                SceneOutcome::TimedOut
            }),
        };
        let completed = association(assets, self.next_tick, status)?;
        let c = AdmissionContext {
            executable: exe,
            completed_draw_frame: completed,
            active_intro_kinds,
            intro_assets: actors,
        };
        //Existing whole-world staged restore provides actual current pools/RNG.
        self.canonical.verify(items, effects, rng)?;
        let state = self.scene.prepare(assets, &c)?;
        let last_published = match (&self.presented, completed) {
            (None, None) => None,
            (Some(p), Some(frame)) => {
                if p.draw_frame != usize::from(frame)
                    || p.timeline_tick.checked_add(1) != Some(p.draw_frame)
                    || p.timeline_tick >= assets.duration
                    || p.scene != self.scene
                {
                    return Err("campaign saved publication/clock/current-state mismatch".into());
                }
                let cam = p.camera.source();
                if cam != camera(assets, p.timeline_tick)? {
                    return Err("saved campaign camera differs from authored source track".into());
                }
                let presented_state = p.scene.prepare(assets, &c)?;
                if let Some(a) = presented_state.intro_actors.as_ref() {
                    let actor = a.players.first().ok_or("C1 saved player missing")?;
                    if p.context.player0_xz != [actor.position[0], actor.position[2]] {
                        return Err("saved C1 player context differs from source owner".into());
                    }
                }
                let draw = DrawCopyContext {
                    exe,
                    camera: cam,
                    matrix_mode: p.context.matrix_mode,
                    player0_xz: p.context.player0_xz,
                };
                let draw_rows = p.draw_copy.prepare(assets, &presented_state, &c, &draw)?;
                Some(CampaignPublishedSnapshot {
                    timeline_tick: p.timeline_tick,
                    draw_frame: p.draw_frame,
                    camera: cam,
                    scene: presented_state,
                    pools: p.pools.prepare()?,
                    draw_rows,
                    context: p.context.source(),
                })
            }
            _ => return Err("campaign saved publication absent/invented".into()),
        };
        Ok(CampaignSession {
            scene: state,
            playback: CampaignPlayback::restore_semantic(assets.scene, self.next_tick, status)?,
            last_published,
        })
    }
}

///Disposable semantic session plus cached CPU publication. Outer native-view
///admission still owns GPU capacity/leases and the final atomic handoff.
pub(crate) struct PreparedSession {
    pub session: CampaignSession,
    pub publication: Option<(
        crate::cinematic_frame_assembler::PreparedCinematicFrame,
        crate::cinematic_pool_draws::PreparedPoolDraws,
        crate::cinematic_actor_composition::ResolvedIntroActors,
    )>,
}
impl SessionSnapshot {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare_with_view(
        &self,
        exe: &[u8],
        assets: &CampaignSceneResources,
        actors: Option<&IntroActorAssets>,
        active_intro_kinds: &[u8],
        items: &WorldItems,
        effects: &WorldEffects,
        rng: u32,
        offsets: &crate::cinematic_render_offsets::RenderOffsets,
        settings: &crate::cinematic_frame_assembler::ViewSettings,
    ) -> Result<PreparedSession, String> {
        let session = self.prepare(exe, assets, actors, active_intro_kinds, items, effects, rng)?;
        let publication = session
            .last_published
            .as_ref()
            .map(|saved| {
                crate::campaign_scene_runtime::prepare_publication(
                    exe, assets, actors, saved, offsets, settings,
                )
            })
            .transpose()?;
        Ok(PreparedSession {
            session,
            publication,
        })
    }
}

impl SessionSnapshot {
    pub(crate) fn source_context(
        &self,
    ) -> Result<
        (
            CampaignScene,
            crate::campaign_scene_assets::ScenePlayerKinds,
        ),
        String,
    > {
        if self.version != 1 {
            return Err("unsupported campaign session snapshot version".into());
        }
        self.scene.source_context()
    }
}
