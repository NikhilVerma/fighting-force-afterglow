//! One source snapshot for model and environment presentation, no private clock.
use crate::{
    camera_heading::CameraPose,
    cinematic_assets::{Cinematic, NativeCinematicAssets},
    cinematic_environment::EnvironmentFrame,
    cinematic_frame_composition::{self, ProjectionPolicy, ResolvedFrame, SceneObject},
    cinematic_render_policy::{self, Inputs, Policy, Scene, Shade},
    cinematic_viewport::{self, OutputSize, ProjectionConstants},
    prison_timeline::{self, CinematicObject},
};
use fighting_force_pc_core::{
    pc_model_vertices_mode1::ModelColorMode, pc_scene_matrix::SceneMatrix,
};
///Island rows must be the actual canonical scene AFTER island_timeline::advance.
///Prison uses its existing pure timeline with the actual initialized MPD row.
pub(crate) enum CanonicalScene<'a> {
    Island(&'a [SceneObject]),
    Prison(CinematicObject),
}
pub(crate) struct ViewSettings {
    pub output: OutputSize,
    pub constants: ProjectionConstants,
    pub center_shift: f32,
    pub fog: Inputs,
    pub prior_shade: Shade,
}
pub(crate) struct PreparedCinematicFrame {
    pub pose: CameraPose,
    pub environment: EnvironmentFrame,
    pub models: ResolvedFrame,
    ///Renderer must separately apply actual hardware fog, not substitute RGB.
    pub render_policy: Policy,
}
///tick is the timeline tick, draw_frame is the already-incremented441720 clock.
///No world mutation, RNG, gameplay simulation or render publication.
pub(crate) fn prepare(
    exe: &[u8],
    assets: &NativeCinematicAssets,
    tick: usize,
    draw_frame: i32,
    scene: CanonicalScene<'_>,
    initial_light: u32,
    settings: &ViewSettings,
) -> Result<PreparedCinematicFrame, String> {
    if tick >= assets.cinematic.duration() {
        return Err("cinematic frame past source endpoint".into());
    }
    if i32::try_from(tick).ok().and_then(|t| t.checked_add(1)) != Some(draw_frame) {
        return Err("cinematic timeline/draw frame violate441720 increment boundary".into());
    }
    let owned;
    let (camera, objects, _kind) = match (assets.cinematic, scene) {
        (Cinematic::Island, CanonicalScene::Island(objects)) => {
            let track = assets
                .tracks
                .get("C9_01.CCT")
                .ok_or("Island camera track missing")?;
            (track.camera(tick, 600)?, objects, Scene::Island)
        }
        (Cinematic::Prison, CanonicalScene::Prison(prison)) => {
            let snapshot = prison_timeline::frame(assets, tick, prison)?;
            owned = snapshot
                .objects
                .into_iter()
                .map(|o| SceneObject {
                    model: o.model,
                    pose: o.pose,
                })
                .collect::<Vec<_>>();
            (snapshot.camera, owned.as_slice(), Scene::Prison)
        }
        _ => return Err("canonical scene rows do not belong to prepared cinematic".into()),
    };
    let (policy, projection) =
        prepare_projection(assets.cinematic.index(), initial_light, settings)?;
    let models = cinematic_frame_composition::resolve(
        exe,
        assets,
        camera,
        objects,
        draw_frame,
        initial_light,
        &projection,
    )?;
    complete_frame(camera, draw_frame, models, policy, projection.viewport)
}

///Shared source44DD00/view preparation for original scene indices27..34.
///Caller resolves authored callback draws using this exact projection policy.
pub(crate) fn prepare_projection(
    source_stage_index: i32,
    initial_light: u32,
    settings: &ViewSettings,
) -> Result<(Policy, ProjectionPolicy), String> {
    let policy = cinematic_render_policy::for_campaign_index(
        source_stage_index,
        settings.fog,
        settings.prior_shade,
    )?;
    let viewport = cinematic_viewport::view(
        settings.output,
        settings.constants,
        SceneMatrix::identity().0,
        policy.far,
        initial_light as i32,
        settings.center_shift,
    )?;
    let projection = ProjectionPolicy {
        viewport,
        color_mode: if policy.software_depth_shading {
            ModelColorMode::DepthShaded
        } else {
            ModelColorMode::StageZero
        },
        hardware_fog: policy.hardware_fog,
        shade_start: policy.shade.start,
        shade_shift: policy.shade.shift as u8,
    };
    Ok((policy, projection))
}
///Pure snapshot assembly; no scene clock, RNG draw or canonical mutation.
pub(crate) fn complete_frame(
    camera: crate::cinematic_track::CameraSample,
    draw_frame: i32,
    models: ResolvedFrame,
    policy: Policy,
    viewport: fighting_force_pc_core::pc_model_vertices::ModelVertexView,
) -> Result<PreparedCinematicFrame, String> {
    if draw_frame < 1 {
        return Err("scene publication requires incremented positive draw frame".into());
    }
    compose_frame(camera,draw_frame as usize,models,policy,viewport)
}
///Read-only graphics preload, not a published source frame or a clock tick.
///Only the real source update may produce a positive authored draw frame.
pub(crate) fn preload_view(camera:crate::cinematic_track::CameraSample,policy:Policy,viewport:fighting_force_pc_core::pc_model_vertices::ModelVertexView)->Result<PreparedCinematicFrame,String>{
    compose_frame(camera,0,ResolvedFrame{draws:Vec::new(),light_after:viewport.light as u32},policy,viewport)
}
fn compose_frame(camera:crate::cinematic_track::CameraSample,draw_frame:usize,models:ResolvedFrame,policy:Policy,viewport:fighting_force_pc_core::pc_model_vertices::ModelVertexView)->Result<PreparedCinematicFrame,String>{
    let pose = CameraPose {
        offset: camera.position,
        yaw: camera.yaw,
        pitch: camera.pitch,
    };
    //Environment visibility follows incremented C5B560, e.g. Prison<=300.
    let environment = EnvironmentFrame {
        pose,
        tick: draw_frame,
        view: viewport,
        shade_start: policy.shade.start,
        shade_shift: policy.shade.shift as u8,
        optional_fog: policy.hardware_fog || policy.software_depth_shading,
        flat_color: match policy.requested_color {
            Some(cinematic_render_policy::FogColor::Source808090) => 0x00808090,
            _ => 0,
        },
        hardware_fog_color: if policy.hardware_fog {
            Some(
                match policy
                    .requested_color
                    .ok_or("hardware fog missing actual source color")?
                {
                    cinematic_render_policy::FogColor::Source808090 => 0x808090,
                    cinematic_render_policy::FogColor::Black => 0,
                },
            )
        } else {
            None
        },
    };
    Ok(PreparedCinematicFrame {
        pose,
        environment,
        models,
        render_policy: policy,
    })
}
