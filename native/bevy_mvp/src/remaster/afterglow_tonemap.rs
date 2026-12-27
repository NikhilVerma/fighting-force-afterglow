//! One display transform for the composited HDR world, before LDR filtering.
use super::AfterglowView;
use bevy::{
    anti_alias::{contrast_adaptive_sharpening::cas, fxaa::fxaa, smaa::smaa},
    core_pipeline::{Core3d, Core3dSystems, FullscreenShader, tonemapping::tonemapping},
    prelude::*,
    render::{
        RenderApp, RenderStartup,
        render_resource::{binding_types::texture_2d, *},
        renderer::{RenderContext, ViewQuery},
        view::ViewTarget,
    },
};

#[derive(Resource)]
struct FilmShader(Handle<Shader>);

#[derive(Resource)]
struct FilmPipeline {
    layout: BindGroupLayoutDescriptor,
    id: CachedRenderPipelineId,
}

pub(super) fn install(app: &mut App) {
    let shader = app
        .world_mut()
        .resource_mut::<Assets<Shader>>()
        .add(Shader::from_wesl(
            include_str!("afterglow_tonemap.wesl"),
            "embedded://remaster/remaster/afterglow_tonemap.wesl",
        ));
    app.sub_app_mut(RenderApp)
        .insert_resource(FilmShader(shader))
        .add_systems(RenderStartup, prepare)
        .add_systems(
            Core3d,
            // Bevy's disabled pass is still the ordering point for bloom,
            // motion blur and the rest of its HDR effects.
            apply_curve
                .in_set(Core3dSystems::PostProcess)
                .after(tonemapping)
                .before(fxaa)
                .before(smaa)
                .before(cas),
        );
}

fn prepare(
    mut commands: Commands,
    shader: Res<FilmShader>,
    screen: Res<FullscreenShader>,
    cache: Res<PipelineCache>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "afterglow_film",
        &BindGroupLayoutEntries::single(
            ShaderStages::FRAGMENT,
            texture_2d(TextureSampleType::Float { filterable: false }),
        ),
    );
    let id = cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("afterglow_film".into()),
        layout: vec![layout.clone()],
        vertex: screen.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: shader.0.clone(),
            entry_point: Some("fragment".into()),
            targets: vec![Some(ColorTargetState {
                format: TextureFormat::Rgba16Float,
                blend: None,
                write_mask: ColorWrites::ALL,
            })],
            ..default()
        }),
        ..default()
    });
    commands.insert_resource(FilmPipeline { layout, id });
}

fn apply_curve(
    view: ViewQuery<&ViewTarget, With<AfterglowView>>,
    film: Res<FilmPipeline>,
    cache: Res<PipelineCache>,
    mut context: RenderContext,
    mut reported: Local<bool>,
) {
    let target = view.into_inner();
    if target.main_texture_format() != TextureFormat::Rgba16Float {
        return;
    }
    // Never swap the view's source and destination while the pipeline warms up.
    let Some(pipeline) = cache.get_render_pipeline(film.id) else {
        return;
    };
    let post = target.post_process_write();
    let group = context.render_device().create_bind_group(
        "afterglow_film",
        &cache.get_bind_group_layout(&film.layout),
        &BindGroupEntries::single(post.source),
    );
    let mut pass = context.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("afterglow_film"),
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
    pass.set_render_pipeline(pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.draw(0..3, 0..1);
    if !*reported {
        info!("Afterglow analytical film pass recorded on HDR target");
        *reported = true;
    }
}
