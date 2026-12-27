//! Display-encoded alpha compositing for authored, camera-facing effects.
//! Simulation supplies ordinary world-space billboards. Bevy still owns the
//! scene, depth texture, cameras, textures, scheduling and GPU readback.
use bevy::{
    asset::{embedded_asset, load_embedded_asset},
    core_pipeline::{Core3dSystems, FullscreenShader, schedule::Core3d},
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        camera::ExtractedCamera,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_asset::RenderAssets,
        render_resource::{
            binding_types::{sampler, storage_buffer_read_only, texture_2d, texture_depth_2d},
            *,
        },
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        texture::GpuImage,
        view::{ExtractedView, ViewDepthStencilTexture, ViewTarget},
    },
};

#[derive(Component, Clone, ExtractComponent)]
#[extract_app(RenderApp)]
pub(crate) struct EncodedBillboardCamera;

#[derive(Clone)]
pub(crate) struct Billboard {
    pub transform: Transform,
    pub uv: [Vec2; 2],
    pub alpha: f32,
}

#[derive(Resource, Clone, Default, ExtractResource)]
#[extract_app(RenderApp)]
pub(crate) struct Billboards {
    pub texture: Handle<Image>,
    pub rows: Vec<Billboard>,
}

///Explicit camera-local source packets; gameplay Billboards remain untouched.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SourceBillboardVertex {
    pub position: Vec2,
    ///Original forward depth, retained until final reversed-Z comparison.
    pub depth: f32,
    pub reciprocal_depth: f32,
    pub uv: Vec2,
    ///Display-encoded diffuse RGB and independently enabled material opacity.
    pub color: Vec4,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SourceBillboard {
    pub rect: Vec4,
    pub uv: Vec4,
    pub reverse_depth: f32,
    pub alpha: f32,
    ///Actual clipped polygon order. Source fan triangles are012 and023.
    pub vertices: Option<[SourceBillboardVertex; 4]>,
}
impl SourceBillboard {
    pub(crate) fn constant(rect: Vec4, uv: Vec4, reverse_depth: f32, alpha: f32) -> Self {
        Self {
            rect,
            uv,
            reverse_depth,
            alpha,
            vertices: None,
        }
    }
}
#[derive(Component, Clone, ExtractComponent)]
#[extract_app(RenderApp)]
pub(crate) struct SourceBillboards {
    pub texture: Handle<Image>,
    pub source_size: Vec2,
    pub rows: Vec<SourceBillboard>,
}
#[derive(Resource, Default)]
pub(crate) struct EncodedBillboardSupport;
pub(crate) struct EncodedBillboardPlugin;
impl Plugin for EncodedBillboardPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "encoded_billboards.wesl");
        app.init_resource::<EncodedBillboardSupport>();
        app.init_resource::<Billboards>().add_plugins((
            ExtractComponentPlugin::<EncodedBillboardCamera>::default(),
            ExtractComponentPlugin::<SourceBillboards>::default(),
            ExtractResourcePlugin::<Billboards>::default(),
        ));
        app.add_systems(PostUpdate, prepare_camera);
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .add_systems(RenderStartup, init_pipeline)
            .add_systems(
                Render,
                (prepare, cleanup_prepared).in_set(RenderSystems::PrepareResources),
            )
            .add_systems(Core3d, composite.in_set(Core3dSystems::EarlyPostProcess));
    }
}

fn prepare_camera(
    mut commands: Commands,
    mut cameras: Query<(Entity, &mut Camera3d, Option<&Msaa>), With<EncodedBillboardCamera>>,
) {
    for (camera, mut camera_3d, msaa) in &mut cameras {
        let usage =
            TextureUsages::from(camera_3d.depth_texture_usages) | TextureUsages::TEXTURE_BINDING;
        let needs_binding = TextureUsages::from(camera_3d.depth_texture_usages) != usage;
        if needs_binding {
            camera_3d.depth_texture_usages = usage.into();
        }
        // This pass samples one depth value per pixel. The original baseline
        // has no multisample AA; modern raster uses SMAA after this pass.
        if msaa != Some(&Msaa::Off) {
            commands.entity(camera).insert(Msaa::Off);
        }
        if needs_binding {
            info!(
                "PC explosion compositor: display-encoded SRCALPHA/INVSRCALPHA, shared scene depth"
            );
        }
    }
}

#[derive(Clone, ShaderType)]
struct ProjectedBillboard {
    rect: Vec4,
    uv: Vec4,
    parameters: Vec4,
    positions: [Vec4; 4],
    uvs: [Vec4; 4],
    colors: [Vec4; 4],
}
///424AA0 inserts alpha packets before the first packet with maximum Z <=
///the incoming Z. Therefore equal-depth submissions draw newest first. World
///billboards have constant depth; reversed Bevy Z makes ascending order far→near.
///This does not claim the source mixed mesh/sprite queue or depth-write policy.
fn sort_world_billboards(rows: &mut [ProjectedBillboard]) {
    rows.reverse();
    rows.sort_by(|a, b| a.parameters.x.total_cmp(&b.parameters.x));
}

#[derive(Component)]
struct PreparedBillboards {
    buffer: StorageBuffer<Vec<ProjectedBillboard>>,
    texture: Handle<Image>,
}

fn prepare(
    mut commands: Commands,
    sprites: Res<Billboards>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    views: Query<
        (
            Entity,
            &ExtractedView,
            &ExtractedCamera,
            Option<&SourceBillboards>,
        ),
        With<EncodedBillboardCamera>,
    >,
) {
    for (entity, view, camera, source) in &views {
        let Some(target_size) = camera.physical_target_size else {
            continue;
        };
        let viewport_origin = view.viewport.xy().as_vec2() / target_size.as_vec2();
        let viewport_size = view.viewport.zw().as_vec2() / target_size.as_vec2();
        let clip_from_world = view.clip_from_world.unwrap_or_else(|| {
            view.clip_from_view * Mat4::from(view.world_from_view.affine().inverse())
        });
        let mut rows = Vec::new();
        let texture = source.map_or_else(|| sprites.texture.clone(), |s| s.texture.clone());
        if let Some(source) = source {
            for row in &source.rows {
                let start = viewport_origin + row.rect.xy() / source.source_size * viewport_size;
                let extent = row.rect.zw() / source.source_size * viewport_size;
                rows.push(ProjectedBillboard {
                    rect: Vec4::new(start.x, start.y, extent.x, extent.y),
                    uv: row.uv,
                    parameters: Vec4::new(
                        row.reverse_depth,
                        row.alpha,
                        if row.vertices.is_some() { 1. } else { 0. },
                        0.,
                    ),
                    positions: row.vertices.map_or([Vec4::ZERO; 4], |vertices| {
                        vertices.map(|v| {
                            let p =
                                viewport_origin + v.position / source.source_size * viewport_size;
                            Vec4::new(p.x, p.y, v.depth, v.reciprocal_depth)
                        })
                    }),
                    uvs: row.vertices.map_or([Vec4::ZERO; 4], |vertices| {
                        vertices.map(|v| v.uv.extend(0.).extend(0.))
                    }),
                    colors: row
                        .vertices
                        .map_or([Vec4::ZERO; 4], |vertices| vertices.map(|v| v.color)),
                });
            }
        } else {
            for row in &sprites.rows {
                let matrix = clip_from_world * row.transform.to_matrix();
                let centre = matrix * Vec4::W;
                // A billboard parallel to the view plane has one constant depth.
                if centre.w <= 0.0 {
                    continue;
                }
                let depth = centre.z / centre.w;
                if !(0.0..=1.0).contains(&depth) {
                    continue;
                }
                let top_left = matrix * Vec4::new(-0.5, 0.5, 0.0, 1.0);
                let bottom_right = matrix * Vec4::new(0.5, -0.5, 0.0, 1.0);
                let screen = |p: Vec4| Vec2::new(p.x / p.w * 0.5 + 0.5, 0.5 - p.y / p.w * 0.5);
                let start = viewport_origin + screen(top_left) * viewport_size;
                let extent = (screen(bottom_right) - screen(top_left)) * viewport_size;
                if extent.x.abs() < 1e-8 || extent.y.abs() < 1e-8 {
                    continue;
                }
                rows.push(ProjectedBillboard {
                    rect: Vec4::new(start.x, start.y, extent.x, extent.y),
                    uv: Vec4::new(row.uv[0].x, row.uv[0].y, row.uv[1].x, row.uv[1].y),
                    parameters: Vec4::new(depth, row.alpha, 0.0, 0.0),
                    positions: [Vec4::ZERO; 4],
                    uvs: [Vec4::ZERO; 4],
                    colors: [Vec4::ZERO; 4],
                });
            }
            sort_world_billboards(&mut rows);
        } //Only world billboards are sorted. Provided rows are preserved;
        //424AA0 original raster queue order must be resolved by the host.
        if rows.is_empty() {
            commands.entity(entity).remove::<PreparedBillboards>();
            continue;
        }
        let mut buffer = StorageBuffer::from(rows);
        buffer.write_buffer(&device, &queue);
        commands
            .entity(entity)
            .insert(PreparedBillboards { buffer, texture });
    }
}

#[derive(Resource)]
struct BillboardPipeline {
    layout: BindGroupLayoutDescriptor,
    rgba: CachedRenderPipelineId,
    bgra: CachedRenderPipelineId,
}
fn init_pipeline(
    mut commands: Commands,
    fullscreen: Res<FullscreenShader>,
    assets: Res<AssetServer>,
    cache: Res<PipelineCache>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "encoded_billboards",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                texture_2d(TextureSampleType::Float { filterable: true }),
                texture_depth_2d(),
                sampler(SamplerBindingType::Filtering),
                storage_buffer_read_only::<Vec<ProjectedBillboard>>(false),
            ),
        ),
    );
    let pipeline = |format| {
        cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("encoded_billboards".into()),
            layout: vec![layout.clone()],
            vertex: fullscreen.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: load_embedded_asset!(assets.as_ref(), "encoded_billboards.wesl"),
                targets: vec![Some(ColorTargetState {
                    format,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            ..default()
        })
    };
    commands.insert_resource(BillboardPipeline {
        rgba: pipeline(TextureFormat::Rgba8UnormSrgb),
        bgra: pipeline(TextureFormat::Bgra8UnormSrgb),
        layout,
    });
}

fn composite(
    view: ViewQuery<
        (&ViewTarget, &ViewDepthStencilTexture, &PreparedBillboards),
        (With<EncodedBillboardCamera>, Without<projected_polygon_render::PreparedPolygons>),
    >,
    pipeline: Res<BillboardPipeline>,
    cache: Res<PipelineCache>,
    images: Res<RenderAssets<GpuImage>>,
    mut ctx: RenderContext,
) {
    let (target, prepass, prepared) = view.into_inner();
    let id = match target.main_texture_format() {
        TextureFormat::Rgba8UnormSrgb => pipeline.rgba,
        TextureFormat::Bgra8UnormSrgb => pipeline.bgra,
        _ => return,
    };
    let (Some(render_pipeline), Some(texture), Some(depth), Some(buffer)) = (
        cache.get_render_pipeline(id),
        images.get(&prepared.texture),
        Some(&prepass.attachment),
        prepared.buffer.binding(),
    ) else {
        return;
    };
    let post = target.post_process_write();
    let bind = ctx.render_device().create_bind_group(
        "encoded_billboards",
        &cache.get_bind_group_layout(&pipeline.layout),
        &BindGroupEntries::sequential((
            post.source,
            &texture.texture_view,
            &depth.texture.default_view,
            &texture.sampler,
            buffer,
        )),
    );
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("encoded_billboards"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: post.destination,
            depth_slice: None,
            resolve_target: None,
            ops: Operations::default(),
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_render_pipeline(render_pipeline);
    pass.set_bind_group(0, &bind, &[]);
    pass.draw(0..3, 0..1);
}

fn cleanup_prepared(
    mut commands: Commands,
    rows: Query<Entity, (With<PreparedBillboards>, Without<EncodedBillboardCamera>)>,
) {
    for e in &rows {
        commands.entity(e).remove::<PreparedBillboards>();
    }
}






#[path = "projected_polygon.rs"]
pub(crate) mod projected_polygon;
#[path = "projected_polygon_render.rs"]
pub(crate) mod projected_polygon_render;
