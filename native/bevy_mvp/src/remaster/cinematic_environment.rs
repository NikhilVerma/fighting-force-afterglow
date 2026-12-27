//! Owned C9/C11 background presentation: 441720 -> 447a10 -> 447140/423ea0.
//! The cinematic host supplies its source snapshot; no independent clock or
//! campaign StageId, gameplay camera resource, or fabricated floor is involved.
use super::{
    camera_heading::CameraPose,
    cinematic_assets::{Cinematic, NativeCinematicAssets},
    sky_visual::lift_packet_mesh,
};
use crate::cinematic_projection::{CinematicMaterial, SourceDistanceProjection};
use bevy::{
    asset::RenderAssetUsages,
    camera::{ScalingMode, visibility::RenderLayers},
    prelude::*,
    render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
};
use fighting_force_pc_core::{
    pc_assets::pc_rgb555_rgba,
    pc_background_packet::sky_horizon,
    pc_model_vertices::ModelVertexView,
    pc_sky_recipe,
    pc_stage72_sky::Layer,
    pc_terrain_descriptors,
    pc_terrain_faces::{self, TerrainCamera},
    pc_terrain_projection,
};

/// Parameters are source render state, not presentation tuning defaults.
#[derive(Clone, Copy)]
pub(crate) struct EnvironmentFrame {
    pub pose: CameraPose,
    pub tick: usize,
    pub view: ModelVertexView,
    pub shade_start: f32,
    pub shade_shift: u8,
    pub optional_fog: bool,
    pub flat_color: u32,
    ///Actual44DD00 capability/config outcome; None means46BC60=0.
    pub hardware_fog_color: Option<u32>,
}
#[derive(Clone)]
struct EnvironmentSource {
    source_stage_index: u8,
    tiles: [i16; 4096],
    gradient: u32,
    exe: Vec<u8>,
}
pub(crate) struct PreparedCinematicEnvironment {
    source: EnvironmentSource,
    terrain: Image,
    sky: Image,
}
#[derive(Resource)]
struct CinematicEnvironment {
    source: EnvironmentSource,
    main: Entity,
    original_clear: ClearColorConfig,
    entities: Vec<Entity>,
    terrain_entity: Entity,
    meshes: Vec<Handle<Mesh>>,
    terrain_mesh: Handle<Mesh>,
    sky_meshes: Vec<(Layer, Handle<Mesh>)>,
    materials: Vec<Handle<CinematicMaterial>>,
    sky_materials: Vec<Handle<ColorMaterial>>,
    images: Vec<Handle<Image>>,
}
fn stores(world: &World) -> Result<(), String> {
    if !world.contains_resource::<Assets<Mesh>>()
        || !world.contains_resource::<Assets<Image>>()
        || !world.contains_resource::<Assets<CinematicMaterial>>()
        || !world.contains_resource::<Assets<ColorMaterial>>()
    {
        return Err(
            "cinematic environment requires complete native mesh/image/3D/2D material stores"
                .into(),
        );
    }
    Ok(())
}
fn image(words: &[u16]) -> Result<Image, String> {
    if words.len() != 65536 {
        return Err("cinematic atlas must contain 65536 RGB555 words".into());
    }
    let pixels = words
        .iter()
        .flat_map(|&w| {
            let mut p = pc_rgb555_rgba(w);
            p[3] = 255;
            p
        })
        .collect();
    Ok(Image::new(
        Extent3d {
            width: 256,
            height: 256,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ))
}
impl PreparedCinematicEnvironment {
    pub(crate) fn prepare(
        world: &World,
        assets: &NativeCinematicAssets,
        exe: &[u8],
    ) -> Result<Self, String> {
        Self::prepare_resources(world,crate::cinematic_render_resources::SceneRenderResources::from_ending(assets),exe)
    }
    pub(crate) fn prepare_resources(world:&World,assets:crate::cinematic_render_resources::SceneRenderResources<'_>,exe:&[u8])->Result<Self,String>{
        stores(world)?;
        let source_stage_index=assets.validate_identity()?;
        for &tile in assets.terrain_tiles {
            if tile >= 256 {
                return Err(format!(
                    "cinematic terrain descriptor {tile} outside source prefix"
                ));
            }
        }
        let first = *assets.sky.first().ok_or("cinematic sky empty")? as u32;
        let gradient = ((first & 0x3e0 | (first & 0x1f) << 13) << 6) | ((first >> 7) & 0xf8);
        // Validate the source lookup tables while still entirely CPU-owned.
        pc_terrain_projection::terrain_matrix(exe, [0, 0], [0; 3]).map_err(str::to_owned)?;
        Ok(Self {
            source: EnvironmentSource {
                source_stage_index,
                tiles: *assets.terrain_tiles,
                gradient,
                exe: exe.to_vec(),
            },
            terrain: image(&assets.terrain)?,
            sky: image(&assets.sky)?,
        })
    }
    pub(crate) fn apply(
        self,
        world: &mut World,
        main: Entity,
        frame: EnvironmentFrame,
    ) -> Result<(), String> {
        stores(world)?;
        let camera = world
            .get::<Camera>(main)
            .ok_or("cinematic environment needs its actual camera")?;
        let viewport=camera.viewport.clone();
        let order = camera
            .order
            .checked_sub(1)
            .ok_or("cinematic camera order underflow")?;
        let clear = world
            .get_resource::<CinematicEnvironment>()
            .filter(|old| old.main == main)
            .map_or_else(
                || camera.clear_color.clone(),
                |old| old.original_clear.clone(),
            );
        let target = world
            .get::<bevy::camera::RenderTarget>(main)
            .cloned()
            .unwrap_or_default();
        let hdr = world.get::<bevy::camera::Hdr>(main).is_some();
        let camera_layers=world.get::<RenderLayers>(main).cloned().unwrap_or_default();
        let (terrain, sky) = frame_meshes(&self.source, frame)?;
        // Allocate the replacement only after all fallible source validation.
        let terrain_image = world.resource_mut::<Assets<Image>>().add(self.terrain);
        let sky_image = world.resource_mut::<Assets<Image>>().add(self.sky);
        let material = world
            .resource_mut::<Assets<CinematicMaterial>>()
            .add(CinematicMaterial {
                base: StandardMaterial {
                    base_color_texture: Some(terrain_image.clone()),
                    unlit: true,
                    cull_mode: None,
                    fog_enabled: false,
                    ..default()
                },
                extension: SourceDistanceProjection::terrain_with_fog(frame.hardware_fog_color),
            });
        let textured = world
            .resource_mut::<Assets<ColorMaterial>>()
            .add(ColorMaterial::from(sky_image.clone()));
        let solid = world
            .resource_mut::<Assets<ColorMaterial>>()
            .add(ColorMaterial::default());
        let terrain_mesh = world.resource_mut::<Assets<Mesh>>().add(terrain);
        let sky_meshes = sky
            .into_iter()
            .map(|(layer, mesh)| (layer, world.resource_mut::<Assets<Mesh>>().add(mesh)))
            .collect::<Vec<_>>();
        release(world);
        world
            .get_mut::<Camera>(main)
            .expect("validated cinematic camera")
            .clear_color = ClearColorConfig::None;
        let terrain_entity = world
            .spawn((
                bevy::camera::visibility::NoFrustumCulling,
                camera_layers.clone(),
                Mesh3d(terrain_mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::default(),
                if terrain_visible_index(self.source.source_stage_index, frame.tick) {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
            ))
            .id();
        let background = world
            .spawn((
                Camera2d,
                Camera {
                    order,
                    viewport,
                    clear_color: ClearColorConfig::Custom(Color::BLACK),
                    ..default()
                },
                Projection::Orthographic(OrthographicProjection {
                    scaling_mode: ScalingMode::Fixed {
                        width: 960.,
                        height: 600.,
                    },
                    ..OrthographicProjection::default_2d()
                }),
                target,
                bevy::core_pipeline::tonemapping::Tonemapping::None,
                bevy::core_pipeline::tonemapping::DebandDither::Disabled,
                Msaa::Off,
                camera_layers.clone(),
            ))
            .id();
        if hdr {
            world.entity_mut(background).insert(bevy::camera::Hdr);
        }
        let mut entities = vec![terrain_entity, background];
        for (layer, mesh) in &sky_meshes {
            entities.push(
                world
                    .spawn((
                        Mesh2d(mesh.clone()),
                        MeshMaterial2d(if *layer == Layer::Texture {
                            textured.clone()
                        } else {
                            solid.clone()
                        }),
                        Transform::from_xyz(0., 0., if *layer == Layer::Texture { 1. } else { 0. }),
                        camera_layers.clone(),
                    ))
                    .id(),
            );
        }
        let meshes = std::iter::once(terrain_mesh.clone())
            .chain(sky_meshes.iter().map(|(_, m)| m.clone()))
            .collect();
        world.insert_resource(CinematicEnvironment {
            source: self.source,
            main,
            original_clear: clear,
            entities,
            terrain_entity,
            meshes,
            terrain_mesh,
            sky_meshes,
            materials: vec![material],
            sky_materials: vec![textured, solid],
            images: vec![terrain_image, sky_image],
        });
        Ok(())
    }
}
pub(crate) fn terrain_visible(kind: Cinematic, tick: usize) -> bool {
    terrain_visible_index(kind.index() as u8,tick)
}
fn terrain_visible_index(index:u8,tick:usize)->bool{
    index != 34 || tick <= 300
}
/// Rebuild from one published source frame. Never advances playback itself.
pub(crate) fn publish(world: &mut World, frame: EnvironmentFrame) -> Result<(), String> {
    stores(world)?;
    let owner = world
        .get_resource::<CinematicEnvironment>()
        .ok_or("cinematic environment owner absent")?;
    if world.get::<Camera>(owner.main).is_none() {
        return Err("cinematic environment camera removed before release".into());
    }
    let (terrain, sky) = frame_meshes(&owner.source, frame)?;
    let entity = owner.terrain_entity;
    let visible = terrain_visible_index(owner.source.source_stage_index, frame.tick);
    let terrain_handle = owner.terrain_mesh.clone();
    if world.get::<Visibility>(entity).is_none() {
        return Err("cinematic terrain entity missing".into());
    }
    let handles = owner.sky_meshes.clone();
    let material = owner
        .materials
        .first()
        .ok_or("cinematic terrain material owner absent")?
        .clone();
    if world
        .resource::<Assets<CinematicMaterial>>()
        .get(&material)
        .is_none()
    {
        return Err("cinematic terrain material allocation missing".into());
    }
    // Missing owned GPU handles are an error, rather than silently stale visuals.
    if world
        .resource::<Assets<Mesh>>()
        .get(&terrain_handle)
        .is_none()
        || handles
            .iter()
            .any(|(_, h)| world.resource::<Assets<Mesh>>().get(h).is_none())
    {
        return Err("cinematic environment mesh owner missing".into());
    }
    *world
        .resource_mut::<Assets<Mesh>>()
        .get_mut(&terrain_handle)
        .unwrap() = terrain;
    for ((_, handle), (_, mesh)) in handles.iter().zip(sky) {
        *world
            .resource_mut::<Assets<Mesh>>()
            .get_mut(handle)
            .unwrap() = mesh;
    }
    world
        .resource_mut::<Assets<CinematicMaterial>>()
        .get_mut(&material)
        .unwrap()
        .extension = SourceDistanceProjection::terrain_with_fog(frame.hardware_fog_color);
    *world
        .get_mut::<Visibility>(entity)
        .ok_or("cinematic terrain entity missing")? = if visible {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    Ok(())
}
pub(crate) fn validate_release(world:&World)->Result<(),String>{
    let Some(owner)=world.get_resource::<CinematicEnvironment>() else{return Ok(())};
    stores(world)?;
    if owner.meshes.iter().any(|h|world.resource::<Assets<Mesh>>().get(h).is_none())
        ||owner.materials.iter().any(|h|world.resource::<Assets<CinematicMaterial>>().get(h).is_none())
        ||owner.sky_materials.iter().any(|h|world.resource::<Assets<ColorMaterial>>().get(h).is_none())
        ||owner.images.iter().any(|h|world.resource::<Assets<Image>>().get(h).is_none()) {
        return Err("cinematic environment owned asset missing before release".into());
    }
    Ok(())
}
pub(crate) fn release(world: &mut World) {
    let Some(old) = world.remove_resource::<CinematicEnvironment>() else {
        return;
    };
    for entity in old.entities {
        if let Ok(e) = world.get_entity_mut(entity) {
            e.despawn();
        }
    }
    if let Some(mut camera) = world.get_mut::<Camera>(old.main) {
        camera.clear_color = old.original_clear;
    }
    for h in old.meshes {
        world.resource_mut::<Assets<Mesh>>().remove(h.id());
    }
    for h in old.materials {
        world
            .resource_mut::<Assets<CinematicMaterial>>()
            .remove(h.id());
    }
    for h in old.sky_materials {
        world.resource_mut::<Assets<ColorMaterial>>().remove(h.id());
    }
    for h in old.images {
        world.resource_mut::<Assets<Image>>().remove(h.id());
    }
}
fn frame_meshes(
    source: &EnvironmentSource,
    frame: EnvironmentFrame,
) -> Result<(Mesh, Vec<(Layer, Mesh)>), String> {
    // These values enter division, float-to-integer conversion and projection.
    // Reject malformed snapshots before replacing any published meshes.
    let v = frame.view;
    if !v
        .scale
        .iter()
        .chain(v.bounds.iter())
        .all(|x| x.is_finite() && *x > 0.)
        || !v.center.iter().all(|x| x.is_finite())
        || !v.near.is_finite()
        || v.near < 0.
        || !v.far.is_finite()
        || v.far <= v.near
        || !v.depth_scale.is_finite()
        || !v.reciprocal_scale.is_finite()
        || v.reciprocal_scale <= 0.
        || !frame.shade_start.is_finite()
    {
        return Err("cinematic environment source viewport/shading is malformed".into());
    }
    let pose = frame.pose;
    let camera = TerrainCamera {
        x_fixed: pose.offset[0],
        z_fixed: pose.offset[2],
        heading: pose.yaw,
        pitch: pose.pitch,
    };
    let (start_x, start_z) = pc_terrain_faces::window_start(camera);
    let mut view = frame.view;
    view.matrix =
        pc_terrain_projection::terrain_matrix(&source.exe, [pose.yaw, pose.pitch], pose.offset)
            .map_err(str::to_owned)?
            .0;
    //423FFD reads global46BC64; pushed8192 is UNUSED by423EA0 ASM.
    //Terrain's45E864 near and45E868 reciprocal are separately verified0/1.
    view.near = 0.;
    view.reciprocal_scale = 1.;
    let vertices = if frame.hardware_fog_color.is_some() {
        pc_terrain_projection::project_terrain_hardware_fog(
            view,
            frame.shade_start,
            frame.shade_shift,
        )
    } else {
        pc_terrain_projection::project_terrain_with_mode(
            view,
            frame.shade_start,
            frame.shade_shift,
            pc_terrain_projection::TerrainColorMode::StageZeroWhite,
        )
    };
    let descriptors = pc_terrain_descriptors::terrain_descriptors();
    let (mut positions, mut normals, mut uvs, mut colors): (
        Vec<[f32; 3]>,
        Vec<[f32; 3]>,
        Vec<[f32; 2]>,
        Vec<[f32; 4]>,
    ) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut fog_uv: Vec<[f32; 2]> = Vec::new();
    for face in pc_terrain_faces::faces(&source.tiles, camera, 0) {
        if face.texture < 0
            || face
                .corners
                .iter()
                .any(|&i| vertices[i as usize].words[7] & 0x10 != 0)
        {
            continue;
        }
        let d = descriptors
            .get(face.texture as usize)
            .ok_or("cinematic terrain descriptor invalid")?;
        let [lo_u, hi_u, lo_v, hi_v] = d.uv_bounds;
        let face_uv = [[lo_u, lo_v], [hi_u, lo_v], [hi_u, hi_v], [lo_u, hi_v]];
        for triangle in [[0, 1, 2], [0, 2, 3]] {
            for corner in triangle {
                let index = face.corners[corner] as usize;
                let row = index / 33;
                let col = index % 33;
                // Source local grid = -4096 + index*256. Its fractional camera
                // translation cancels against this exact wrapped window origin.
                positions.push([
                    col as f32 - 16. + (15 - start_x) as f32,
                    0.,
                    row as f32 - 16. + (15 - start_z) as f32,
                ]);
                normals.push([0., 1., 0.]);
                uvs.push(face_uv[corner]);
                fog_uv.push([((vertices[index].words[6] as u32 >> 24) as f32) / 255., 0.]);
                let rgb = vertices[index].words[5] as u32;
                // Opaque PC terrain ignores the RGB-only depth branch's alpha.
                colors.push(
                    Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
                        .to_linear()
                        .to_f32_array(),
                );
            }
        }
    }
    let mut terrain = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    terrain.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    terrain.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    terrain.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    terrain.insert_attribute(Mesh::ATTRIBUTE_UV_1, fog_uv);
    terrain.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    let packets = pc_sky_recipe::cinematic_packets(
        source.source_stage_index,
        sky_horizon(pose.pitch),
        pose.yaw,
        source.gradient,
        frame.optional_fog,
        frame.flat_color,
        [3., 2.5],
    )?;
    let sky = [Layer::Upper, Layer::Texture, Layer::Lower]
        .into_iter()
        .map(|layer| (layer, lift_packet_mesh(&packets, layer)))
        .collect();
    Ok((terrain, sky))
}



///Read-only ownership guard for atomic cinematic entry.
pub(crate) fn installed(world:&World)->bool{world.contains_resource::<CinematicEnvironment>()}

///Actual owned background camera for newspaper handoff; no gameplay lookup.
pub(crate) fn background_camera(world:&World)->Result<Entity,String>{
    let owner=world.get_resource::<CinematicEnvironment>().ok_or("cinematic environment owner absent")?;
    let cameras=owner.entities.iter().copied().filter(|&e|world.get::<Camera2d>(e).is_some()&&world.get::<Camera>(e).is_some()).collect::<Vec<_>>();
    match cameras.as_slice(){[camera]=>Ok(*camera),_=>Err("cinematic environment background camera ownership invalid".into())}
}

///Presentation-only borrow used by full-screen source newspaper coverage.
pub(crate) struct TerrainVisibilityLease{entity:Entity,original:Visibility}
pub(crate) fn hide_terrain(world:&mut World)->Result<TerrainVisibilityLease,String>{
    let entity=world.get_resource::<CinematicEnvironment>().ok_or("terrain owner absent")?.terrain_entity;
    let original=*world.get::<Visibility>(entity).ok_or("terrain view visibility missing")?;
    *world.get_mut::<Visibility>(entity).unwrap()=Visibility::Hidden;Ok(TerrainVisibilityLease{entity,original})
}
impl TerrainVisibilityLease{
    pub(crate) fn validate_restore(&self,world:&World)->Result<(),String>{if world.get::<Visibility>(self.entity)!=Some(&Visibility::Hidden){return Err("borrowed newspaper terrain visibility changed externally".into())}Ok(())}
    pub(crate) fn publish_restore(self,world:&mut World){*world.get_mut::<Visibility>(self.entity).expect("admitted terrain borrow")=self.original;}
    pub(crate) fn restore(self,world:&mut World)->Result<(),String>{self.validate_restore(world)?;self.publish_restore(world);Ok(())}
}

pub(crate) struct DetachedCinematicEnvironment(CinematicEnvironment);
impl DetachedCinematicEnvironment {
    pub(crate) fn take(scratch:&mut World,assets:&crate::cinematic_native_backend::transfer_assets::CachedCinematicAssets)->Result<Self,String>{
        let owner=scratch.get_resource::<CinematicEnvironment>().ok_or("scratch cinematic environment missing")?;
        for h in &owner.meshes{assets.require_mesh(h)?;}
        assets.require_mesh(&owner.terrain_mesh)?;for (_,h) in &owner.sky_meshes{assets.require_mesh(h)?;}
        for h in &owner.materials{assets.require_material(h)?;}for h in &owner.sky_materials{assets.require_color(h)?;}for h in &owner.images{assets.require_image(h)?;}
        if !owner.entities.contains(&owner.terrain_entity)||owner.entities.iter().any(|&e|scratch.get_entity(e).is_err())||scratch.get::<Camera>(owner.main).is_none(){return Err("scratch cinematic environment entity missing".into());}
        Ok(Self(scratch.remove_resource::<CinematicEnvironment>().unwrap()))
    }
    pub(crate) fn entities(&self)->impl Iterator<Item=Entity>+'_ {self.0.entities.iter().copied().chain([self.0.main])}
    pub(crate) fn publish(mut self,world:&mut World,assets:&crate::cinematic_native_backend::transfer_assets::CinematicAssetMap,entities:&crate::cinematic_native_backend::transfer_assets::CinematicEntityMap){
        self.0.main=entities.entity(self.0.main);self.0.terrain_entity=entities.entity(self.0.terrain_entity);
        for e in &mut self.0.entities{*e=entities.entity(*e);}
        for h in &mut self.0.meshes{*h=assets.mesh(h);}self.0.terrain_mesh=assets.mesh(&self.0.terrain_mesh);for (_,h) in &mut self.0.sky_meshes{*h=assets.mesh(h);}
        for h in &mut self.0.materials{*h=assets.material(h);}for h in &mut self.0.sky_materials{*h=assets.color(h);}for h in &mut self.0.images{*h=assets.image(h);}
        world.insert_resource(self.0);
    }
}

impl TerrainVisibilityLease {
    pub(crate) fn owned_entity(&self)->Entity{self.entity}
    pub(crate) fn remap_owned(&mut self,entities:&crate::cinematic_native_backend::transfer_assets::CinematicEntityMap){self.entity=entities.entity(self.entity);}
}

pub(crate) fn owns_projection_entity(world:&World,entity:Entity)->bool{world.get_resource::<CinematicEnvironment>().is_some_and(|owner|owner.entities.contains(&entity))}
