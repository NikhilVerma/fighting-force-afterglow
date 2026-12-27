//! Opt-in polygon compositor. The producer supplies one resolved stream per view.
use super::projected_polygon::{
    EncodedDiffuse, NativeReverseDepth, PolygonSurface, ProjectedPolygon, ProjectedVertex,
    prepare_order,
};
use super::{Billboards, EncodedBillboardCamera, SourceBillboards};
use bevy::{
    asset::{embedded_asset, load_embedded_asset},
    core_pipeline::{
        Core3dSystems, core_3d::prepare_core_3d_depth_textures, schedule::Core3d,
    },
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        camera::ExtractedCamera,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        render_asset::RenderAssets,
        render_resource::{
            binding_types::{sampler, storage_buffer_read_only, texture_2d, texture_depth_2d},
            *,
        },
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        texture::{CachedTexture, FallbackImage, GpuImage, TextureCache},
        view::{ExtractedView, ViewDepthStencilTexture, ViewTarget},
    },
};
use std::ops::Range;

#[derive(Component, Clone, ExtractComponent)]
#[extract_app(RenderApp)]
pub(crate) struct ProjectedPolygonStream {
    pub(crate) rows: Vec<ProjectedPolygon>,
    pub(crate) include_world_impacts: bool,
}

/// Independent draw-only input. This component never owns the camera or the
/// helicopter stream. No producer may append to another producer's rows.
#[derive(Component, Clone, Default, ExtractComponent)]
#[extract_app(RenderApp)]
pub(crate) struct CountdownPolygonContribution {
    pub(crate) rows: Vec<ProjectedPolygon>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ContributionPhase { ExistingScene, Countdown, WorldImpacts }
// Explicit presentation policy pending original cross-producer tie-order proof:
// existing scene submissions, then countdown, then established world impacts.
const CONTRIBUTION_PHASES: [ContributionPhase; 3] = [
    ContributionPhase::ExistingScene, ContributionPhase::Countdown,
    ContributionPhase::WorldImpacts,
];

fn merge_contributions(
    scene: Option<&ProjectedPolygonStream>,
    countdown: Option<&CountdownPolygonContribution>,
) -> Result<(Vec<ProjectedPolygon>, bool), &'static str> {
    debug_assert_eq!(CONTRIBUTION_PHASES[0], ContributionPhase::ExistingScene);
    let mut rows = scene.map_or_else(Vec::new, |s| s.rows.clone());
    let active_countdown = countdown.filter(|c| !c.rows.is_empty());
    if let Some(countdown) = active_countdown {
        let mut next = rows.iter().map(|r| r.submission).max();
        for original in &countdown.rows {
            let submission = match next {
                None => 0,
                Some(prior) => prior.checked_add(1)
                    .ok_or("projected contribution submission overflow")?,
            };
            let mut row = original.clone();
            row.submission = submission;
            rows.push(row);
            next = Some(submission);
        }
    }
    // Activating polygon composition must not suppress ordinary impacts.
    let impacts = scene.is_some_and(|s| s.include_world_impacts)
        || active_countdown.is_some();
    Ok((rows, impacts))
}

pub(crate) struct ProjectedPolygonPlugin;

impl Plugin for ProjectedPolygonPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "encoded_polygon_composite.wgsl");
        app.add_plugins((ExtractComponentPlugin::<ProjectedPolygonStream>::default(),
            ExtractComponentPlugin::<CountdownPolygonContribution>::default()));
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app
                .add_systems(RenderStartup, init_pipeline)
                .add_systems(
                    Render,
                    (
                        prepare.after(prepare_core_3d_depth_textures),
                        retire,
                    )
                        .in_set(RenderSystems::PrepareResources),
                )
                .add_systems(Core3d, composite.in_set(Core3dSystems::EarlyPostProcess));
        }
    }
}

#[derive(Clone, Copy, ShaderType)]
struct GpuPolygonVertex {
    xy_depth_reciprocal_w: Vec4,
    texture_uv: Vec4,
    encoded_rgba: Vec4,
}

#[derive(Clone, Copy, ShaderType)]
struct GpuPolygon {
    fan: [GpuPolygonVertex; 4],
}

struct SurfaceBatch {
    surface: PolygonSurface,
    instances: Range<u32>,
}

#[derive(Component)]
pub(super) struct PreparedPolygons {
    buffer: StorageBuffer<Vec<GpuPolygon>>,
    batches: Vec<SurfaceBatch>,
    intermediate: CachedTexture,
    viewport: UVec4,
}

const ENCODED_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

fn prepare(
    mut commands: Commands,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut textures: ResMut<TextureCache>,
    pipeline: Res<PolygonPipeline>,
    cache: Res<PipelineCache>,
    images: Res<RenderAssets<GpuImage>>,
    impacts: Res<Billboards>,
    views: Query<
        (
            Entity,
            &ExtractedCamera,
            &ExtractedView,
            Option<&ProjectedPolygonStream>,
            Option<&CountdownPolygonContribution>,
            &ViewTarget,
            &ViewDepthStencilTexture,
        ),
        (With<EncodedBillboardCamera>, Without<SourceBillboards>),
    >,
) {
    for (entity, camera, view, stream, countdown, target, depth) in &views {
        let (mut rows, include_world_impacts) = match merge_contributions(stream, countdown) {
            Ok(merged) => merged,
            Err(error) => {
                warn!("projected contributions: {error}");
                commands.entity(entity).remove::<PreparedPolygons>();
                continue;
            }
        };
        if stream.is_none() && countdown.is_none() {
            commands.entity(entity).remove::<PreparedPolygons>();
            continue;
        }
        let Some(target_size) = camera.physical_target_size else {
            commands.entity(entity).remove::<PreparedPolygons>();
            continue;
        };
        if target_size.x == 0
            || target_size.y == 0
            || !view_formats_ready(target, depth, &pipeline, &cache)
            || rows.iter().any(|row| match &row.surface {
                PolygonSurface::Textured(handle) => images.get(handle).is_none(),
                PolygonSurface::Solid => false,
            })
        {
            commands.entity(entity).remove::<PreparedPolygons>();
            continue;
        }
        let size = target_size.as_vec2();
        let origin = view.viewport.xy().as_vec2() / size;
        let viewport = view.viewport.zw().as_vec2() / size;
        if include_world_impacts && !impacts.rows.is_empty() {
            if images.get(&impacts.texture).is_none() {
                commands.entity(entity).remove::<PreparedPolygons>();
                continue;
            }
            append_world_impacts(&mut rows, &impacts, view);
        }
        if rows.is_empty() {
            commands.entity(entity).remove::<PreparedPolygons>();
            continue;
        }
        if let Err(error) = prepare_order(&mut rows) {
            warn!("projected polygons for camera {entity}: {error}");
            commands.entity(entity).remove::<PreparedPolygons>();
            continue;
        }
        let mut batches: Vec<SurfaceBatch> = Vec::new();
        let mut geometry = Vec::with_capacity(rows.len());
        for (index, row) in rows.into_iter().enumerate() {
            let index = u32::try_from(index).expect("projected polygon batch exceeds u32");
            if let Some(batch) = batches
                .last_mut()
                .filter(|batch| batch.surface == row.surface)
            {
                batch.instances.end = index + 1;
            } else {
                batches.push(SurfaceBatch {
                    surface: row.surface,
                    instances: index..index + 1,
                });
            }
            geometry.push(GpuPolygon {
                fan: row.fan.map(|vertex| {
                    let point = origin + vertex.viewport_uv * viewport;
                    GpuPolygonVertex {
                        xy_depth_reciprocal_w: point
                            .extend(vertex.reverse_depth.get())
                            .extend(vertex.reciprocal_w),
                        texture_uv: vertex.texture_uv.extend(0.0).extend(0.0),
                        encoded_rgba: vertex.diffuse.get(),
                    }
                }),
            });
        }
        let mut buffer = StorageBuffer::from(geometry);
        buffer.write_buffer(&device, &queue);
        let intermediate = textures.get(
            &device,
            TextureDescriptor {
                label: Some("display-encoded translucent color"),
                size: Extent3d {
                    width: target_size.x,
                    height: target_size.y,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: ENCODED_FORMAT,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
        );
        commands.entity(entity).insert(PreparedPolygons {
            buffer,
            batches,
            intermediate,
            viewport: view.viewport,
        });
    }
}

/// Project ordinary billboards using the same rectangle and centre-depth
/// rule as the established pass. The source painter key is camera distance.
fn append_world_impacts(
    rows: &mut Vec<ProjectedPolygon>,
    impacts: &Billboards,
    view: &ExtractedView,
) {
    let view_from_world = Mat4::from(view.world_from_view.affine().inverse());
    let clip_from_world = view
        .clip_from_world
        .unwrap_or(view.clip_from_view * view_from_world);
    let mut submission = rows.iter().map(|row| row.submission).max().unwrap_or(0);
    for impact in &impacts.rows {
        let world = impact.transform.to_matrix();
        let clip = clip_from_world * world;
        let centre = clip * Vec4::W;
        if centre.w <= 0.0 {
            continue;
        }
        let Ok(reverse_depth) = NativeReverseDepth::new(centre.z / centre.w) else {
            continue;
        };
        let screen =
            |point: Vec4| Vec2::new(point.x / point.w * 0.5 + 0.5, 0.5 - point.y / point.w * 0.5);
        let top_left = screen(clip * Vec4::new(-0.5, 0.5, 0.0, 1.0));
        let bottom_right = screen(clip * Vec4::new(0.5, -0.5, 0.0, 1.0));
        let old_extent = bottom_right - top_left;
        if old_extent.x.abs() < 1e-8 || old_extent.y.abs() < 1e-8 {
            continue;
        }
        let [uv_min, uv_max] = impact.uv;
        let order_depth = -(view_from_world * world * Vec4::W).z;
        submission = submission.saturating_add(1);
        let fan = [
            (top_left, uv_min),
            (
                Vec2::new(bottom_right.x, top_left.y),
                Vec2::new(uv_max.x, uv_min.y),
            ),
            (bottom_right, uv_max),
            (
                Vec2::new(top_left.x, bottom_right.y),
                Vec2::new(uv_min.x, uv_max.y),
            ),
        ]
        .map(|(viewport_uv, texture_uv)| ProjectedVertex {
            viewport_uv,
            reverse_depth,
            reciprocal_w: 1.0,
            texture_uv,
            diffuse: EncodedDiffuse::white(impact.alpha),
        });
        rows.push(ProjectedPolygon {
            fan,
            order_depth,
            submission,
            surface: PolygonSurface::Textured(impacts.texture.clone()),
        });
    }
}

fn retire(
    mut commands: Commands,
    stale: Query<
        Entity,
        (
            With<PreparedPolygons>,
            Or<(
                (Without<ProjectedPolygonStream>, Without<CountdownPolygonContribution>),
                Without<EncodedBillboardCamera>,
                With<SourceBillboards>,
            )>,
        ),
    >,
) {
    for entity in &stale {
        commands.entity(entity).remove::<PreparedPolygons>();
    }
}

#[derive(Resource)]
struct PolygonPipeline {
    frame: BindGroupLayoutDescriptor,
    empty: BindGroupLayoutDescriptor,
    geometry: BindGroupLayoutDescriptor,
    surface: BindGroupLayoutDescriptor,
    encode: CachedRenderPipelineId,
    draw: CachedRenderPipelineId,
    decode_rgba: CachedRenderPipelineId,
    decode_bgra: CachedRenderPipelineId,
}

fn init_pipeline(mut commands: Commands, assets: Res<AssetServer>, cache: Res<PipelineCache>) {
    let frame = BindGroupLayoutDescriptor::new(
        "projected polygon frame",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (texture_2d(TextureSampleType::Float { filterable: false }),),
        ),
    );
    let empty = BindGroupLayoutDescriptor::new("projected polygon placeholder", &[]);
    let geometry = BindGroupLayoutDescriptor::new(
        "projected polygon geometry",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::VERTEX_FRAGMENT,
            (
                texture_depth_2d(),
                storage_buffer_read_only::<Vec<GpuPolygon>>(false),
            ),
        ),
    );
    let surface = BindGroupLayoutDescriptor::new(
        "projected polygon surface",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
            ),
        ),
    );
    let shader: Handle<Shader> =
        load_embedded_asset!(assets.as_ref(), "encoded_polygon_composite.wgsl");
    let pipeline = |layout, vertex: &'static str, fragment: &'static str, format, blend| {
        cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some(fragment.into()),
            layout,
            vertex: VertexState {
                shader: shader.clone(),
                entry_point: Some(vertex.into()),
                ..default()
            },
            fragment: Some(FragmentState {
                shader: shader.clone(),
                entry_point: Some(fragment.into()),
                targets: vec![Some(ColorTargetState {
                    format,
                    blend: if blend {
                        Some(BlendState {
                            color: BlendComponent {
                                src_factor: BlendFactor::SrcAlpha,
                                dst_factor: BlendFactor::OneMinusSrcAlpha,
                                operation: BlendOperation::Add,
                            },
                            alpha: BlendComponent::REPLACE,
                        })
                    } else {
                        None
                    },
                    write_mask: if blend {
                        ColorWrites::RED | ColorWrites::GREEN | ColorWrites::BLUE
                    } else {
                        ColorWrites::ALL
                    },
                })],
                ..default()
            }),
            ..default()
        })
    };
    commands.insert_resource(PolygonPipeline {
        encode: pipeline(
            vec![frame.clone()],
            "fullscreen_vertex",
            "encode_scene",
            ENCODED_FORMAT,
            false,
        ),
        draw: pipeline(
            vec![empty.clone(), geometry.clone(), surface.clone()],
            "polygon_vertex",
            "draw_polygon",
            ENCODED_FORMAT,
            true,
        ),
        decode_rgba: pipeline(
            vec![frame.clone()],
            "fullscreen_vertex",
            "decode_scene",
            TextureFormat::Rgba8UnormSrgb,
            false,
        ),
        decode_bgra: pipeline(
            vec![frame.clone()],
            "fullscreen_vertex",
            "decode_scene",
            TextureFormat::Bgra8UnormSrgb,
            false,
        ),
        frame,
        empty,
        geometry,
        surface,
    });
}

macro_rules! color_pass {
    ($label:literal, $view:expr, $load:expr $(,)?) => {
        RenderPassDescriptor {
            label: Some($label),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: $view,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: $load,
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        }
    };
}

fn view_formats_ready(
    target: &ViewTarget,
    depth: &ViewDepthStencilTexture,
    pipeline: &PolygonPipeline,
    cache: &PipelineCache,
) -> bool {
    let Some(decode) = pipeline.decode(target.main_texture_format()) else {
        return false;
    };
    let texture = &depth.attachment.texture.texture;
    texture.sample_count() == 1
        && texture.usage().contains(TextureUsages::TEXTURE_BINDING)
        && texture.size() == target.main_texture().size()
        && [pipeline.encode, pipeline.draw, decode]
            .into_iter()
            .all(|id| cache.get_render_pipeline(id).is_some())
}

impl PolygonPipeline {
    fn decode(&self, format: TextureFormat) -> Option<CachedRenderPipelineId> {
        match format {
            TextureFormat::Rgba8UnormSrgb => Some(self.decode_rgba),
            TextureFormat::Bgra8UnormSrgb => Some(self.decode_bgra),
            _ => None,
        }
    }
}

fn composite(
    view: ViewQuery<(&ViewTarget, &ViewDepthStencilTexture, &PreparedPolygons)>,
    pipeline: Res<PolygonPipeline>,
    cache: Res<PipelineCache>,
    images: Res<RenderAssets<GpuImage>>,
    white: Res<FallbackImage>,
    mut context: RenderContext,
) {
    let (target, depth, prepared) = view.into_inner();
    let Some(decode) = pipeline.decode(target.main_texture_format()) else {
        return;
    };
    if target.main_texture().size() != prepared.intermediate.texture.size() {
        return;
    }
    let (Some(encode), Some(draw), Some(decode), Some(buffer)) = (
        cache.get_render_pipeline(pipeline.encode),
        cache.get_render_pipeline(pipeline.draw),
        cache.get_render_pipeline(decode),
        prepared.buffer.binding(),
    ) else {
        return;
    };
    let surfaces = prepared
        .batches
        .iter()
        .map(|batch| match &batch.surface {
            PolygonSurface::Textured(handle) => images.get(handle),
            PolygonSurface::Solid => Some(&white.d2),
        })
        .collect::<Option<Vec<_>>>();
    let Some(surfaces) = surfaces else { return };

    // The ping-pong flip occurs only after all pipelines, textures and sizes
    // are ready, so admission failure does not expose an unwritten view.
    let post = target.post_process_write();
    let device = context.render_device();
    let bind_group = |layout: &BindGroupLayout, entries: &[BindGroupEntry<'_>]| {
        device.create_bind_group(None, layout, entries)
    };
    let frame_layout = cache.get_bind_group_layout(&pipeline.frame);
    let encode_input = bind_group(&frame_layout, &BindGroupEntries::sequential((post.source,)));
    let decode_input = bind_group(
        &frame_layout,
        &BindGroupEntries::sequential((&prepared.intermediate.default_view,)),
    );
    let placeholder = bind_group(&cache.get_bind_group_layout(&pipeline.empty), &[]);
    let geometry = bind_group(
        &cache.get_bind_group_layout(&pipeline.geometry),
        &BindGroupEntries::sequential((&depth.attachment.texture.default_view, buffer)),
    );
    let surface_layout = cache.get_bind_group_layout(&pipeline.surface);
    let surfaces: Vec<_> = surfaces
        .into_iter()
        .map(|image| {
            bind_group(
                &surface_layout,
                &BindGroupEntries::sequential((&image.texture_view, &image.sampler)),
            )
        })
        .collect();
    {
        let mut pass = context.begin_tracked_render_pass(color_pass!(
            "encode scene",
            &prepared.intermediate.default_view,
            LoadOp::Clear(default()),
        ));
        pass.set_render_pipeline(encode);
        pass.set_bind_group(0, &encode_input, &[]);
        pass.draw(0..3, 0..1);
    }
    {
        let mut pass = context.begin_tracked_render_pass(color_pass!(
            "blend encoded translucent polygons",
            &prepared.intermediate.default_view,
            LoadOp::Load,
        ));
        pass.set_render_pipeline(draw);
        let viewport = prepared.viewport;
        pass.set_scissor_rect(viewport.x, viewport.y, viewport.z, viewport.w);
        pass.set_bind_group(0, &placeholder, &[]);
        pass.set_bind_group(1, &geometry, &[]);
        for (batch, surface) in prepared.batches.iter().zip(&surfaces) {
            pass.set_bind_group(2, surface, &[]);
            pass.draw(0..6, batch.instances.clone());
        }
    }
    {
        let mut pass = context.begin_tracked_render_pass(color_pass!(
            "decode scene",
            post.destination,
            LoadOp::Clear(default()),
        ));
        pass.set_render_pipeline(decode);
        pass.set_bind_group(0, &decode_input, &[]);
        pass.draw(0..3, 0..1);
    }
}


