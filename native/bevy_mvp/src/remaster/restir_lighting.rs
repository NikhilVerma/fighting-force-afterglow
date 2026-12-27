//! Optional ray-traced lighting for scenes made of Bevy meshes and standard materials.
//! The game supplies geometry; this plugin owns only renderer compatibility and lighting.

use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

use bevy::{
    camera::CameraMainTextureUsages,
    light::Skybox,
    mesh::{Indices, VertexAttributeValues},
    prelude::*,
    render::render_resource::{
        Extent3d, TextureDimension, TextureUsages, TextureViewDescriptor, TextureViewDimension,
    },
    solari::prelude::{RaytracingMesh3d, SolariLighting, SolariPlugins},
    transform::TransformSystems,
};

#[path = "temporal_denoise.rs"]
pub mod temporal_denoise;

#[derive(Clone)]
pub struct RestirLightingPlugin {
    pub inferred_building_lights: bool,
    /// Accumulate stable Solari pixels across frames with depth and color rejection.
    pub temporal_denoise: bool,
}

impl Default for RestirLightingPlugin {
    fn default() -> Self {
        Self {
            inferred_building_lights: true,
            temporal_denoise: true,
        }
    }
}

#[derive(Resource)]
struct LightingSettings {
    inferred_building_lights: bool,
}

#[derive(Resource)]
struct TemporalFilterSettings {
    enabled: bool,
}

#[derive(Resource)]
struct RendererMeter {
    started: Instant,
    last: Instant,
    frames: u64,
    window_frames: u64,
}

#[derive(Component)]
struct InferredFacadeLight;

impl Plugin for RestirLightingPlugin {
    fn build(&self, app: &mut App) {
        let temporal_denoise = self.temporal_denoise
            && std::env::var_os("FF_RESTIR_TEMPORAL").as_deref()
                != Some(std::ffi::OsStr::new("0"));
        app.add_plugins(SolariPlugins);
        if temporal_denoise {
            app.add_plugins(temporal_denoise::TemporalDenoisePlugin);
        }
        app
            .insert_resource(LightingSettings {
                inferred_building_lights: self.inferred_building_lights,
            })
            .insert_resource(TemporalFilterSettings {
                enabled: temporal_denoise,
            })
            .insert_resource(RendererMeter {
                started: Instant::now(),
                last: Instant::now(),
                frames: 0,
                window_frames: 0,
            })
            .add_systems(PostStartup, enable_camera)
            .add_systems(
                PostUpdate,
                (
                    prepare_raytracing_meshes,
                    attach_pc_skybox,
                    infer_facade_lights,
                )
                    .chain()
                    .after(TransformSystems::Propagate),
            )
            .add_systems(Last, report_frame_rate);
    }
}

fn enable_camera(
    mut commands: Commands,
    cameras: Query<(Entity, &Transform), With<Camera3d>>,
    settings: Res<TemporalFilterSettings>,
) {
    for (entity, transform) in &cameras {
        commands.entity(entity).insert((
            CameraMainTextureUsages::default().with(TextureUsages::STORAGE_BINDING),
            SolariLighting {
                restir: true,
                max_bounces: 3,
                ..default()
            },
            Msaa::Off,
        ));
        if settings.enabled {
            commands.entity(entity).insert(temporal_denoise::TemporalDenoise);
        }
        // Approximate diffuse city/sky spill with a broad frontal source until
        // a stage-authored environment light is available.
        commands.spawn((
            DirectionalLight {
                illuminance: 1600.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_rotation(transform.rotation),
        ));
    }
}

/// The PC sky atlas supplies a cubemap backdrop for Solari's depth-zero pixels.
fn attach_pc_skybox(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    art: Option<Res<crate::sky_visual::SkyArt>>,
    cameras: Query<(Entity, Option<&Skybox>), With<SolariLighting>>,
    mut backgrounds: Query<&mut Camera, With<crate::sky_visual::ScreenSpaceSkyCamera>>,
) {
    let Some(art) = art else { return; };
    if cameras.is_empty() { return; }
    let missing = cameras.iter().filter_map(|(entity, skybox)|skybox.is_none().then_some(entity)).collect::<Vec<_>>();
    if !missing.is_empty() {
        let Some(cube_pixels) = pc_sky_cubemap(art.rgba_pixels()) else { return; };
        let mut cube = Image::new(
            Extent3d { width: 256, height: 256, depth_or_array_layers: 6 },
            TextureDimension::D2, cube_pixels,
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            bevy::asset::RenderAssetUsages::all(),
        );
        cube.texture_view_descriptor = Some(TextureViewDescriptor {
            dimension: Some(TextureViewDimension::Cube), ..default()
        });
        let image = images.add(cube);
        for entity in missing {
            commands.entity(entity).insert(Skybox {
                image: Some(image.clone()), brightness: 1000.0, ..default()
            });
        }
        info!("Solari skybox initialized from original PC sky atlas");
    }
    // Solari owns the backdrop in this mode; the raster background pass
    // must not draw the same panorama again over its output.
    for mut camera in &mut backgrounds {
        if camera.is_active { camera.is_active = false; }
    }
}

/// The PC page contains two adjacent 256x128 skyline strips, stored one above
/// the other. Turn that horizontal panorama into a cubemap for Bevy's sky pass.
fn pc_sky_cubemap(atlas: &[u8]) -> Option<Vec<u8>> {
    if atlas.len() != 256 * 256 * 4 {
        return None;
    }
    let mut result = vec![0; 6 * 256 * 256 * 4];
    for face in 0..6 {
        for y in 0..256 {
            for x in 0..256 {
                let u = (x as f32 + 0.5) / 128.0 - 1.0;
                let v = (y as f32 + 0.5) / 128.0 - 1.0;
                let direction = match face {
                    0 => Vec3::new(1.0, -v, -u),
                    1 => Vec3::new(-1.0, -v, u),
                    2 => Vec3::new(u, 1.0, v),
                    3 => Vec3::new(u, -1.0, -v),
                    4 => Vec3::new(u, -v, 1.0),
                    _ => Vec3::new(-u, -v, -1.0),
                }
                .normalize();
                let longitude = direction.x.atan2(-direction.z);
                let panorama_x =
                    ((longitude / std::f32::consts::TAU + 0.5) * 2048.0).rem_euclid(512.0) as usize;
                let elevation = direction.y.asin();
                let panorama_y = ((0.20 - elevation) / 0.40 * 127.0).clamp(0.0, 127.0) as usize;
                let source_y = panorama_y + if panorama_x >= 256 { 128 } else { 0 };
                let source_x = panorama_x % 256;
                let source_offset = (source_y * 256 + source_x) * 4;
                let target_offset = ((face * 256 * 256) + (y * 256 + x)) * 4;
                result[target_offset..target_offset + 4]
                    .copy_from_slice(&atlas[source_offset..source_offset + 4]);
            }
        }
    }
    Some(result)
}

/// Solari needs U32 indices and tangents even when the raster mesh is non-indexed.
/// Animation may replace an asset in place, so compatibility is checked every frame.
fn prepare_raytracing_meshes(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    entities: Query<(
        Entity,
        &Mesh3d,
        &MeshMaterial3d<StandardMaterial>,
        Option<&RaytracingMesh3d>,
        Option<&ChildOf>,
    )>,
    cameras: Query<(), With<Camera3d>>,
) {
    let mut visited = HashSet::new();
    let mut lit_materials = HashSet::new();
    for (entity, handle, material_handle, ray_mesh, child_of) in &entities {
        if child_of.is_some_and(|parent| cameras.get(parent.parent()).is_ok()) {
            continue;
        }
        if lit_materials.insert(material_handle.0.id()) {
            let stage_baked = materials.get(&material_handle.0).is_some_and(|material| {
                material.cull_mode == Some(bevy::render::render_resource::Face::Front)
            });
            if stage_baked {
                let defer_stage = std::env::var_os("FF_RESTIR_TEST_DEFER_STAGE").as_deref()
                    == Some(std::ffi::OsStr::new("1"));
                if !defer_stage && materials.get(&material_handle.0).is_some_and(|material| {
                    material.opaque_render_method != bevy::material::OpaqueRendererMethod::Forward
                }) {
                    if let Some(mut material) = materials.get_mut(&material_handle.0) {
                        material.opaque_render_method =
                            bevy::material::OpaqueRendererMethod::Forward;
                    }
                }
            } else if let Some(mut material) = materials.get_mut(&material_handle.0) {
                // CPU-skinned actors do not supply previous per-vertex positions.
                // Solari's stochastic deferred actor shading visibly speckles
                // and cannot be reprojected safely; the forward pass keeps
                // their original textures stable while meshes still trace rays.
                material.opaque_render_method =
                    bevy::material::OpaqueRendererMethod::Forward;
                if material.unlit {
                    material.unlit = false;
                }
            }
        }
        if visited.insert(handle.0.id()) {
            let compatible = meshes.get(&handle.0).is_some_and(|mesh| {
                mesh.enable_raytracing
                    && matches!(mesh.indices(), Some(Indices::U32(_)))
                    && mesh.attribute(Mesh::ATTRIBUTE_TANGENT).is_some()
            });
            if compatible {
                // Shared meshes need conversion only once, while every entity
                // still needs its own RaytracingMesh3d component below.
            } else {
                let Some(mut mesh) = meshes.get_mut(&handle.0) else {
                    continue;
                };
                if mesh.primitive_topology() != bevy::mesh::PrimitiveTopology::TriangleList {
                    continue;
                }
                if mesh.attribute(Mesh::ATTRIBUTE_POSITION).is_none()
                    || mesh.attribute(Mesh::ATTRIBUTE_NORMAL).is_none()
                    || mesh.attribute(Mesh::ATTRIBUTE_UV_0).is_none()
                {
                    continue;
                }
                if mesh.indices().is_none() {
                    let count = mesh.count_vertices();
                    if count > u32::MAX as usize {
                        continue;
                    }
                    mesh.insert_indices(Indices::U32((0..count as u32).collect()));
                } else if let Some(Indices::U16(indices)) = mesh.indices() {
                    let indices = indices.iter().map(|&i| u32::from(i)).collect();
                    mesh.insert_indices(Indices::U32(indices));
                }
                if mesh.attribute(Mesh::ATTRIBUTE_TANGENT).is_none() {
                    if let Err(error) = mesh.generate_tangents() {
                        warn!("Solari skipped mesh {:?}: {error}", handle.0.id());
                        continue;
                    }
                }
                mesh.enable_raytracing = true;
            }
        }
        let ready = meshes
            .get(&handle.0)
            .is_some_and(|mesh| mesh.enable_raytracing);
        if ready && ray_mesh.is_none_or(|ray_mesh| ray_mesh.0 != handle.0) {
            commands
                .entity(entity)
                .insert(RaytracingMesh3d(handle.0.clone()));
        }
    }
}

fn infer_facade_lights(
    mut commands: Commands,
    settings: Res<LightingSettings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    candidates: Query<
        (
            &Mesh3d,
            &MeshMaterial3d<StandardMaterial>,
            &GlobalTransform,
            Option<&ChildOf>,
        ),
        Without<InferredFacadeLight>,
    >,
    cameras: Query<(), With<Camera3d>>,
    existing: Query<Entity, With<InferredFacadeLight>>,
) {
    if !settings.inferred_building_lights || !existing.is_empty() {
        return;
    }
    // Placement comes from the stage mesh bounds, not from hard-coded level coordinates.
    // The small emissive quads stand in for lit windows until an authored light layer exists.
    let mut centers = Vec::new();
    for (mesh_handle, material_handle, transform, child_of) in &candidates {
        if child_of.is_some_and(|parent| cameras.get(parent.parent()).is_ok()) {
            continue;
        }
        let (Some(mesh), Some(material)) = (
            meshes.get(&mesh_handle.0),
            materials.get(&material_handle.0),
        ) else {
            continue;
        };
        if material.base_color_texture.is_none() {
            continue;
        }
        let Some(VertexAttributeValues::Float32x3(points)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            continue;
        };
        if points.is_empty() {
            continue;
        }
        let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for point in points {
            let p = Vec3::from_array(*point);
            lo = lo.min(p);
            hi = hi.max(p);
        }
        let size = hi - lo;
        if size.y < 2.5 || size.x.max(size.z) < 2.5 {
            continue;
        }
        let local = Vec3::new((lo.x + hi.x) * 0.5, lo.y + size.y * 0.55, hi.z + 0.03);
        let world = transform.transform_point(local);
        if world.is_finite() && centers.iter().all(|p: &Vec3| p.distance(world) > 1.5) {
            centers.push(world);
        }
        if centers.len() >= 12 {
            break;
        }
    }
    info!(
        "Solari inferred {} facade emitters from stage mesh bounds: {:?}",
        centers.len(),
        centers
    );
    if centers.is_empty() {
        return;
    }
    let warm = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.73, 0.42),
        emissive: LinearRgba::rgb(9.0, 4.5, 1.6),
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let proxy = meshes.add(Plane3d::default().mesh().size(0.35, 0.25));
    for position in centers {
        // The emitter is a tiny rectangle, kept distinct from stage geometry so it can
        // later be replaced by authored fixtures or a mod-provided lighting layer.
        commands.spawn((
            InferredFacadeLight,
            Mesh3d(proxy.clone()),
            MeshMaterial3d(warm.clone()),
            Transform::from_translation(position)
                .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
        ));
    }
}

fn report_frame_rate(mut meter: ResMut<RendererMeter>) {
    meter.frames += 1;
    meter.window_frames += 1;
    let window = meter.last.elapsed();
    if window < Duration::from_secs(5) {
        return;
    }
    let secs = meter.started.elapsed().as_secs_f64();
    let window_secs = window.as_secs_f64();
    info!(
        "Solari ReSTIR frames={} wall_seconds={secs:.2} window_app_fps={:.1} window_app_ms={:.2} cumulative_app_fps={:.1}",
        meter.frames,
        meter.window_frames as f64 / window_secs,
        1000.0 * window_secs / meter.window_frames as f64,
        meter.frames as f64 / secs
    );
    meter.last = Instant::now();
    meter.window_frames = 0;
}
