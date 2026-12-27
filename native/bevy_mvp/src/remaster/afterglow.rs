//! Graphic lighting for the existing 3D scene. The camera, geometry and HUD
//! keep their native game owners. The color pass runs before bloom and UI.
use crate::{
    presentation::FollowCamera,
    remaster_rendering::RemasterRenderingSettings,
    sky_visual::{ScreenSpaceSkyCamera, SkyArt},
};
use bevy::{
    camera::{Exposure, Hdr},
    core_pipeline::{
        Core3dSystems, FullscreenShader, prepass::ViewPrepassTextures, schedule::Core3d,
    },
    post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter},
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        diagnostic::RecordDiagnostics,
        extract_component::{
            ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin,
            UniformComponentPlugin,
        },
        render_asset::RenderAssets,
        render_resource::{
            binding_types::{sampler, texture_2d, texture_cube, texture_depth_2d, uniform_buffer},
            *,
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        texture::GpuImage,
        view::{ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms},
    },
};

#[path = "afterglow_finish.rs"]
pub(crate) mod finish;
#[path = "afterglow_impacts.rs"]
mod afterglow_impacts;
#[path = "afterglow_destruction.rs"]
mod destruction;
#[path = "afterglow_foliage.rs"]
mod foliage;
#[path = "afterglow_hud.rs"]
mod hud;
#[path = "afterglow_lens.rs"]
mod lens;
#[path = "afterglow_shafts.rs"]
mod shafts;
#[path = "afterglow_smoke.rs"]
mod smoke;
#[path = "afterglow_water.rs"]
mod water;
pub(crate) use smoke::Plumes;
#[path = "afterglow_silhouette.rs"]
mod silhouette;
#[path = "afterglow_wheels.rs"]
mod wheels;
pub(crate) use foliage::Planting;
#[path = "afterglow_city.rs"]
mod city;
#[path = "fighter_normals.rs"]
mod fighter_normals;
pub(crate) use city::SetPiece;
pub(crate) use fighter_normals::PREVIOUS_POSE;

pub(crate) struct AfterglowPlugin;

#[derive(Component, Clone, Copy, ShaderType, ExtractComponent)]
#[extract_app(RenderApp)]
struct AfterglowView {
    // seconds, exterior, sunset, lens emitter count
    scene: Vec4,
    sun: Vec4,
    // World-to-probe yaw (cos, sin), radiance to HDR target, daylight.
    probe: Vec4,
    // UV center, eye distance in metres and signed color/power signal.
    lights: [Vec4; 16],
    vehicles: [Vec4; 8],
    feet: [Vec4; 24],
    wakes: [Vec4; water::CAPACITY],
    ground_relief: f32,
    living_city: f32,
    drains: [Vec4; 4],
}

/// The very same GGX texture supplies PBR and off-screen reflection rays.
#[derive(Component, ExtractComponent, Clone, Copy)]
#[extract_app(RenderApp)]
struct ReflectedSky(AssetId<Image>);

#[derive(Component)]
struct AddedHdr;

#[derive(Resource)]
struct ArtShader(Handle<Shader>);

impl Plugin for AfterglowPlugin {
    fn build(&self, app: &mut App) {
        let source = include_str!("afterglow.wgsl");
        // In development this lets us grade the exact same gameplay frames
        // without recompiling the host. Release builds always use the bundle.
        
        let shader = app
            .world_mut()
            .resource_mut::<Assets<Shader>>()
            .add(Shader::from_wgsl(source, "afterglow.wgsl"));
        app.add_plugins((
            lens::LensPlugin,
            afterglow_impacts::ImpactArtPlugin,
            destruction::DestructionPlugin,
            shafts::LightShaftsPlugin,
            hud::HudArtPlugin,
            wheels::WheelArtPlugin,
            silhouette::SilhouettePlugin,
            foliage::FoliageArtPlugin,
            city::CityPlugin,
            ExtractComponentPlugin::<AfterglowView>::default(),
            ExtractComponentPlugin::<ReflectedSky>::default(),
            UniformComponentPlugin::<AfterglowView>::default(),
        ))
        .add_systems(
            PostUpdate,
            update_views
                .after(TransformSystems::Propagate)
                .after(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
        )
        .add_systems(Update, smoke::prepare);
        fighter_normals::install(app);
        let render_app = app.sub_app_mut(RenderApp);
        render_app
            .insert_resource(ArtShader(shader))
            .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources))
            .add_systems(
                Core3d,
                composite
                    .in_set(Core3dSystems::EarlyPostProcess)
                    .before(bevy::anti_alias::taa::temporal_anti_alias),
            );
    }
}

pub(crate) fn sun_rotation() -> Quat {
    Transform::default()
        .looking_at(Vec3::new(-0.55, -0.80, -0.93), Vec3::Y)
        .rotation
}

fn update_views(
    mut commands: Commands,
    settings: Res<RemasterRenderingSettings>,
    time: Res<Time>,
    sky: Option<Res<SkyArt>>,
    mut weather: Local<Vec2>,
    mut wakes: Local<water::Wakes>,
    meshes: Res<Assets<Mesh>>,
    lamps: Query<(&GlobalTransform, &InheritedVisibility, &city::Lamp)>,
    props: Query<(&GlobalTransform, &InheritedVisibility, &SetPiece)>,
    vents: Query<(&GlobalTransform, &InheritedVisibility), With<city::Vent>>,
    actors: Query<
        (Entity, &GlobalTransform, &InheritedVisibility, &Mesh3d),
        With<crate::character_visual::CharacterVisual>,
    >,
    cameras: Query<
        (
            Entity,
            Has<FollowCamera>,
            Has<Hdr>,
            Has<AddedHdr>,
            Has<AfterglowView>,
            &Camera,
            &GlobalTransform,
            Option<&Exposure>,
        ),
        Or<(With<FollowCamera>, With<ScreenSpaceSkyCamera>)>,
    >,
) {
    if let Some(art) = sky.as_ref() {
        if art.is_changed() || settings.is_changed() {
            *weather = Vec2::new(if art.outdoors() { 1. } else { 0. }, art.sunset_weight());
            if settings.stylized() {
                info!(
                    "Afterglow sky: {} pixels, sunset weight {:.3}",
                    art.rgba_pixels().len() / 4,
                    weather.y
                );
            }
        }
    } else {
        *weather = Vec2::ZERO;
    }
    // Share the posed boot locations between the water and contact pass.
    // A character's root can be half a stride away from the planted foot.
    let mut feet = [Vec4::ZERO; 24];
    let mut next = feet.iter_mut();
    let poses = actors.iter().filter_map(|(id, tr, visible, handle)| {
        if !visible.get() {
            return None;
        }
        let pair = water::contacts(meshes.get(&handle.0)?, tr);
        if settings.shadows {
            for point in pair.into_iter().flatten() {
                if let Some(slot) = next.next() {
                    *slot = point.extend(1.);
                }
            }
        }
        Some((id, pair))
    });
    let rings = if settings.stylized() && weather.y > 0.01 {
        wakes.step_contacts(time.elapsed_secs(), poses)
    } else {
        if settings.stylized() && settings.shadows {
            poses.for_each(drop);
        }
        *wakes = default();
        [Vec4::ZERO; water::CAPACITY]
    };
    for (entity, main, hdr, owned, styled, view, pose, exposure) in &cameras {
        let mut camera = commands.entity(entity);
        if !settings.stylized() {
            if styled {
                camera.remove::<(AfterglowView, Bloom)>();
            }
            if owned {
                camera.remove::<(AddedHdr, Hdr)>();
            }
            continue;
        }
        // The background and foreground share the HDR target. The sky pass
        // is left untouched by the scene post-process until after composition.
        if !hdr {
            camera.insert((AddedHdr, Hdr));
        } else if !main && !owned {
            // The sky can be rebuilt mid-level, inheriting HDR from the main
            // view. It must return to the same target when we switch back.
            camera.insert(AddedHdr);
        }
        if !main {
            continue;
        }
        if !styled {
            camera.insert(Bloom {
                intensity: 0.096,
                low_frequency_boost: 0.5,
                prefilter: BloomPrefilter {
                    threshold: 0.86,
                    threshold_softness: 0.45,
                },
                composite_mode: BloomCompositeMode::Additive,
                ..Bloom::NATURAL
            });
        }
        // Budget only the visible lens glows. Otherwise offscreen lamp posts
        // can consume the whole list before the nearest car is considered.
        let eye = pose.translation();
        let mut emitters = lamps
            .iter()
            .filter_map(|(tr, visible, source)| {
                if !visible.get() {
                    return None;
                }
                let p = tr.translation();
                let projected = view.world_to_ndc(pose, p)?;
                if projected.z <= 0. || projected.xy().abs().max_element() > 1. {
                    return None;
                }
                // One projection per light per view. The fullscreen pass
                // retains the depth tests against emitters and foreground.
                let radius = eye.distance(p);
                if radius >= 31. {
                    return None;
                }
                let center = projected.xy() * Vec2::new(0.5, -0.5) + Vec2::splat(0.5);
                Some(
                    center
                        .extend(radius)
                        .extend(source.signal(time.elapsed_secs())?),
                )
            })
            .collect::<Vec<_>>();
        emitters.sort_by(|a, b| a.z.total_cmp(&b.z));
        let mut lights = [Vec4::ZERO; 16];
        let count = lights.len().min(emitters.len());
        lights[..count].copy_from_slice(&emitters[..count]);
        let mut vehicles = [Vec4::ZERO; 8];
        let cars = props
            .iter()
            .filter(|(_, vis, kind)| settings.shadows && vis.get() && kind.casts_underbody_shade());
        for (span, (car, _, _)) in vehicles.iter_mut().zip(cars) {
            let axis = car.forward().xz().normalize_or_zero();
            let center = car.translation();
            *span = Vec4::new(center.x, center.z, axis.x, axis.y);
        }
        let mut drains = [Vec4::ZERO; 4];
        if settings.scene.ambience && weather.y > 0.01 {
            let mut nearby = vents
                .iter()
                .filter_map(|(vent, visible)| {
                    let p = vent.translation();
                    let d = (p - eye).length();
                    (visible.get()
                        && d < 14.
                        && view
                            .world_to_ndc(pose, p + Vec3::Y * 0.4)
                            .is_some_and(|q| q.z > 0. && q.xy().abs().max_element() < 1.4))
                    .then_some((p, d))
                })
                .collect::<Vec<_>>();
            nearby.sort_by(|a, b| a.1.total_cmp(&b.1));
            for (slot, (p, d)) in drains.iter_mut().zip(nearby) {
                *slot = p.extend(((14. - d) / 5.).clamp(0., 1.));
            }
        }
        camera.insert(AfterglowView {
            scene: Vec4::new(time.elapsed_secs(), weather.x, weather.y, count as f32),
            sun: (sun_rotation() * Vec3::Z).extend(f32::from(settings.exposure_centi_ev) / 100.),
            probe: lens::Probe::from_weather(*weather).radiance(
                settings.ambient_brightness,
                exposure.copied().unwrap_or_default().exposure(),
            ),
            lights,
            vehicles,
            feet,
            wakes: rings,
            ground_relief: if settings.displaced_ground() { 1. } else { 0. },
            living_city: if settings.scene.ambience { 1. } else { 0. },
            drains,
        });
    }
}

#[derive(Resource)]
struct Pipeline {
    layout: BindGroupLayoutDescriptor,
    id: CachedRenderPipelineId,
    spray: CachedRenderPipelineId,
    sampler: Sampler,
}

fn prepare(
    mut commands: Commands,
    device: Res<RenderDevice>,
    screen: Res<FullscreenShader>,
    shader: Res<ArtShader>,
    cache: Res<PipelineCache>,
    current: Option<Res<Pipeline>>,
    views: Query<(), With<AfterglowView>>,
) {
    if current.is_some() || views.is_empty() {
        return;
    }
    let layout = BindGroupLayoutDescriptor::new(
        "afterglow_bindings",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::VERTEX_FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                texture_depth_2d(),
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                uniform_buffer::<ViewUniform>(true),
                uniform_buffer::<AfterglowView>(true),
                texture_cube(TextureSampleType::Float { filterable: true }),
            ),
        ),
    );
    let id = cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("afterglow".into()),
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
    // One instanced draw shares the same world-space contacts, exposure,
    // and depth samples as the wake rings. No entities per droplet.
    let spray = cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("afterglow_spray".into()),
        layout: vec![layout.clone()],
        vertex: VertexState {
            shader: shader.0.clone(),
            entry_point: Some("spray_vertex".into()),
            ..default()
        },
        fragment: Some(FragmentState {
            shader: shader.0.clone(),
            entry_point: Some("spray_fragment".into()),
            targets: vec![Some(ColorTargetState {
                format: TextureFormat::Rgba16Float,
                blend: Some(BlendState::ALPHA_BLENDING),
                write_mask: ColorWrites::ALL,
            })],
            ..default()
        }),
        ..default()
    });
    let sampler = device.create_sampler(&SamplerDescriptor {
        label: Some("afterglow_linear"),
        min_filter: FilterMode::Linear,
        mag_filter: FilterMode::Linear,
        mipmap_filter: MipmapFilterMode::Linear,
        ..default()
    });
    commands.insert_resource(Pipeline {
        layout,
        id,
        spray,
        sampler,
    });
}

fn composite(
    view: ViewQuery<(
        &ViewTarget,
        &ViewPrepassTextures,
        &ViewUniformOffset,
        &DynamicUniformIndex<AfterglowView>,
        &AfterglowView,
        &ReflectedSky,
    )>,
    images: Res<RenderAssets<GpuImage>>,
    pipeline: Option<Res<Pipeline>>,
    cache: Res<PipelineCache>,
    views: Res<ViewUniforms>,
    settings: Res<ComponentUniforms<AfterglowView>>,
    mut context: RenderContext,
    mut reported: Local<bool>,
) {
    let (target, textures, view_index, index, art_view, sky) = view.into_inner();
    let Some(probe) = images.get(sky.0) else {
        return;
    };
    let Some(pipeline) = pipeline else { return };
    let Some(compiled) = cache.get_render_pipeline(pipeline.id) else {
        return;
    };
    let (Some(depth), Some(normals), Some(camera), Some(art)) = (
        textures.depth_only_view(),
        textures.normal.as_ref(),
        views.uniforms.binding(),
        settings.uniforms().binding(),
    ) else {
        return;
    };
    if target.main_texture_format() != TextureFormat::Rgba16Float {
        return;
    }
    if !*reported {
        info!("Afterglow compositing with scene depth and normals on the HDR target");
        *reported = true;
    }
    let post = target.post_process_write();
    let group = context.render_device().create_bind_group(
        "afterglow",
        &cache.get_bind_group_layout(&pipeline.layout),
        &BindGroupEntries::sequential((
            post.source,
            depth,
            &normals.texture.default_view,
            &pipeline.sampler,
            camera,
            art,
            &probe.texture_view,
        )),
    );
    let diagnostics = context.diagnostic_recorder();
    let recorder = diagnostics.as_deref();
    let span = recorder.time_span(context.command_encoder(), "afterglow");
    let mut pass = context.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("afterglow"),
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
    pass.set_render_pipeline(compiled);
    pass.set_bind_group(0, &group, &[view_index.offset, index.index()]);
    pass.draw(0..3, 0..1);
    let active = art_view.wakes.iter().take_while(|wake| wake.w > 0.).count();
    let drizzle = art_view.living_city > 0. && art_view.scene.z > 0.01;
    if (active > 0 || drizzle)
        && let Some(spray) = cache.get_render_pipeline(pipeline.spray)
    {
        const DROPLETS: u32 = 36;
        pass.set_render_pipeline(spray);
        pass.set_bind_group(0, &group, &[view_index.offset, index.index()]);
        if active > 0 {
            pass.draw(0..6 * DROPLETS, 0..active as u32);
        }
        if drizzle {
            // Reserve the first 16 instances for the foot contacts. Additional
            // quads use the same depth test, camera, blend state and pass.
            pass.draw(0..6, 16..16 + 45 * 45);
        }
    }
    drop(pass);
    span.end(context.command_encoder());
}
