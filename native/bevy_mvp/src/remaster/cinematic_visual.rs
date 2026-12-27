//!Disposable native mesh projection for fully resolved cinematic draw requests.
//!The host supplies source callback matrices, camera and visibility; this owns
//!neither cinematic time nor a second scene simulation. Terrain/sky/effects are
//!separate required host services, never replaced by a fabricated floor.
use super::cinematic_projection::{CinematicMaterial, SourceDistanceProjection};
use crate::{camera_heading::CameraPose, cinematic_assets::NativeCinematicAssets};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, Face, TextureDimension, TextureFormat},
};
use fighting_force_pc_core::pc_scene_matrix::SceneMatrix;
use std::collections::BTreeMap;

pub(crate) struct CinematicModelDraw {
    pub model: i32,
    pub matrix: SceneMatrix,
    pub tint: [u8; 4],
    pub depth_bias: f32,
}
///Source distance units are distinct from wgpu raster depth-bias units.
pub(crate) struct CinematicSourceModelDraw<'a> {
    pub model: i32,
    pub world_matrix: SceneMatrix,
    pub vertex_colors: &'a [u32],
    pub source_depth_bias: i32,
}

pub(crate) fn publish_source(
    world: &mut World,
    camera: Entity,
    pose: CameraPose,
    draws: &[CinematicSourceModelDraw<'_>],
) -> Result<(), String> {
    publish_source_fog(world, camera, pose, draws, &vec![None; draws.len()], None)
}
/// Specular words in original MOD order. Fog color is an explicit enabled
/// device state; missing words with enabled fog are rejected before mutation.
pub(crate) fn publish_source_fog(
    world: &mut World,
    camera: Entity,
    pose: CameraPose,
    draws: &[CinematicSourceModelDraw<'_>],
    specular: &[Option<&[u32]>],
    fog_rgb: Option<u32>,
) -> Result<(), String> {
    let mut native = Vec::with_capacity(draws.len());
    let mut colors = Vec::with_capacity(draws.len());
    for draw in draws {
        native.push(CinematicModelDraw {
            model: draw.model,
            matrix: draw.world_matrix,
            tint: [255; 4],
            depth_bias: 0.0,
        });
        colors.push(Some(draw.vertex_colors));
    }
    publish_with_projection(
        world,
        camera,
        pose,
        &native,
        &colors,
        &draws
            .iter()
            .map(|draw| draw.source_depth_bias)
            .collect::<Vec<_>>(),
        specular,
        fog_rgb,
    )
}

pub(crate) struct PreparedCinematicModels {
    meshes: BTreeMap<i32, Vec<(Mesh, bool)>>,
    image: Image,
    source_indices: BTreeMap<i32, Vec<Vec<usize>>>,
    source_vertex_counts: BTreeMap<i32, usize>,
}
#[derive(Component)]
struct CinematicModelView;
#[derive(Resource)]
struct CinematicModels {
    meshes: BTreeMap<i32, Vec<(Handle<Mesh>, bool)>>,
    image: Handle<Image>,
    materials: BTreeMap<([u8; 4], u32, bool, i32, Option<u32>, u32), Handle<CinematicMaterial>>,
    views: Vec<Entity>,
    source_indices: BTreeMap<i32, Vec<Vec<usize>>>,
    source_vertex_counts: BTreeMap<i32, usize>,
    colored_meshes: Vec<Option<(Handle<Mesh>, bevy::asset::AssetId<Mesh>)>>,
}
fn stores(world: &World) -> Result<(), String> {
    if !world.contains_resource::<Assets<Mesh>>()
        || !world.contains_resource::<Assets<CinematicMaterial>>()
        || !world.contains_resource::<Assets<Image>>()
    {
        return Err(
            "cinematic model projection needs Mesh, StandardMaterial and Image stores".into(),
        );
    }
    Ok(())
}
impl PreparedCinematicModels {
    ///CPU preparation is fallible and allocates no handles/entities. Descriptor
    ///bases and source color key follow the shared numbered-stage converter.
    pub(crate) fn prepare(assets: &NativeCinematicAssets) -> Result<Self, String> {
        Self::prepare_resources(crate::cinematic_render_resources::SceneRenderResources::from_ending(assets))
    }
    pub(crate) fn prepare_resources(assets: crate::cinematic_render_resources::SceneRenderResources<'_>) -> Result<Self,String>{
        assets.validate_identity()?;
        let pages = (0..14)
            .map(|i| {
                assets
                    .textures
                    .source_page(i)
                    .map(|p| p.to_vec())
                    .ok_or_else(|| format!("cinematic PDT page{i} absent"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut pixels = crate::stage_scene_mesh::source_page_atlas(&pages)?;
        for pixel in pixels.chunks_exact_mut(4) {
            if pixel[..3] == [0, 0, 0] {
                pixel[3] = 0;
            }
        }
        let image = Image::new(
            Extent3d {
                width: 1024,
                height: 1024,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            pixels,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        let mut meshes = BTreeMap::new();
        let mut source_indices = BTreeMap::new();
        let mut source_vertex_counts = BTreeMap::new();
        for (model, geometry) in assets.models.iter() {
            //424ED0 enables source alpha only for descriptor flags&3 !=0.
            //Split those faces: one blended windshield must not make the entire
            //aircraft translucent, and opaque faces ignore vertex alpha.
            let mut groups = [Vec::new(), Vec::new()];
            for face in geometry.faces.iter().filter(|face| !face.line) {
                let Some(index) = usize::try_from(face.descriptor_index)
                    .ok()
                    .and_then(|v| v.checked_sub(256))
                else {
                    continue;
                };
                let descriptor = assets
                    .textures
                    .descriptors
                    .get(index)
                    .ok_or("cinematic face descriptor absent")?;
                groups[usize::from(descriptor.flags & 3 != 0)].push(face.clone());
            }
            let mut parts = Vec::new();
            let mut mappings = Vec::new();
            for (index, faces) in groups.into_iter().enumerate() {
                if faces.is_empty() {
                    continue;
                }
                let mut indices = Vec::new();
                for face in &faces {
                    for winding in [[0, 1, 2, 0, 2, 3]]
                        .into_iter()
                        .chain((face.flags & 1 != 0).then_some([0, 2, 1, 0, 3, 2]))
                    {
                        indices.extend(winding.map(|corner| usize::from(face.indices[corner])));
                    }
                }
                mappings.push(indices);
                let part = fighting_force_pc_core::pc_mod_faces::ModGeometry {
                    vertices: geometry.vertices.clone(),
                    faces,
                };
                parts.push((
                    crate::stage_scene_mesh::model_mesh(&part, &assets.textures.descriptors, 256)?,
                    index != 0,
                ));
            }
            meshes.insert(model, parts);
            source_indices.insert(model, mappings);
            source_vertex_counts.insert(model, geometry.vertices.len());
        }
        Ok(Self {
            meshes,
            image,
            source_indices,
            source_vertex_counts,
        })
    }
    ///Install only after all service preflights. Replacing this projection frees
    ///only its own views/assets, preserving gameplay actors, UI and checkpoints.
    pub(crate) fn install(self, world: &mut World) -> Result<(), String> {
        stores(world)?;
        release(world)?;
        let meshes = self
            .meshes
            .into_iter()
            .map(|(id, parts)| {
                (
                    id,
                    parts
                        .into_iter()
                        .map(|(mesh, blend)| {
                            (world.resource_mut::<Assets<Mesh>>().add(mesh), blend)
                        })
                        .collect(),
                )
            })
            .collect();
        let image = world.resource_mut::<Assets<Image>>().add(self.image);
        world.insert_resource(CinematicModels {
            meshes,
            image,
            materials: BTreeMap::new(),
            views: Vec::new(),
            source_indices: self.source_indices,
            source_vertex_counts: self.source_vertex_counts,
            colored_meshes: Vec::new(),
        });
        Ok(())
    }
}
///Publish an already resolved complete model submission batch. Missing meshes
///or invalid matrices leave the previous camera and batch untouched. Special
///aircraft/rotor/light callbacks must be resolved by their source-backed host.
pub(crate) fn publish(
    world: &mut World,
    camera: Entity,
    pose: CameraPose,
    draws: &[CinematicModelDraw],
) -> Result<(), String> {
    publish_colored(world, camera, pose, draws, &vec![None; draws.len()])
}
///Original-MOD-indexed packed ARGB follows each draw. All colors are validated
///before replacing camera/entities. Geometry and UV templates remain shared.
pub(crate) fn publish_colored(
    world: &mut World,
    camera: Entity,
    pose: CameraPose,
    draws: &[CinematicModelDraw],
    colors: &[Option<&[u32]>],
) -> Result<(), String> {
    publish_with_projection(
        world,
        camera,
        pose,
        draws,
        colors,
        &vec![0; draws.len()],
        &vec![None; draws.len()],
        None,
    )
}
fn publish_with_projection(
    world: &mut World,
    camera: Entity,
    pose: CameraPose,
    draws: &[CinematicModelDraw],
    colors: &[Option<&[u32]>],
    source_biases: &[i32],
    specular: &[Option<&[u32]>],
    fog_rgb: Option<u32>,
) -> Result<(), String> {
    if specular.len() != draws.len() || (fog_rgb.is_some() && specular.iter().any(Option::is_none))
    {
        return Err("source hardware fog requires one specular stream per draw".into());
    }
    if source_biases.len() != draws.len() {
        return Err("cinematic bias count differs".into());
    }
    let source_depth_scale = match world.get::<Projection>(camera) {
        Some(Projection::Perspective(_)) => None,
        Some(Projection::Custom(projection)) => {
            let projection = projection
                .get::<crate::source_camera_projection::SourcePerspectiveProjection>()
                .ok_or(
                    "cinematic custom projection is not the validated source perspective type",
                )?;
            projection.validate()?;
            Some(projection.source_depth_scale())
        }
        _ => return Err("cinematic source projection requires a perspective camera".into()),
    };
    if colors.len() != draws.len() {
        return Err("cinematic colors do not match draw count".into());
    }
    let camera_layers=world.get::<bevy::camera::visibility::RenderLayers>(camera).cloned().unwrap_or_default();
    stores(world)?;
    if world.get::<Transform>(camera).is_none() {
        return Err("cinematic camera transform missing".into());
    }
    let state = world
        .get_resource::<CinematicModels>()
        .ok_or("cinematic model assets not installed")?;
    let mut batch = Vec::with_capacity(draws.len());
    for (draw_index, draw) in draws.iter().enumerate() {
        let parts = state
            .meshes
            .get(&draw.model)
            .ok_or_else(|| format!("cinematic model{:x} not prepared", draw.model))?;
        if !draw.depth_bias.is_finite() || !draw.matrix.0.iter().flatten().all(|v| v.is_finite()) {
            return Err("cinematic matrix has nonfinite values".into());
        }
        // A rank0/1 affine maps every triangle to a point/line. Source age0
        // effects legitimately submit this. Avoid singular TRS decomposition;
        // their source acceptance/light feedback already happened upstream.
        let collapsed = has_no_triangle_area(draw.matrix);
        let transform = if collapsed {
            Transform::IDENTITY
        } else {
            crate::stage_scene_visual::source_matrix_transform(draw.matrix)
        };
        if !transform.translation.is_finite()
            || !transform.rotation.is_finite()
            || !transform.scale.is_finite()
        {
            return Err("cinematic matrix cannot form a finite native transform".into());
        }
        if let Some(colors) = colors[draw_index] {
            if colors.len() != state.source_vertex_counts[&draw.model] {
                return Err(
                    "cinematic source color count differs from original MOD vertices".into(),
                );
            }
        }
        if let Some(words) = specular[draw_index] {
            if words.len() != state.source_vertex_counts[&draw.model] {
                return Err(
                    "cinematic source specular count differs from original MOD vertices".into(),
                );
            }
        }
        if collapsed {
            continue;
        }
        for (part_index, (mesh, blend)) in parts.iter().enumerate() {
            let fog = specular[draw_index].map(|words| {
                state.source_indices[&draw.model][part_index]
                    .iter()
                    .map(|&index| [(words[index] >> 24) as f32 / 255., 0.])
                    .collect::<Vec<_>>()
            });
            let expanded = colors[draw_index].map(|colors| {
                state.source_indices[&draw.model][part_index]
                    .iter()
                    .map(|&index| {
                        let color = colors[index];
                        [
                            ((color >> 16) & 255) as f32 / 255.,
                            ((color >> 8) & 255) as f32 / 255.,
                            (color & 255) as f32 / 255.,
                            if *blend {
                                (color >> 24) as f32 / 255.
                            } else {
                                1.
                            },
                        ]
                    })
                    .collect::<Vec<_>>()
            });
            batch.push((
                mesh.clone(),
                transform,
                (
                    draw.tint,
                    draw.depth_bias.to_bits(),
                    *blend,
                    source_biases[draw_index],
                    fog_rgb,
                    source_depth_scale.unwrap_or(0.).to_bits(),
                ),
                expanded,
                fog,
            ));
        }
    }
    if state
        .views
        .iter()
        .any(|e| world.get::<CinematicModelView>(*e).is_none())
    {
        return Err("cinematic model view ownership was changed externally".into());
    }
    let mesh_assets = world.resource::<Assets<Mesh>>();
    if state
        .colored_meshes
        .iter()
        .flatten()
        .any(|(mesh, _)| mesh_assets.get(mesh).is_none())
        || batch
            .iter()
            .any(|(mesh, ..)| mesh_assets.get(mesh).is_none())
    {
        return Err("cinematic mesh owner lost an installed allocation".into());
    }
    let mut state = world.remove_resource::<CinematicModels>().unwrap();
    *world.get_mut::<Transform>(camera).unwrap() = crate::presentation::source_camera_pose(pose);
    let visible_count = batch.len();
    for (index, (template, transform, key, colors, fog)) in batch.into_iter().enumerate() {
        if state.colored_meshes.len() <= index {
            state.colored_meshes.resize_with(index + 1, || None);
        }
        let mesh = if colors.is_some() || fog.is_some() {
            let mut assets = world.resource_mut::<Assets<Mesh>>();
            let entry = &mut state.colored_meshes[index];
            let handle = if let Some((handle, base)) = entry {
                if *base != template.id() {
                    let replacement = assets.get(&template).unwrap().clone();
                    *assets.get_mut(&*handle).unwrap() = replacement;
                    *base = template.id();
                }
                handle.clone()
            } else {
                let copy = assets.get(&template).unwrap().clone();
                let handle = assets.add(copy);
                *entry = Some((handle.clone(), template.id()));
                handle
            };
            let mut owned = assets.get_mut(&handle).unwrap();
            if let Some(colors) = colors {
                owned.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
            }
            if let Some(fog) = fog {
                owned.insert_attribute(Mesh::ATTRIBUTE_UV_1, fog);
            } else {
                owned.remove_attribute(Mesh::ATTRIBUTE_UV_1);
            }
            handle
        } else {
            template
        };
        let material = state
            .materials
            .entry(key)
            .or_insert_with(|| {
                let c = key.0.map(|v| f32::from(v) / 255.0);
                world
                    .resource_mut::<Assets<CinematicMaterial>>()
                    .add(CinematicMaterial {
                        base: StandardMaterial {
                            base_color_texture: Some(state.image.clone()),
                            base_color: Color::srgba(
                                c[0],
                                c[1],
                                c[2],
                                if key.2 { c[3] } else { 1.0 },
                            ),
                            alpha_mode: if key.2 {
                                AlphaMode::Blend
                            } else {
                                AlphaMode::Mask(0.5)
                            },
                            depth_bias: f32::from_bits(key.1),
                            unlit: true,
                            fog_enabled: false,
                            cull_mode: Some(Face::Front),
                            ..default()
                        },
                        extension: SourceDistanceProjection::from_source_units(key.3)
                            .with_fog(key.4)
                            .with_source_depth_scale((key.5 != 0).then(|| f32::from_bits(key.5))),
                    })
            })
            .clone();
        if let Some(entity) = state.views.get(index) {
            world.entity_mut(*entity).insert((
                Mesh3d(mesh),
                MeshMaterial3d(material),
                transform,
                Visibility::Visible,
                camera_layers.clone(),
                bevy::camera::visibility::NoFrustumCulling,
            ));
        } else {
            let entity = world
                .spawn((
                    CinematicModelView,
                    Mesh3d(mesh),
                    MeshMaterial3d(material),
                    transform,
                    Visibility::Visible,
                    camera_layers.clone(),
                    bevy::camera::visibility::NoFrustumCulling,
                ))
                .id();
            state.views.push(entity);
        }
    }
    for entity in state.views.iter().skip(visible_count) {
        world.entity_mut(*entity).insert(Visibility::Hidden);
    }
    world.insert_resource(state);
    Ok(())
}
pub(crate) fn validate_release(world:&World)->Result<(),String>{
    if !world.contains_resource::<CinematicModels>(){return Ok(())}
    stores(world)?;
    let owner=world.resource::<CinematicModels>();
    if owner.views.iter().any(|&e|world.get::<CinematicModelView>(e).is_none()){return Err("cinematic model projection owner changed before release".into());}
    let meshes=world.resource::<Assets<Mesh>>();let materials=world.resource::<Assets<CinematicMaterial>>();
    if owner.colored_meshes.iter().flatten().any(|(h,_)|meshes.get(h).is_none()) || owner.meshes.values().flatten().any(|(h,_)|meshes.get(h).is_none()) || owner.materials.values().any(|h|materials.get(h).is_none()) || world.resource::<Assets<Image>>().get(&owner.image).is_none(){return Err("cinematic model owned asset missing before release".into());}
    Ok(())
}
pub(crate) fn publish_release(world:&mut World){
    if !world.contains_resource::<CinematicModels>(){return}

    let old = world.remove_resource::<CinematicModels>().unwrap();
    for entity in old.views {
        if let Ok(entity) = world.get_entity_mut(entity) {
            entity.despawn();
        }
    }
    for (mesh, _) in old.colored_meshes.into_iter().flatten() {
        world.resource_mut::<Assets<Mesh>>().remove(mesh.id());
    }
    for parts in old.meshes.into_values() {
        for (mesh, _) in parts {
            world.resource_mut::<Assets<Mesh>>().remove(mesh.id());
        }
    }
    for material in old.materials.into_values() {
        world
            .resource_mut::<Assets<CinematicMaterial>>()
            .remove(material.id());
    }
    world.resource_mut::<Assets<Image>>().remove(old.image.id());
}
pub(crate) fn release(world:&mut World)->Result<(),String>{validate_release(world)?;publish_release(world);Ok(())}


///Read-only shared owner check for render adapters before they touch cameras.
pub(crate) fn preflight_source_model(
    world: &World,
    camera: Entity,
    model: i32,
    vertex_count: usize,
) -> Result<(), String> {
    stores(world)?;
    match world.get::<Projection>(camera) {
        Some(Projection::Perspective(_)) => {}
        Some(Projection::Custom(p)) => p
            .get::<crate::source_camera_projection::SourcePerspectiveProjection>()
            .ok_or("unsupported custom source projection")?
            .validate()?,
        _ => return Err("source model requires an explicit perspective projection".into()),
    }
    if world.get::<Transform>(camera).is_none() {
        return Err("source model camera transform absent".into());
    }
    let owner = world
        .get_resource::<CinematicModels>()
        .ok_or("cinematic model owner absent")?;
    let parts = owner
        .meshes
        .get(&model)
        .ok_or("required source model is not installed")?;
    if owner.source_vertex_counts.get(&model) != Some(&vertex_count) {
        return Err("source model original vertex count differs".into());
    }
    let meshes = world.resource::<Assets<Mesh>>();
    if parts.iter().any(|(h, _)| meshes.get(h).is_none())
        || owner
            .colored_meshes
            .iter()
            .flatten()
            .any(|(h, _)| meshes.get(h).is_none())
        || world
            .resource::<Assets<Image>>()
            .get(&owner.image)
            .is_none()
        || owner.materials.values().any(|h| {
            world
                .resource::<Assets<CinematicMaterial>>()
                .get(h)
                .is_none()
        })
        || owner
            .views
            .iter()
            .any(|&e| world.get::<CinematicModelView>(e).is_none())
    {
        return Err("cinematic source model allocation/ownership lost".into());
    }
    Ok(())
}
///Hide the shared scene batch without releasing reusable model templates.
///The phase host must release a newspaper lease before publishing its successor.
pub(crate) fn validate_clear_published(world:&World)->Result<(),String>{
    stores(world)?;
    let views = world
        .get_resource::<CinematicModels>()
        .ok_or("cinematic model owner absent")?
        .views
        .clone();
    if views
        .iter()
        .any(|&e| world.get::<CinematicModelView>(e).is_none())
    {
        return Err("cinematic model view owner changed".into());
    }
    Ok(())
}
pub(crate) fn publish_clear_published(world:&mut World){
    let views=world.resource::<CinematicModels>().views.clone();
    for e in views {
        world.entity_mut(e).insert(Visibility::Hidden);
    }
}
pub(crate) fn clear_published(world:&mut World)->Result<(),String>{validate_clear_published(world)?;publish_clear_published(world);Ok(())}

/// Exact algebraic rank<=1 test, in f64 to avoid f32 product underflow.
/// Do not skip rank2: singular planar transforms can still produce pixels.
fn has_no_triangle_area(matrix: SceneMatrix) -> bool {
    let columns: [[f64; 3]; 3] =
        std::array::from_fn(|c| std::array::from_fn(|r| f64::from(matrix.0[r][c])));
    [(0, 1), (0, 2), (1, 2)].into_iter().all(|(a, b)| {
        let a = columns[a];
        let b = columns[b];
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
        .into_iter()
        .all(|v| v == 0.)
    })
}

///Read-only ownership guard for atomic cinematic entry.
pub(crate) fn installed(world:&World)->bool{world.contains_resource::<CinematicModels>()}

///Named cinematic owner relocation, never an arbitrary ECS/resource transfer.
pub(crate) struct DetachedCinematicModels(CinematicModels);
impl DetachedCinematicModels {
    pub(crate) fn take(scratch:&mut World,assets:&crate::cinematic_native_backend::transfer_assets::CachedCinematicAssets)->Result<Self,String>{
        let owner=scratch.get_resource::<CinematicModels>().ok_or("scratch cinematic models missing")?;
        for parts in owner.meshes.values(){for (h,_) in parts{assets.require_mesh(h)?;}}
        for h in owner.materials.values(){assets.require_material(h)?;}
        assets.require_image(&owner.image)?;
        for (h,base) in owner.colored_meshes.iter().flatten(){assets.require_mesh(h)?;assets.require_mesh_id(*base)?;}
        if owner.views.iter().any(|&e|scratch.get::<CinematicModelView>(e).is_none()){return Err("scratch cinematic model view missing".into());}
        Ok(Self(scratch.remove_resource::<CinematicModels>().unwrap()))
    }
    pub(crate) fn entities(&self)->impl Iterator<Item=Entity>+'_ {self.0.views.iter().copied()}
    pub(crate) fn publish(mut self,world:&mut World,assets:&crate::cinematic_native_backend::transfer_assets::CinematicAssetMap,entities:&crate::cinematic_native_backend::transfer_assets::CinematicEntityMap){
        for parts in self.0.meshes.values_mut(){for (h,_) in parts{*h=assets.mesh(h);}}
        for h in self.0.materials.values_mut(){*h=assets.material(h);}
        self.0.image=assets.image(&self.0.image);
        for (h,base) in self.0.colored_meshes.iter_mut().flatten(){*h=assets.mesh(h);*base=assets.mesh_id(*base);}
        for e in &mut self.0.views{*e=entities.entity(*e);world.entity_mut(*e).insert(CinematicModelView);}
        world.insert_resource(self.0);
    }
}

pub(crate) fn owns_projection_entity(world:&World,entity:Entity)->bool{world.get_resource::<CinematicModels>().is_some_and(|owner|owner.views.contains(&entity))}
