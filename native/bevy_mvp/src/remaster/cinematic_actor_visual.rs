//!Disposable C1 ACH projection. The shared scene host owns camera/isolation/time.
use crate::{
    campaign_scene_assets::{CampaignScene, CampaignSceneResources},
    cinematic_actor_composition::ResolvedIntroActors,
    cinematic_projection::{CinematicMaterial, SourceDistanceProjection},
    intro_c1_actor_assets::IntroActorAssets,
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::{NoFrustumCulling, RenderLayers},
    prelude::*,
    render::render_resource::{Extent3d, Face, TextureDimension, TextureFormat},
};
use fighting_force_pc_core::{
    pc_assets::pc_character_materials,
    pc_mod_faces::{ModFace, ModGeometry},
};
use std::collections::BTreeMap;
struct Part {
    mesh: Mesh,
    indices: Vec<usize>,
    blend: bool,
}
pub(crate) struct PreparedCinematicActors {
    templates: BTreeMap<u8, Vec<Part>>,
    counts: BTreeMap<u8, usize>,
    image: Image,
}
#[derive(Component)]
struct CinematicActorView;
#[derive(Resource)]
struct CinematicActors {
    templates: BTreeMap<u8, Vec<Part>>,
    counts: BTreeMap<u8, usize>,
    image: Handle<Image>,
    views: Vec<Entity>,
    meshes: Vec<Handle<Mesh>>,
    materials: BTreeMap<MaterialKey, Handle<CinematicMaterial>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct MaterialKey {
    blend: bool,
    fog: Option<u32>,
    depth_scale: u32,
    specular_rgb: u32,
}
struct PreparedPart {
    mesh: Mesh,
    transform: Transform,
    key: MaterialKey,
}
pub(crate) struct PreparedActorPublication {
    world: bevy::ecs::world::WorldId,
    image: bevy::asset::AssetId<Image>,
    layers: RenderLayers,
    parts: Vec<PreparedPart>,
}
fn stores(world: &World) -> Result<(), String> {
    if !world.contains_resource::<Assets<Mesh>>()
        || !world.contains_resource::<Assets<Image>>()
        || !world.contains_resource::<Assets<CinematicMaterial>>()
    {
        return Err("C1 actor projection stores are absent".into());
    }
    Ok(())
}
impl PreparedCinematicActors {
    pub(crate) fn prepare(
        scene: &CampaignSceneResources,
        banks: &IntroActorAssets,
    ) -> Result<Self, String> {
        if scene.scene != CampaignScene::Introduction {
            return Err("selected actor projection requires C1 resources".into());
        }
        let resources = &scene.resources;
        let mut templates = BTreeMap::new();
        let mut counts = BTreeMap::new();
        for kind in banks.kinds() {
            let bank = banks.bank(kind)?;
            let group = 36 + kind;
            let base = *resources
                .group_bases
                .get(&group)
                .ok_or("selected C1 actor PDT group was not loaded")?;
            let mut groups = [Vec::new(), Vec::new()];
            for face in pc_character_materials::faces(&bank.ach)? {
                let loaded = face.load(base)?;
                let index = usize::try_from(loaded.descriptor)
                    .ok()
                    .and_then(|v| v.checked_sub(256))
                    .ok_or("C1 actor face precedes packed PDT descriptors")?;
                let descriptor = resources
                    .textures
                    .descriptors
                    .get(index)
                    .ok_or("C1 actor face descriptor outside source PDT pages")?;
                groups[usize::from(descriptor.flags & 3 != 0)].push(ModFace {
                    indices: loaded.vertices,
                    flags: loaded.flags,
                    descriptor_index: loaded.descriptor,
                    line: false,
                });
            }
            let mut parts = Vec::new();
            for (blend, faces) in groups.into_iter().enumerate() {
                if faces.is_empty() {
                    continue;
                }
                let mut indices = Vec::new();
                for face in &faces {
                    for winding in [[0, 1, 2, 0, 2, 3]]
                        .into_iter()
                        .chain((face.flags & 1 != 0).then_some([0, 2, 1, 0, 3, 2]))
                    {
                        indices.extend(winding.map(|i| usize::from(face.indices[i])));
                    }
                }
                let geometry = ModGeometry {
                    vertices: bank.model.model.vertices.clone(),
                    faces,
                };
                let mesh = crate::stage_scene_mesh::model_mesh(
                    &geometry,
                    &resources.textures.descriptors,
                    256,
                )?;
                if mesh.count_vertices() != indices.len() {
                    return Err(
                        "C1 actor source vertex expansion disagrees with shared mesh converter"
                            .into(),
                    );
                }
                parts.push(Part {
                    mesh,
                    indices,
                    blend: blend != 0,
                });
            }
            counts.insert(kind, bank.model.model.vertices.len());
            templates.insert(kind, parts);
        }
        if templates.is_empty() {
            return Err("C1 has no selected actor banks".into());
        }
        let pages = (0..14)
            .map(|i| {
                resources
                    .textures
                    .source_page(i)
                    .map(|p| p.to_vec())
                    .ok_or_else(|| format!("C1 actor source PDT page{i} absent"))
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
        Ok(Self {
            templates,
            counts,
            image,
        })
    }
    pub(crate) fn preflight_install(&self, world: &World) -> Result<(), String> {
        stores(world)?;
        validate_release(world)
    }
    pub(crate) fn install(self, world: &mut World) -> Result<(), String> {
        self.preflight_install(world)?;
        publish_release(world);
        let image = world.resource_mut::<Assets<Image>>().add(self.image);
        world.insert_resource(CinematicActors {
            templates: self.templates,
            counts: self.counts,
            image,
            views: Vec::new(),
            meshes: Vec::new(),
            materials: BTreeMap::new(),
        });
        Ok(())
    }
}
pub(crate) fn installed(world: &World) -> bool {
    world.contains_resource::<CinematicActors>()
}
///No upload or mutation occurs until every body/stream/camera/owner is admitted.
pub(crate) fn prepare_publication(
    world: &World,
    camera: Entity,
    actors: &ResolvedIntroActors,
    fog: Option<u32>,
) -> Result<PreparedActorPublication, String> {
    stores(world)?;
    validate_release(world)?;
    if world.get::<Transform>(camera).is_none() {
        return Err("C1 projection camera transform missing".into());
    }
    let layers = world
        .get::<RenderLayers>(camera)
        .ok_or("C1 must use the shared isolated scene camera layers")?
        .clone();
    let depth_scale = match world.get::<Projection>(camera) {
        Some(Projection::Perspective(_)) => 0,
        Some(Projection::Custom(p)) => {
            let p = p
                .get::<crate::source_camera_projection::SourcePerspectiveProjection>()
                .ok_or("C1 projection camera has unsupported custom projection")?;
            p.validate()?;
            p.source_depth_scale().to_bits()
        }
        _ => return Err("C1 actor projection requires a source perspective camera".into()),
    };
    let owner = world
        .get_resource::<CinematicActors>()
        .ok_or("C1 actor projection has not been installed")?;
    let mut parts = Vec::new();
    for player in &actors.players {
        let Some(body) = &player.body else { continue };
        if body.texture_group != 36 + body.kind {
            return Err("C1 body texture group does not match its selected identity".into());
        }
        let expected = *owner
            .counts
            .get(&body.kind)
            .ok_or("C1 actor body kind was not prepared")?;
        if body.vertices.len() != expected
            || body.vertex_colors.len() != expected
            || body.vertex_specular.len() != expected
        {
            return Err("C1 actor stream count differs from original ACH vertices".into());
        }
        if body.vertices.iter().flatten().any(|v| !v.is_finite())
            || body.world_matrix.0.iter().flatten().any(|v| !v.is_finite())
        {
            return Err("C1 actor pose/matrix is nonfinite".into());
        }
        let transform = crate::stage_scene_visual::source_matrix_transform(body.world_matrix);
        if !transform.translation.is_finite()
            || !transform.rotation.is_finite()
            || !transform.scale.is_finite()
        {
            return Err("C1 actor matrix cannot form a finite native transform".into());
        }
        let mut specular_rgb = None;
        for word in &body.vertex_specular {
            if *word != 0 {
                let rgb = *word & 0xffffff;
                if specular_rgb.is_some_and(|v| v != rgb) {
                    return Err(
                        "C1 actor specular RGB is not the source draw-constant channel".into(),
                    );
                }
                specular_rgb = Some(rgb);
            }
        }
        let key = MaterialKey {
            blend: false,
            fog,
            depth_scale,
            specular_rgb: specular_rgb.unwrap_or(0),
        };
        for template in &owner.templates[&body.kind] {
            let mut mesh = template.mesh.clone();
            let positions = template
                .indices
                .iter()
                .map(|&i| {
                    let v = body.vertices[i];
                    [v[0] / 256., v[1] / 256., -v[2] / 256.]
                })
                .collect::<Vec<_>>();
            let colors = template
                .indices
                .iter()
                .map(|&i| {
                    let c = body.vertex_colors[i];
                    [
                        ((c >> 16) & 255) as f32 / 255.,
                        ((c >> 8) & 255) as f32 / 255.,
                        (c & 255) as f32 / 255.,
                        if template.blend {
                            (c >> 24) as f32 / 255.
                        } else {
                            1.
                        },
                    ]
                })
                .collect::<Vec<_>>();
            let visibility = template
                .indices
                .iter()
                .map(|&i| [(body.vertex_specular[i] >> 24) as f32 / 255., 0.])
                .collect::<Vec<_>>();
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, visibility);
            mesh.compute_flat_normals();
            parts.push(PreparedPart {
                mesh,
                transform,
                key: MaterialKey {
                    blend: template.blend,
                    ..key
                },
            });
        }
    }
    Ok(PreparedActorPublication {
        world: world.id(),
        image: owner.image.id(),
        layers,
        parts,
    })
}
impl PreparedActorPublication {
    ///Same uninterrupted exclusive World as admission; owns no simulation mutation.
    pub(crate) fn publish(self, world: &mut World) {
        debug_assert_eq!(self.world, world.id());
        let mut owner = world
            .remove_resource::<CinematicActors>()
            .expect("admitted C1 actor owner");
        debug_assert_eq!(self.image, owner.image.id());
        let count = self.parts.len();
        for (index, part) in self.parts.into_iter().enumerate() {
            let mesh = if let Some(handle) = owner.meshes.get(index) {
                *world
                    .resource_mut::<Assets<Mesh>>()
                    .get_mut(handle)
                    .expect("admitted owned C1 actor mesh") = part.mesh;
                handle.clone()
            } else {
                let handle = world.resource_mut::<Assets<Mesh>>().add(part.mesh);
                owner.meshes.push(handle.clone());
                handle
            };
            let material = owner
                .materials
                .entry(part.key)
                .or_insert_with(|| {
                    world
                        .resource_mut::<Assets<CinematicMaterial>>()
                        .add(CinematicMaterial {
                            base: StandardMaterial {
                                base_color_texture: Some(owner.image.clone()),
                                base_color: Color::WHITE,
                                unlit: true,
                                fog_enabled: false,
                                cull_mode: Some(Face::Front),
                                alpha_mode: if part.key.blend {
                                    AlphaMode::Blend
                                } else {
                                    AlphaMode::Mask(0.5)
                                },
                                ..default()
                            },
                            extension: SourceDistanceProjection::from_source_units(0)
                                .with_fog(part.key.fog)
                                .with_source_depth_scale(
                                    (part.key.depth_scale != 0)
                                        .then(|| f32::from_bits(part.key.depth_scale)),
                                )
                                .with_specular_rgb(part.key.specular_rgb),
                        })
                })
                .clone();
            if let Some(entity) = owner.views.get(index) {
                world.entity_mut(*entity).insert((
                    Mesh3d(mesh),
                    MeshMaterial3d(material),
                    part.transform,
                    Visibility::Visible,
                    self.layers.clone(),
                    NoFrustumCulling,
                ));
            } else {
                owner.views.push(
                    world
                        .spawn((
                            CinematicActorView,
                            Mesh3d(mesh),
                            MeshMaterial3d(material),
                            part.transform,
                            Visibility::Visible,
                            self.layers.clone(),
                            NoFrustumCulling,
                        ))
                        .id(),
                );
            }
        }
        for &entity in owner.views.iter().skip(count) {
            world.entity_mut(entity).insert(Visibility::Hidden);
        }
        world.insert_resource(owner);
    }
}
pub(crate) fn validate_release(world: &World) -> Result<(), String> {
    let Some(owner) = world.get_resource::<CinematicActors>() else {
        return Ok(());
    };
    stores(world)?;
    if owner
        .views
        .iter()
        .any(|&e| world.get::<CinematicActorView>(e).is_none())
        || owner
            .meshes
            .iter()
            .any(|h| world.resource::<Assets<Mesh>>().get(h).is_none())
        || owner.materials.values().any(|h| {
            world
                .resource::<Assets<CinematicMaterial>>()
                .get(h)
                .is_none()
        })
        || world
            .resource::<Assets<Image>>()
            .get(&owner.image)
            .is_none()
    {
        return Err("C1 cinematic actor projection ownership changed".into());
    }
    Ok(())
}
pub(crate) fn publish_release(world: &mut World) {
    let Some(owner) = world.remove_resource::<CinematicActors>() else {
        return;
    };
    for entity in owner.views {
        if let Ok(e) = world.get_entity_mut(entity) {
            e.despawn();
        }
    }
    for h in owner.meshes {
        world.resource_mut::<Assets<Mesh>>().remove(h.id());
    }
    for h in owner.materials.into_values() {
        world
            .resource_mut::<Assets<CinematicMaterial>>()
            .remove(h.id());
    }
    world
        .resource_mut::<Assets<Image>>()
        .remove(owner.image.id());
}


///Named GPU owner relocation for accepted checkpoint projection rebuilding.
///CPU geometry templates contain no handles; every installed link is remapped.
pub(crate) struct DetachedCinematicActors(CinematicActors);
impl DetachedCinematicActors {
    pub(crate) fn take(scratch:&mut World,assets:&crate::cinematic_native_backend::transfer_assets::CachedCinematicAssets)->Result<Option<Self>,String>{
        let Some(owner)=scratch.get_resource::<CinematicActors>()else{return Ok(None)};
        validate_release(scratch)?;assets.require_image(&owner.image)?;
        for h in &owner.meshes{assets.require_mesh(h)?;}
        for h in owner.materials.values(){assets.require_material(h)?;}
        Ok(Some(Self(scratch.remove_resource::<CinematicActors>().unwrap())))
    }
    pub(crate) fn entities(&self)->impl Iterator<Item=Entity>+'_ {self.0.views.iter().copied()}
    pub(crate) fn publish(mut self,world:&mut World,assets:&crate::cinematic_native_backend::transfer_assets::CinematicAssetMap,entities:&crate::cinematic_native_backend::transfer_assets::CinematicEntityMap){
        self.0.image=assets.image(&self.0.image);
        for h in &mut self.0.meshes{*h=assets.mesh(h);}
        for h in self.0.materials.values_mut(){*h=assets.material(h);}
        for e in &mut self.0.views{*e=entities.entity(*e);world.entity_mut(*e).insert(CinematicActorView);}
        world.insert_resource(self.0);
    }
}
pub(crate) fn owns_projection_entity(world:&World,entity:Entity)->bool{world.get_resource::<CinematicActors>().is_some_and(|owner|owner.views.contains(&entity))}
