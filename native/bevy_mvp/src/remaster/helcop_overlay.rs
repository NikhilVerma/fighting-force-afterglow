//! Stage33 projected companion surfaces from the canonical 0044B310 scene rows.
use super::{RotatingSceneAttachment, WORLD_SCALE, rotating_scene_attachment};
use crate::{
    camera_heading::{CameraHeading, CameraPose},
    cinematic_viewport::{OutputSize, ProjectionConstants},
    impact_visual::encoded_billboards::{
        EncodedBillboardCamera,
        projected_polygon::{
            EncodedDiffuse, NativeReverseDepth, PolygonSurface, ProjectedPolygon, ProjectedVertex,
        },
        projected_polygon_render::ProjectedPolygonStream,
    },
    presentation::FollowCamera,
    scripted_object_runtime::SequenceObjects,
    stage_flow::StageRun,
};
use bevy::prelude::*;
use fighting_force_pc_core::{
    pc_character_texture_pages::Descriptor,
    pc_collision_math::sin,
    pc_projection::{ProjectedPoint, ProjectionViewport, project_point},
    pc_scene_matrix::SceneMatrix,
    pc_scene_static_initializer::SourceSceneObject,
};

pub(super) struct OverlayArt {
    pub(super) rgba: Vec<u8>,
    pub(super) descriptor: Descriptor,
}

#[derive(Resource)]
pub(super) struct OverlaySurface {
    pub(super) texture: Handle<Image>,
    pub(super) descriptor: Descriptor,
}

#[derive(Component)]
pub(super) struct OverlayView;

pub(super) fn release(world: &mut World) {
    world.remove_resource::<OverlaySurface>();
    let views: Vec<_> = world
        .query_filtered::<Entity, With<OverlayView>>()
        .iter(world)
        .collect();
    for entity in views {
        world
            .entity_mut(entity)
            .remove::<(OverlayView, ProjectedPolygonStream)>();
    }
}

/// Optional registration until source-camera/live-image checks pass.
pub(super) fn sync(
    comfort: Option<Res<crate::user_settings::ImpactComfort>>,
    camera_pose: Res<CameraHeading>,
    run: Res<StageRun>,
    surface: Option<Res<OverlaySurface>>,
    sequence: Option<Res<SequenceObjects>>,
    order: Option<Res<crate::game::scene_update_order::SceneUpdateOrder>>,
    slots: Query<&RotatingSceneAttachment>,
    cameras: Query<
        (
            Entity,
            &Camera,
            Has<OverlayView>,
            Has<ProjectedPolygonStream>,
        ),
        (With<FollowCamera>, With<EncodedBillboardCamera>),
    >,
    phase: Res<State<crate::game::GamePhase>>,
    mut commands: Commands,
) {
    let Ok((entity, camera, owned, occupied)) = cameras.single() else {
        return;
    };
    if occupied && !owned {
        return;
    }
    let running = matches!(
        phase.get(),
        crate::game::GamePhase::Playing | crate::game::GamePhase::Paused
    );
    let (Some(surface), Some(sequence), Some(size)) = (
        surface.filter(|_| running && camera.is_active),
        sequence,
        camera.physical_viewport_size(),
    ) else {
        commands
            .entity(entity)
            .remove::<(OverlayView, ProjectedPolygonStream)>();
        return;
    };
    let output = OutputSize {
        width: size.x as i32,
        height: size.y as i32,
    };
    let shift = comfort.as_deref().copied().unwrap_or_default().horizontal_offset(run.prop_effect_frames);
    let view = match crate::cinematic_viewport::view(
        output,
        ProjectionConstants::SUPPLIED_PC,
        [[0.0; 4]; 3],
        1.0,
        100,
        shift,
    ) {
        Ok(view) => view,
        Err(_) => {
            commands
                .entity(entity)
                .remove::<(OverlayView, ProjectedPolygonStream)>();
            return;
        }
    };
    let viewport = ProjectionViewport {
        scale_x: view.scale[0],
        scale_y: view.scale[1],
        center_x: view.center[0],
        center_y: view.center[1],
        right: view.bounds[0],
        bottom: view.bounds[1],
    };
    let clip_from_view = camera.clip_from_view();
    let mut slots: Vec<_> = slots.iter().map(|binding| binding.slot).collect();
    slots.sort_unstable();
    let mut rows = Vec::with_capacity(slots.len() * 2);
    let exe = sequence.executable_arc();
    for slot in slots {
        let Some(row) =
            super::scene_row_visual::owns_projection(&sequence, order.as_deref(), None, slot)
                .then(|| sequence.ordered_row(slot))
                .flatten()
                .filter(|row| rotating_scene_attachment(row.model_id).is_some())
        else {
            continue;
        };
        match packets(
            &exe,
            row,
            camera_pose.pose(),
            viewport,
            clip_from_view,
            &surface,
            (slot as u64) * 2,
        ) {
            Ok(Some(pair)) => rows.extend(pair),
            Ok(None) => {}
            Err(error) => {
                // Keep the established ordinary impact pass if any source
                // submission is outside the admitted projection contract.
                warn!("scene slot {slot} projected surfaces: {error}");
                commands
                    .entity(entity)
                    .remove::<(OverlayView, ProjectedPolygonStream)>();
                return;
            }
        }
    }
    if rows.is_empty() {
        commands
            .entity(entity)
            .remove::<(OverlayView, ProjectedPolygonStream)>();
    } else {
        commands.entity(entity).insert((
            OverlayView,
            ProjectedPolygonStream {
                rows,
                include_world_impacts: true,
            },
        ));
    }
}

fn packets(
    exe: &[u8],
    row: &SourceSceneObject,
    camera: CameraPose,
    viewport: ProjectionViewport,
    clip_from_view: Mat4,
    surface: &OverlaySurface,
    submission: u64,
) -> Result<Option<[ProjectedPolygon; 2]>, &'static str> {
    // 443990 prepares this matrix. 41F630 pushes and restores a separate
    // body pose, so the overlay does not inherit yaw/roll/pitch or rotor spin.
    let view = SceneMatrix::stage_object(
        exe,
        [camera.yaw, camera.pitch],
        camera.offset,
        [row.position.x, row.position.y, row.position.z],
        None,
    )?;
    let y = row.position.y >> 16;
    let half = (row.position.y.wrapping_neg() >> 16).wrapping_mul(8000) >> 16;
    let phase = i32::from(row.initializer.at_1c) >> 5;
    let offset = |angle: i32| {
        sin(exe, (angle & 0x7ff) as usize)
            .map(|word| word.wrapping_mul(half).wrapping_mul(16) >> 16)
    };
    let x = offset(phase + 0x200).map_err(|_| "scene surface cosine is unavailable")?;
    let z = offset(phase).map_err(|_| "scene surface sine is unavailable")?;
    let project = |point| project_point(view.0, point, viewport);
    let corners = [
        [x - half, y, z - half],
        [x + half, y, z - half],
        [x + half, y, z + half],
        [x - half, y, z + half],
    ];
    let first = project(corners[0]);
    if first.depth < 256 {
        return Ok(None);
    }
    let textured = [
        first,
        project(corners[1]),
        project(corners[2]),
        project(corners[3]),
    ];
    let [left, right, top, bottom] = surface.descriptor.bounds;
    let textured = build(
        textured,
        [[left, top], [right, top], [right, bottom], [left, bottom]],
        [[255, 255, 255, 0x32]; 4],
        PolygonSurface::Textured(surface.texture.clone()),
        viewport,
        clip_from_view,
        submission,
    )?;

    // 4023E0 changes the camera X translation, not the local X input.
    let mut left_view = view;
    left_view.0[0][3] -= half as f32;
    let flat_left = project_point(left_view.0, [x, y, z], viewport);
    left_view.0[0][3] += (half * 2) as f32;
    let flat_right = project_point(left_view.0, [x, y, z], viewport);
    left_view.0[0][3] -= half as f32;
    let apex = project_point(left_view.0, [0, -200, 0], viewport);
    let flat = build(
        [flat_left, flat_right, apex, apex],
        [[0.5; 2]; 4],
        [
            [0x7f, 0x7f, 0x7f, 0x14],
            [0x7f, 0x7f, 0x7f, 0x14],
            [255; 4],
            [255; 4],
        ],
        PolygonSurface::Solid,
        viewport,
        clip_from_view,
        submission + 1,
    )?;
    Ok(Some([textured, flat]))
}

fn build(
    points: [ProjectedPoint; 4],
    uv: [[f32; 2]; 4],
    rgba: [[u8; 4]; 4],
    surface: PolygonSurface,
    viewport: ProjectionViewport,
    clip_from_view: Mat4,
    submission: u64,
) -> Result<ProjectedPolygon, &'static str> {
    let vertex = |index: usize| -> Result<ProjectedVertex, &'static str> {
        let point = points[index];
        let distance = point.depth as f32 * WORLD_SCALE;
        Ok(ProjectedVertex {
            viewport_uv: Vec2::new(
                point.x as f32 / viewport.right,
                point.y as f32 / viewport.bottom,
            ),
            reverse_depth: NativeReverseDepth::from_view_distance(distance, clip_from_view)?,
            reciprocal_w: 1.0 / point.depth as f32,
            texture_uv: Vec2::from_array(uv[index]),
            diffuse: EncodedDiffuse::from_rgba8(rgba[index]),
        })
    };
    let fan = [vertex(0)?, vertex(1)?, vertex(2)?, vertex(3)?];
    let order_depth =
        points.into_iter().map(|point| point.depth).max().unwrap() as f32 * WORLD_SCALE;
    Ok(ProjectedPolygon {
        fan,
        surface,
        order_depth,
        submission,
    })
}


