//!Versioned semantic campaign scene DTO. No clock/pool/RNG/handle copies.
use crate::{
    campaign_scene_assets::{CampaignScene, CampaignSceneResources},
    campaign_scene_state::CampaignSceneState,
    cinematic_island_world::CinematicShake,
    cinematic_row_snapshot::Row,
    interstage_timeline::InterstageScene,
    intro_c1_actor_assets::IntroActorAssets,
    intro_c1_actors::IntroActors,
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    Introduction,
    CityChase,
    NavalEscape,
    WingDeparture,
    IslandArrival,
    WingCrash,
}
impl Kind {
    fn of(scene: CampaignScene) -> Self {
        match scene {
            CampaignScene::Introduction => Self::Introduction,
            CampaignScene::Transition(s) => match s {
                InterstageScene::CityChase => Self::CityChase,
                InterstageScene::NavalEscape => Self::NavalEscape,
                InterstageScene::WingDeparture => Self::WingDeparture,
                InterstageScene::IslandArrival => Self::IslandArrival,
                InterstageScene::WingCrash => Self::WingCrash,
            },
        }
    }
    fn scene(self) -> CampaignScene {
        match self {
            Self::Introduction => CampaignScene::Introduction,
            Self::CityChase => CampaignScene::Transition(InterstageScene::CityChase),
            Self::NavalEscape => CampaignScene::Transition(InterstageScene::NavalEscape),
            Self::WingDeparture => CampaignScene::Transition(InterstageScene::WingDeparture),
            Self::IslandArrival => CampaignScene::Transition(InterstageScene::IslandArrival),
            Self::WingCrash => CampaignScene::Transition(InterstageScene::WingCrash),
        }
    }
}
///Derived from the shared host's accepted phase/clock and source player owners.
///Never deserialized from the same untrusted state DTO or advanced here.
pub(crate) struct AdmissionContext<'a> {
    pub executable: &'a [u8],
    pub completed_draw_frame: Option<u16>,
    pub active_intro_kinds: &'a [u8],
    pub intro_assets: Option<&'a IntroActorAssets>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Snapshot {
    version: u32,
    kind: Kind,
    source_stage_index: i32,
    source_player_kinds: [i16; 2],
    executable_digest: [u8; 32],
    resource_digest: [u8; 32],
    #[serde(deserialize_with = "required_option")]
    intro_digest: Option<[u8; 32]>,
    rows: Vec<Row>,
    count: usize,
    shake: [i32; 2],
    event_cooldown: i32,
    #[serde(deserialize_with = "required_option")]
    intro_actors: Option<IntroActors>,
}
fn required_option<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
fn boundary(
    state: &CampaignSceneState,
    assets: &CampaignSceneResources,
    c: &AdmissionContext<'_>,
) -> Result<(), String> {
    state.validate(assets)?;
    if c.completed_draw_frame
        .is_some_and(|f| f == 0 || usize::from(f) > assets.duration)
    {
        return Err("campaign saved frame association outside prepared source duration".into());
    }
    let initial = match state.scene {
        CampaignScene::Introduction => 66,
        CampaignScene::Transition(s) => match s {
            InterstageScene::CityChase => 26,
            InterstageScene::NavalEscape => 0,
            InterstageScene::WingDeparture => 17,
            InterstageScene::IslandArrival | InterstageScene::WingCrash => 1,
        },
    };
    let active = match state.scene {
        CampaignScene::Introduction => 65,
        CampaignScene::Transition(s) => match s {
            InterstageScene::CityChase => 33,
            InterstageScene::NavalEscape => 4,
            InterstageScene::WingDeparture => 17,
            InterstageScene::IslandArrival => 6,
            InterstageScene::WingCrash => 4,
        },
    };
    if state.count
        != if c.completed_draw_frame.is_some() {
            active
        } else {
            initial
        }
    {
        return Err("campaign saved active rows differ from accepted frame boundary".into());
    }
    match (state.scene, state.intro_actors.as_ref(), c.intro_assets) {
        (CampaignScene::Introduction, Some(a), Some(bank)) => {
            if c.active_intro_kinds
                .iter()
                .enumerate()
                .any(|(i, k)| assets.players.slots().get(i).copied() != Some(i16::from(*k)))
            {
                return Err("C1 active actors differ from prepared texture source context".into());
            }
            a.validate_snapshot(bank, c.completed_draw_frame, c.active_intro_kinds)?;
        }
        (CampaignScene::Transition(_), None, None) if c.active_intro_kinds.is_empty() => {}
        _ => return Err("campaign snapshot actor assets/context do not match scene".into()),
    }
    Ok(())
}
impl Snapshot {
    pub(crate) fn capture(
        state: &CampaignSceneState,
        assets: &CampaignSceneResources,
        c: &AdmissionContext<'_>,
    ) -> Result<Self, String> {
        boundary(state, assets, c)?;
        let (scene, rows, count, shake, event_cooldown, intro) = state.checkpoint_fields();
        let CinematicShake {
            horizontal,
            secondary,
        } = shake;
        Ok(Self {
            version: 1,
            executable_digest: *blake3::hash(c.executable).as_bytes(),
            resource_digest: crate::campaign_scene_asset_digest::digest(assets)?,
            intro_digest: c.intro_assets.map(IntroActorAssets::checkpoint_digest),
            kind: Kind::of(scene),
            source_stage_index: assets.source_stage_index,
            source_player_kinds: assets.players.slots(),
            rows: rows.iter().map(Row::of).collect(),
            count,
            shake: [horizontal, secondary],
            event_cooldown,
            intro_actors: intro.cloned(),
        })
    }
    ///Complete disposable domain admission. No source reload, RNG draw, actor
    ///decode, timeline or draw-copy prepass executes while restoring this DTO.
    pub(crate) fn prepare(
        &self,
        assets: &CampaignSceneResources,
        c: &AdmissionContext<'_>,
    ) -> Result<CampaignSceneState, String> {
        if self.version != 1
            || self.kind.scene() != assets.scene
            || self.source_stage_index != assets.source_stage_index
            || self.source_player_kinds != assets.players.slots()
        {
            return Err("campaign scene snapshot version/source receipt mismatch".into());
        }
        if self.executable_digest != *blake3::hash(c.executable).as_bytes()
            || self.resource_digest != crate::campaign_scene_asset_digest::digest(assets)?
            || self.intro_digest != c.intro_assets.map(IntroActorAssets::checkpoint_digest)
        {
            return Err("campaign immutable prepared content differs from snapshot".into());
        }
        let state = CampaignSceneState::restore_semantic(
            assets,
            self.rows.iter().map(Row::source).collect(),
            self.count,
            CinematicShake {
                horizontal: self.shake[0],
                secondary: self.shake[1],
            },
            self.event_cooldown,
            self.intro_actors.clone(),
        )?;
        boundary(&state, assets, c)?;
        Ok(state)
    }
}
///Prepared from the outer host's accepted published camera/context. These are
///input facts for read-only row admission, not a second state/clock owner.
pub(crate) struct DrawCopyContext<'a> {
    pub exe: &'a [u8],
    pub camera: crate::cinematic_track::CameraSample,
    pub matrix_mode: i32,
    pub player0_xz: [i32; 2],
}
///Last accepted render-copy rows. This is a receipt for an already consumed
///source draw boundary, not another simulation clock or canonical owner.
///Outer host stores it beside its one shared clock/publication receipt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DrawCopyReceipt {
    version: u32,
    kind: Kind,
    source_stage_index: i32,
    source_player_kinds: [i16; 2],
    draw_frame: u16,
    executable_digest: [u8; 32],
    resource_digest: [u8; 32],
    rows: Vec<Row>,
}
impl DrawCopyReceipt {
    pub(crate) fn capture(
        assets: &CampaignSceneResources,
        state: &CampaignSceneState,
        c: &AdmissionContext<'_>,
        draw: &DrawCopyContext<'_>,
        copy: &[fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject],
    ) -> Result<Self, String> {
        boundary(state, assets, c)?;
        if c.executable != draw.exe {
            return Err("draw-copy executable context differs from scene admission".into());
        }
        let frame = c
            .completed_draw_frame
            .ok_or("draw copy requires completed shared frame")?;
        crate::campaign_scene_draw_copy::validate_draw_copy(
            draw.exe,
            crate::cinematic_render_resources::SceneRenderResources::from_campaign(assets),
            &state.rows,
            state.count,
            i32::from(frame),
            draw.camera,
            draw.matrix_mode,
            draw.player0_xz,
            copy,
        )?;
        Ok(Self {
            version: 1,
            executable_digest: *blake3::hash(draw.exe).as_bytes(),
            resource_digest: crate::campaign_scene_asset_digest::digest(assets)?,
            kind: Kind::of(assets.scene),
            source_stage_index: assets.source_stage_index,
            source_player_kinds: assets.players.slots(),
            draw_frame: frame,
            rows: copy.iter().map(Row::of).collect(),
        })
    }
    ///Returns the actual retained copy; deliberately never calls prepare_draw_copy
    ///or consumes its first-C1-frame4 RNG words a second time after restart.
    pub(crate) fn prepare(
        &self,
        assets: &CampaignSceneResources,
        state: &CampaignSceneState,
        c: &AdmissionContext<'_>,
        draw: &DrawCopyContext<'_>,
    ) -> Result<Vec<fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject>, String>
    {
        boundary(state, assets, c)?;
        if self.version != 1
            || self.kind.scene() != assets.scene
            || self.source_stage_index != assets.source_stage_index
            || self.source_player_kinds != assets.players.slots()
            || Some(self.draw_frame) != c.completed_draw_frame
            || self.rows.len() != state.count
        {
            return Err("campaign draw-copy receipt does not match shared accepted frame".into());
        }
        if c.executable != draw.exe
            || self.executable_digest != *blake3::hash(c.executable).as_bytes()
            || self.resource_digest != crate::campaign_scene_asset_digest::digest(assets)?
        {
            return Err("campaign draw-copy immutable content mismatch".into());
        }
        let rows = self.rows.iter().map(Row::source).collect::<Vec<_>>();
        for row in &rows {
            if !(0..0x399).contains(&row.model_id) {
                return Err("campaign draw-copy model outside source table".into());
            }
        }
        crate::campaign_scene_draw_copy::validate_draw_copy(
            draw.exe,
            crate::cinematic_render_resources::SceneRenderResources::from_campaign(assets),
            &state.rows,
            state.count,
            i32::from(self.draw_frame),
            draw.camera,
            draw.matrix_mode,
            draw.player0_xz,
            &rows,
        )?;
        Ok(rows)
    }
}


impl Snapshot {
    ///Untrusted typed header for detached resource preparation only. Full
    ///content/clock/decoder/pool admission remains mandatory before publication.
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
            return Err("unsupported campaign scene snapshot version".into());
        }
        let scene = self.kind.scene();
        let index = match scene {
            CampaignScene::Introduction => crate::intro_c1_descriptor::SOURCE_STAGE_INDEX,
            CampaignScene::Transition(kind) => i32::from(
                crate::interstage_descriptors::INTERSTAGE
                    .iter()
                    .find(|d| d.scene == kind)
                    .ok_or("campaign descriptor missing")?
                    .stage_index,
            ),
        };
        if index != self.source_stage_index {
            return Err("campaign snapshot source stage header mismatch".into());
        }
        Ok((
            scene,
            crate::campaign_scene_assets::ScenePlayerKinds::new(self.source_player_kinds)?,
        ))
    }
}
