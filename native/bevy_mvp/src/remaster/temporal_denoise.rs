//! Reusable, conservative temporal radiance filter for Bevy HDR 3D cameras.
//! It rejects disocclusions, camera cuts, and changed colors instead of
//! trusting incomplete motion vectors from CPU-animated meshes.

use std::sync::atomic::{AtomicBool, Ordering};

use bevy::{
    asset::{embedded_asset, load_embedded_asset},
    core_pipeline::{
        prepass::ViewPrepassTextures, schedule::Core3d, Core3dSystems, FullscreenShader,
    },
    image::ToExtents,
    prelude::*,
    render::{
        camera::ExtractedCamera,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        render_resource::{
            binding_types::{sampler, texture_2d, texture_depth_2d}, BindGroupEntries,
            BindGroupLayoutDescriptor, BindGroupLayoutEntries, CachedRenderPipelineId,
            ColorTargetState, ColorWrites, FilterMode, FragmentState, Operations, PipelineCache,
            RenderPassColorAttachment, RenderPassDescriptor, RenderPipelineDescriptor, Sampler,
            SamplerBindingType, SamplerDescriptor, ShaderStages, TextureDescriptor,
            TextureDimension, TextureFormat, TextureSampleType, TextureUsages,
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        texture::{CachedTexture, TextureCache},
        view::{ExtractedView, ViewTarget},
        Render, RenderApp, RenderStartup, RenderSystems,
    },
};

/// Add to an HDR Camera3d with depth and motion-vector prepasses.
#[derive(Component, Clone, ExtractComponent)]
#[extract_app(RenderApp)]
pub struct TemporalDenoise;

pub struct TemporalDenoisePlugin;

impl Plugin for TemporalDenoisePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "temporal_denoise.wesl");
        app.add_plugins(ExtractComponentPlugin::<TemporalDenoise>::default());
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .add_systems(RenderStartup, init_pipeline)
            .add_systems(
                Render,
                prepare_history.in_set(RenderSystems::PrepareResources),
            )
            .add_systems(
                Core3d,
                temporal_filter.in_set(Core3dSystems::EarlyPostProcess),
            );
    }
}

#[derive(Component)]
struct History {
    read: CachedTexture,
    write: CachedTexture,
    size: UVec2,
    camera_position: Vec3,
    camera_rotation: Quat,
    reset: bool,
}

fn prepare_history(
    mut commands: Commands,
    mut texture_cache: ResMut<TextureCache>,
    render_device: Res<RenderDevice>,
    frame_count: Res<bevy::diagnostic::FrameCount>,
    views: Query<
        (Entity, &ExtractedView, &ExtractedCamera, Option<&History>),
        With<TemporalDenoise>,
    >,
) {
    for (entity, view, camera, previous) in &views {
        let Some(size) = camera.physical_target_size else {
            continue;
        };
        if view.target_format != TextureFormat::Rgba16Float {
            continue;
        }
        let pose = view.world_from_view.compute_transform();
        let reset = previous.is_none_or(|old| {
            old.size != size
                || old.camera_position.distance(pose.translation) > 4.0
                || old.camera_rotation.angle_between(pose.rotation) > 0.3
        });
        let make = |label: &'static str, cache: &mut TextureCache| {
            cache.get(
                &render_device,
                TextureDescriptor {
                    label: Some(label),
                    size: size.to_extents(),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: TextureFormat::Rgba16Float,
                    usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                },
            )
        };
        let first = make("temporal_denoise_history_1", &mut texture_cache);
        let second = make("temporal_denoise_history_2", &mut texture_cache);
        let (write, read) = if frame_count.0.is_multiple_of(2) {
            (first, second)
        } else {
            (second, first)
        };
        commands.entity(entity).insert(History {
            read,
            write,
            size,
            camera_position: pose.translation,
            camera_rotation: pose.rotation,
            reset,
        });
    }
}

#[derive(Resource)]
struct TemporalPipeline {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    pipeline: CachedRenderPipelineId,
}

fn init_pipeline(
    mut commands: Commands,
    render_device: Res<RenderDevice>,
    fullscreen_shader: Res<FullscreenShader>,
    asset_server: Res<AssetServer>,
    pipeline_cache: Res<PipelineCache>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "temporal_denoise_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                texture_2d(TextureSampleType::Float { filterable: true }),
                texture_2d(TextureSampleType::Float { filterable: true }),
                texture_depth_2d(),
                sampler(SamplerBindingType::NonFiltering),
            ),
        ),
    );
    let target = ColorTargetState {
        format: TextureFormat::Rgba16Float,
        blend: None,
        write_mask: ColorWrites::ALL,
    };
    let pipeline = pipeline_cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("temporal_denoise_pipeline".into()),
        layout: vec![layout.clone()],
        vertex: fullscreen_shader.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: load_embedded_asset!(asset_server.as_ref(), "temporal_denoise.wesl"),
            targets: vec![Some(target.clone()), Some(target)],
            ..default()
        }),
        ..default()
    });
    let sampler = render_device.create_sampler(&SamplerDescriptor {
        label: Some("temporal_denoise_nearest"),
        mag_filter: FilterMode::Nearest,
        min_filter: FilterMode::Nearest,
        ..default()
    });
    commands.insert_resource(TemporalPipeline {
        layout,
        sampler,
        pipeline,
    });
}

fn temporal_filter(
    view: ViewQuery<(&ViewTarget, &ViewPrepassTextures, &History, &TemporalDenoise)>,
    pipeline: Option<Res<TemporalPipeline>>,
    pipeline_cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let (target, prepass, history, _) = view.into_inner();
    let Some(pipeline) = pipeline else { return };
    let Some(render_pipeline) = pipeline_cache.get_render_pipeline(pipeline.pipeline) else {
        return;
    };
    let (Some(motion), Some(depth)) = (&prepass.motion_vectors, &prepass.depth) else {
        return;
    };
    if target.main_texture_format() != TextureFormat::Rgba16Float {
        return;
    }
    static FIRST_PASS: AtomicBool = AtomicBool::new(false);
    if !FIRST_PASS.swap(true, Ordering::Relaxed) {
        info!("Temporal denoise pass active on HDR Solari view");
    }
    let post = target.post_process_write();
    // On first use, resize, or a large camera jump, bind the current image as
    // history. The shader then writes a valid first history frame without
    // sampling uninitialized texture memory.
    let history_read = if history.reset {
        post.source
    } else {
        &history.read.default_view
    };
    let bind_group = ctx.render_device().create_bind_group(
        "temporal_denoise_bind_group",
        &pipeline_cache.get_bind_group_layout(&pipeline.layout),
        &BindGroupEntries::sequential((
            post.source,
            history_read,
            &motion.texture.default_view,
            &depth.texture.default_view,
            &pipeline.sampler,
        )),
    );
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("temporal_denoise"),
        color_attachments: &[
            Some(RenderPassColorAttachment {
                view: post.destination,
                depth_slice: None,
                resolve_target: None,
                ops: Operations::default(),
            }),
            Some(RenderPassColorAttachment {
                view: &history.write.default_view,
                depth_slice: None,
                resolve_target: None,
                ops: Operations::default(),
            }),
        ],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_render_pipeline(render_pipeline);
    pass.set_bind_group(0, &bind_group, &[]);
    pass.draw(0..3, 0..1);
}
