//! Stage 11 static geometry from PC MPD placements, MOD faces, and PDT pages.
use super::game::{Body, Fighter, Prop, StageRun, VehicleBrain, WorldObjectVisual};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, Face, PrimitiveTopology, TextureDimension, TextureFormat},
};
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository,
    pc_assets,
    pc_campaign_texture_pages::CampaignTexturePages,
    pc_character_texture_pages::{Descriptor, TexturePages},
    pc_stage11_scene_catalog::opening_models,
    pc_stage_initial_state,
};
use std::{collections::{HashMap, HashSet}, path::Path, sync::Arc};

#[path = "held_visual.rs"]
pub(crate) mod held_visual;
pub(crate) mod item_visual;
pub(crate) use item_visual::GroundItemVisual;

const WORLD_SCALE: f32 = 1.0 / 256.0;
const HEADING_GATE_MODEL: i32 = 0x1d0;
struct GroupAtlas {
    patches: Vec<super::modern_texture_atlas::texture_pack::Patch>,
    sheet: Arc<pc_assets::RgbaSheet>,
    descriptors: Vec<Descriptor>,
}

impl GroupAtlas {
    fn repacked(mut self) -> Result<Self, String> {
        let (sheet, descriptors, patches) = super::modern_texture_atlas::painted(&self.sheet, &self.descriptors)?;
        self.patches = patches;
        self.sheet = Arc::new(sheet);
        self.descriptors = descriptors;
        Ok(self)
    }

    fn from_pc(repository: &AssetRepository, record: &str, group: u8) -> Result<Self, String> {
        let pdt = repository.read_record("STAGE11.WAD", record)?;
        let mut pages = TexturePages::default();
        //292B0 has Stage11 group70 record6/7 initial V spans. Keep
        //this independent atlas allocation, but retain that source context.
        pages.append_normal_group_for_stage(&pdt.region[..pdt.declared_len], &[], false, group, 0)?;
        Ok(Self { sheet: Self::project_pages(&pages)?, descriptors: pages.descriptors, patches: vec![] })
    }

    fn project_pages(pages: &TexturePages) -> Result<Arc<pc_assets::RgbaSheet>, String> {
        let mut pixels = vec![0u8; 1024 * 1024 * 4];
        for page in 0..14 {
            let source = pages.source_page(page).ok_or("missing PC PDT page")?;
            for y in 0..256 {
                for x in 0..256 {
                    let word = source[y * 256 + x];
                    let out = (((page / 4) * 256 + y) * 1024 + (page % 4) * 256 + x) * 4;
                    pixels[out..out + 4].copy_from_slice(&pc_assets::pc_rgb555_rgba(word));
                    pixels[out + 3] = if word == 0 { 0 } else { 255 };
                }
            }
        }
        Ok(Arc::new(pc_assets::RgbaSheet { width: 1024, height: 1024, pixels }))
    }

    fn shared(pack: &CampaignTexturePages, group: u8, sheet: Arc<pc_assets::RgbaSheet>) -> Result<Self, String> {
        let base = pack.groups.iter().find(|entry| entry.group == group)
            .ok_or_else(|| format!("shared Stage11 textures lack group {group}"))?.descriptor_base;
        // 00443580 adds a group base to the MOD index, without clipping at
        // the next registration. Preserve aliases into the remaining table.
        let descriptors = pack.pages.descriptors.get(base..)
            .ok_or("shared texture group base outside descriptor table")?.to_vec();
        Ok(Self { sheet, descriptors, patches: vec![] })
    }

    fn descriptor(&self, ordinal: usize, reversed: bool) -> Result<&Descriptor, String> {
        let index = ordinal
            .checked_mul(2)
            .and_then(|index| index.checked_add(usize::from(reversed)))
            .ok_or("MOD texture ordinal overflow")?;
        self.descriptors
            .get(index)
            .ok_or_else(|| format!("MOD descriptor {index} outside group"))
    }

    fn uv_corners(&self, ordinal: usize, reversed: bool) -> Result<[[f32; 2]; 4], String> {
        let descriptor = self.descriptor(ordinal, reversed)?;
        let [left, right, top, bottom] = descriptor.bounds;
        let page_x = f32::from(descriptor.page % 4);
        let page_y = f32::from(descriptor.page / 4);
        Ok([
            [(page_x + left) / 4.0, (page_y + top) / 4.0],
            [(page_x + right) / 4.0, (page_y + top) / 4.0],
            [(page_x + right) / 4.0, (page_y + bottom) / 4.0],
            [(page_x + left) / 4.0, (page_y + bottom) / 4.0],
        ])
    }
}

struct StageModel {
    geometry: pc_assets::Model,
    group: u8,
}

struct StageInstance {
    source_scene_slot:usize,
    model_id: i32,
    source_mpd_offset: usize,
    position: Vec3,
    heading: i16,
}

#[derive(Resource)]
pub struct StageVisualAssets {
    models: HashMap<i32, StageModel>,
    render_y_offsets: Vec<(i32,i32)>,
    unsupported_models: Vec<String>,
    instances: Vec<StageInstance>,
    stage_atlas: GroupAtlas,
    heading_gate_blend: bool,
    object_atlas: GroupAtlas,
    common_atlas: GroupAtlas,
    effect_atlas: GroupAtlas,
    modern_atlases: bool,
}

impl StageVisualAssets {
    pub(crate) fn loaded_render_offsets(&self)->impl Iterator<Item=(i32,i32)>+'_ {self.render_y_offsets.iter().copied()}

    pub fn from_pc(repository: &AssetRepository, root: &Path) -> Result<Self, String> {
        Self::from_pc_with_atlases(repository, root, [
            GroupAtlas::from_pc(repository, "STAGE11.PDT", 7)?,
            GroupAtlas::from_pc(repository, "OBJECT.PDT", 70)?,
            GroupAtlas::from_pc(repository, "COMMON.PDT", 71)?,
            GroupAtlas::from_pc(repository, "FXSPRITE.PDT", 0)?,
        ])
    }

    /// Detached world projection of an explicitly selected source pack.
    /// The caller retains ownership of pack selection and asset receipts.
    pub(crate) fn from_pc_with_shared_textures(repository: &AssetRepository, root: &Path, pack: &CampaignTexturePages) -> Result<Self, String> {
        if pack.stage != "11" { return Err("Stage11 world projection requires a Stage11 texture pack".into()); }
        let sheet = GroupAtlas::project_pages(&pack.pages)?;
        let art = Self::from_pc_with_atlases(repository, root, [
            GroupAtlas::shared(pack, 7, sheet.clone())?,
            GroupAtlas::shared(pack, 70, sheet.clone())?,
            GroupAtlas::shared(pack, 71, sheet.clone())?,
            GroupAtlas::shared(pack, 0, sheet)?,
        ])?;
        for (&id, model) in &art.models {
            let view = match model.group { 0=>&art.effect_atlas, 7=>&art.stage_atlas, 70=>&art.object_atlas, 71=>&art.common_atlas, other=>return Err(format!("model {id:#x} has unsupported texture group {other}")) };
            for surface in &model.geometry.surfaces {
                let descriptor = view.descriptor(surface.texture, surface.orientation & 2 != 0)
                    .map_err(|error| format!("model {id:#x}: {error}"))?;
                if descriptor.page >= 14 { return Err(format!("model {id:#x} descriptor page outside shared source pages")); }
            }
        }
        Ok(art)
    }

    fn from_pc_with_atlases(repository: &AssetRepository, root: &Path, atlases: [GroupAtlas; 4]) -> Result<Self, String> {
        let [stage_atlas, object_atlas, common_atlas, effect_atlas] = atlases;
        let exe = fighting_force_pc_core::pc_assets::installed_image(root)?;
        let mpd = repository.read_record("STAGE11.WAD", "STG11.MPD")?;
        // Ground-item RNG affects only their initial angle, not these 69 objects.
        let initial = pc_stage_initial_state::load_stage11_initial_map(
            &exe,
            &mpd.region[..mpd.declared_len],
            [0; 4],
        )?;
        let model_loads = opening_models()?;
        let registry: HashMap<_, _> = model_loads
            .iter()
            .map(|&(id, name, group)| (id, (name, group)))
            .collect();
        let mut instances = Vec::new();
        for (source_scene_slot,object) in initial.objects.into_iter().enumerate() {
            let Some(&(_, group)) = registry.get(&object.id) else {
                continue;
            };
            if group != 7 && group != 70 {
                continue;
            }
            instances.push(StageInstance {
                source_scene_slot,model_id: object.id,
                source_mpd_offset: object.source_mpd_offset,
                position: Vec3::new(
                    object.x_fixed as f32 / 65536.0 * WORLD_SCALE,
                    object.y_fixed as f32 / 65536.0 * WORLD_SCALE,
                    object.z_fixed as f32 / 65536.0 * WORLD_SCALE,
                ),
                heading: object.heading,
            });
        }
        // The PC loaders install this complete model registry before gameplay.
        // Later waves can drop any registered weapon or select an alternate
        // object mesh, so the initial MPD and a hand-picked list are incomplete.
        let mut models = HashMap::with_capacity(model_loads.len());
        let mut unsupported_models = Vec::new();
        let mut render_y_offsets=Vec::new();
        for &(id, record, group) in model_loads {
            let source = repository.read_record("MODELS11.WAD", record)?;
            let header=source.region.get(..4).ok_or("Stage11 MOD render offset header truncated")?;
            render_y_offsets.push((id,i32::from_le_bytes(header.try_into().unwrap())));
            let geometry = match pc_assets::model(&source.region[..source.declared_len]) {
                Ok(geometry) => geometry,
                Err(error) if group == 0 => {
                    unsupported_models.push(format!("{id:#x} {record}: {error}"));
                    continue;
                }
                Err(error) => return Err(format!("PC model {id:#x} {record}: {error}")),
            };
            models.insert(id, StageModel { geometry, group });
        }
        let heading_gate = models.get(&HEADING_GATE_MODEL).ok_or("Stage11 heading-gate model is absent from its source registry")?;
        let mut heading_gate_blend = !heading_gate.geometry.surfaces.is_empty();
        for surface in &heading_gate.geometry.surfaces {
            let descriptor = stage_atlas.descriptor(surface.texture, surface.orientation & 2 != 0)?;
            // The checked 00409690 door uses flag 1, without 00424AA0's
            // bit-3 forced-opaque alpha. StageVisual has one material per mesh.
            heading_gate_blend &= descriptor.flags & 3 == 1 && descriptor.flags & 8 == 0;
        }
        Ok(Self {
            models,
            render_y_offsets,
            unsupported_models,
            instances,
            stage_atlas,
            heading_gate_blend,
            object_atlas,
            common_atlas,
            effect_atlas,
            modern_atlases: false,
        })
    }

    pub(crate) fn with_modern_atlases(mut self) -> Result<Self, String> {
        self.stage_atlas = self.stage_atlas.repacked()?;
        self.object_atlas = self.object_atlas.repacked()?;
        self.common_atlas = self.common_atlas.repacked()?;
        self.modern_atlases = true;
        Ok(self)
    }

    fn mesh(&self, id: i32) -> Result<Mesh, String> {
        let model = self
            .models
            .get(&id)
            .ok_or_else(|| format!("missing model {id}"))?;
        let atlas = match model.group {
            0 => &self.effect_atlas,
            7 => &self.stage_atlas,
            70 => &self.object_atlas,
            71 => &self.common_atlas,
            other => return Err(format!("unsupported Stage 11 model texture group {other}")),
        };
        let mut positions = Vec::with_capacity(model.geometry.triangles.len() * 6);
        let mut uvs = Vec::with_capacity(positions.capacity());
        for (triangle, surface) in model
            .geometry
            .triangles
            .iter()
            .zip(&model.geometry.surfaces)
        {
            let corners = atlas.uv_corners(surface.texture, surface.orientation & 2 != 0)?;
            for winding in [
                Some([0, 1, 2]),
                (surface.orientation & 1 != 0).then_some([0, 2, 1]),
            ]
            .into_iter()
            .flatten()
            {
                for corner in winding {
                    let vertex = model.geometry.vertices[triangle[corner]];
                    positions.push([
                        vertex[0] as f32 * WORLD_SCALE,
                        vertex[1] as f32 * WORLD_SCALE,
                        // 00443990 turns each model by 0x8000 around X.
                        // Bevy's Y-up world already accounts for the Y sign;
                        // the remaining local-axis conversion reverses Z.
                        -(vertex[2] as f32) * WORLD_SCALE,
                    ]);
                    uvs.push(corners[surface.corners[corner] as usize]);
                }
            }
        }
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
        mesh.compute_flat_normals();
        Ok(mesh)
    }
}

#[derive(Component)]
pub(crate) struct StaticVisual {
    pub(crate) source_mpd_offset: usize,
    destructible: bool,
}

pub use super::effect_visual::{BlastFixture,ExplosionFixture};
pub(crate) use super::effect_visual::{MissileVisual,ModelFragmentVisual};

#[derive(Component)]
struct VehicleVisualAttached;

/// Separate source submissions from HQ callback 00409600. The building
/// changes its wall layout with stage phase/yaw; landscaping can disappear.
#[derive(Component)]
enum CameraSelectedGeometry { HeadquartersBuilding, HeadquartersLandscaping, HeadingGate { model_id: i32, heading: i16 } }

#[derive(Resource)]
struct StageMeshHandles {
    meshes: HashMap<i32, Handle<Mesh>>,
    materials: HashMap<i32, Handle<StandardMaterial>>,
    object_material: Handle<StandardMaterial>,
}

pub struct StageVisualPlugin;

impl Plugin for StageVisualPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<crate::stage_render_binding::SharedStageViewsPlugin>(){
            app.add_plugins(crate::stage_render_binding::SharedStageViewsPlugin);
        }
        app.init_resource::<crate::stage_render_binding::StageRenderAllocations>()
            .add_systems(Startup, setup_static_models.run_if(bevy::ecs::schedule::common_conditions::resource_exists::<StageVisualAssets>)).add_systems(
            Update,
            (
                attach_vehicle_models,
                sync_vehicle_models,
                attach_runtime_objects,
                sync_runtime_props.after(attach_runtime_objects),
                sync_static_visibility,
                sync_camera_selected_geometry,
            ).in_set(crate::stage_render_binding::StageSurfaceProjection).run_if(crate::stage_render_binding::ordinary_projection_active)
                .run_if(bevy::ecs::schedule::common_conditions::resource_exists::<StageVisualAssets>),
        );
    }
}

fn image(images: &mut Assets<Image>, owned:&mut crate::stage_render_binding::StageRenderAllocations, sheet: &pc_assets::RgbaSheet, modern: bool) -> Handle<Image> {
    if modern {
        return owned.image(images,super::modern_texture_atlas::image(sheet));
    }
    owned.image(images,Image::new(
        Extent3d {
            width: sheet.width,
            height: sheet.height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        sheet.pixels.clone(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ))
}

pub(crate) fn setup_static_models(
    mut commands: Commands,
    art: Res<StageVisualAssets>,
    stage: Res<super::content::StageBlueprint>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut raster: ResMut<super::remaster_rendering::RemasterSurfaceRegistry>,
    mut owned:ResMut<crate::stage_render_binding::StageRenderAllocations>,
) {
    for model in &art.unsupported_models {
        warn!("PC effect model needs a non-polygon decoder: {model}");
    }
    let material = |texture| StandardMaterial {
        base_color_texture: Some(texture),
        alpha_mode: AlphaMode::Mask(0.5),
        unlit: true,
        double_sided: false,
        // The PC's visible one-sided faces appear as GPU back faces after
        // the local-axis conversion and mirrored view used here.
        cull_mode: Some(Face::Front),
        ..default()
    };
    let stage_texture=image(&mut images,&mut owned,&art.stage_atlas.sheet,art.modern_atlases);
    owned.art(&stage_texture, &art.stage_atlas.patches);
    let stage_material = owned.material(&mut materials,material(stage_texture.clone()));
    let heading_gate_material = art.heading_gate_blend.then(|| {
        owned.material(
            &mut materials,
            StandardMaterial {
                // 004256E0 seeds light 100. Both checked 00409690 doors'
                // 00426DE0 packets carry that alpha in their TL diffuse.
                base_color: Color::srgba(1., 1., 1., 100. / 255.),
                alpha_mode: AlphaMode::Blend,
                ..material(stage_texture.clone())
            },
        )
    });
    let object_texture=if Arc::ptr_eq(&art.stage_atlas.sheet,&art.object_atlas.sheet) { stage_texture.clone() } else { image(&mut images,&mut owned,&art.object_atlas.sheet,art.modern_atlases) };
    owned.art(&object_texture, &art.object_atlas.patches);
    let object_material = owned.material(&mut materials,material(object_texture));
    let common_texture=if Arc::ptr_eq(&art.stage_atlas.sheet,&art.common_atlas.sheet) { stage_texture.clone() } else { image(&mut images,&mut owned,&art.common_atlas.sheet,art.modern_atlases) };
    owned.art(&common_texture, &art.common_atlas.patches);
    let common_material = owned.material(&mut materials,material(common_texture));
    for handle in [&stage_material, &object_material, &common_material] {
        raster.register(handle);
    }
    if let Some(material) = &heading_gate_material {
        raster.register(material);
    }
    let blast_texture=if !art.modern_atlases && Arc::ptr_eq(&art.stage_atlas.sheet,&art.effect_atlas.sheet) { stage_texture.clone() } else { image(&mut images,&mut owned,&art.effect_atlas.sheet,false) };
    let reaction_texture=blast_texture.clone();
    let blast_material = owned.material(&mut materials,StandardMaterial {
        // PC 00445bb0 sets the model light to 0x80; the original
        // 00426de0 packets carry 0x80 alpha on every BLAST1 vertex.
        base_color: Color::srgba(1.0, 1.0, 1.0, 0x80 as f32 / 255.0),
        base_color_texture: Some(blast_texture),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        double_sided: false,
        cull_mode: Some(Face::Front),
        ..default()
    });
    let reaction_blast_material = owned.material(&mut materials,StandardMaterial {
        // `0044b740` sets light 0x3c; its checked draw packets carry
        // diffuse 0x3cffffff on BLAST3's triangles.
        base_color: Color::srgba(1.0, 1.0, 1.0, 0x3c as f32 / 255.0),
        base_color_texture: Some(reaction_texture),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        cull_mode: Some(Face::Front),
        ..default()
    });
    let mut handles = HashMap::new();
    for (&id, model) in &art.models {
        match art.mesh(id) {
            Ok(mesh) => {
                handles.insert(id, (owned.mesh(&mut meshes,mesh), model.group));
            }
            Err(error) => error!("cannot draw stage model {id}: {error}"),
        }
    }
    commands.insert_resource(StageMeshHandles {
        meshes: handles
            .iter()
            .map(|(&id, (mesh, _))| (id, mesh.clone()))
            .collect(),
        materials: handles.iter().map(|(&id, (_, group))| (id, match *group {
            0 if id == 0x25e => reaction_blast_material.clone(),
            0 => blast_material.clone(),
            7 => stage_material.clone(),
            70 => object_material.clone(),
            71 => common_material.clone(),
            other => panic!("unsupported Stage 11 model texture group {other}"),
        })).collect(),
        object_material: object_material.clone(),
    });
    commands.insert_resource(item_visual::ItemMeshHandles(
        handles.iter().map(|(&id, (mesh, group))| {
            let material = match group {
                0 if id == 0x25e => reaction_blast_material.clone(),
                0 => blast_material.clone(),
                7 => stage_material.clone(),
                70 => object_material.clone(),
                71 => common_material.clone(),
                other => panic!("unsupported Stage 11 model texture group {other}"),
            };
            (id, (mesh.clone(), material))
        }).collect(),
    ));
    for instance in &art.instances {
        let Some((mesh, group)) = handles.get(&instance.model_id) else {
            continue;
        };
        let destructible = stage.props.iter().any(|prop| {
            prop.source_mpd_offset == instance.source_mpd_offset
                && prop.model_id == instance.model_id
        });
        let heading_gate = instance.model_id == HEADING_GATE_MODEL;
        let mut entity = commands.spawn((crate::stage_render_binding::StageRenderEntity,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(match *group {
                7 if heading_gate => heading_gate_material.as_ref().unwrap_or(&stage_material).clone(),
                7 => stage_material.clone(),
                70 => object_material.clone(),
                71 => common_material.clone(),
                other => panic!("unsupported Stage 11 model texture group {other}"),
            }),
            Transform::from_translation(instance.position).with_rotation(Quat::from_rotation_y(
        if instance.model_id == 0x38 { 0.0 } else {
                    -(instance.heading as f32) * std::f32::consts::TAU / 65536.0
                },
            )),
            StaticVisual {
                source_mpd_offset: instance.source_mpd_offset,
                destructible,

            },
        ));
        crate::afterglow::SetPiece::attach_common(&mut entity, instance.model_id, Some(instance.source_mpd_offset));
        //Only the sparse owner's actual cells will project through this marker;
        //Props/following members and existing extracted rails remain untouched.
        entity.insert(crate::game::static_scene_rows::visual::StaticSceneRowVisual { slot:instance.source_scene_slot,externally_selected:false });
        if instance.model_id==0x5d { entity.insert(crate::game::parked_wheels::visual::ParkedWheelVisual { slot:instance.source_scene_slot }); }
        if instance.model_id == 0x38 {
            entity.insert(CameraSelectedGeometry::HeadquartersBuilding);
            entity.insert(crate::game::static_scene_rows::visual::StaticSceneRowVisual{slot:instance.source_scene_slot,externally_selected:true});
            let (landscaping, _) = handles.get(&0x3b).expect("PC HQ auxiliary model loaded");
            // 00409600 adds no object rotation: both submissions retain the
            // parent 00443990 placement matrix.
            commands.spawn((crate::stage_render_binding::StageRenderEntity,
                Mesh3d(landscaping.clone()),
                MeshMaterial3d(stage_material.clone()),
                Transform::from_translation(instance.position),
                CameraSelectedGeometry::HeadquartersLandscaping,
                crate::afterglow::Planting("STG1BUSH.MOD"),
                crate::game::static_scene_rows::visual::StaticSceneRowAuxiliary{slot:instance.source_scene_slot},
            ));
        } else if heading_gate {
            // STG1DOOR uses 00409690, which disappears from the back view.
            entity.insert(CameraSelectedGeometry::HeadingGate {
                model_id: instance.model_id, heading: instance.heading,
            });
            entity.insert(crate::game::static_scene_rows::visual::StaticSceneRowVisual{slot:instance.source_scene_slot,externally_selected:true});
        }
    }
    for (slot, item) in stage.ground_items.iter().enumerate() {
        let Some((mesh, group)) = handles.get(&item.model_id) else { continue };
        commands.spawn((crate::stage_render_binding::StageRenderEntity,
            GroundItemVisual { slot, model_id: item.model_id },
            Mesh3d(mesh.clone()),
            MeshMaterial3d(match *group {
                7 => stage_material.clone(),
                70 => object_material.clone(),
                71 => common_material.clone(),
                other => panic!("unsupported Stage 11 model texture group {other}"),
            }),
            Transform::from_translation(Vec3::new(
                item.position.x as f32 / 65536.0 * WORLD_SCALE,
                0.0,
                item.position.z as f32 / 65536.0 * WORLD_SCALE,
            )),
        ));
    }
    info!("loaded {} PC stage model instances", art.instances.len());
}

fn attach_vehicle_models(
    mut commands: Commands,
    handles: Res<StageMeshHandles>,
    vehicles: Query<Entity, (With<VehicleBrain>, Without<VehicleVisualAttached>)>,
) {
    for entity in &vehicles {
        commands
            .entity(entity)
            .insert((
                VehicleVisualAttached,
                crate::stage_render_binding::StageRenderAttachment,
                Transform::default(),
                Visibility::Visible,
            ))
            .with_children(|children| {
                for id in [0x11, 0x41] {
                    if let Some(mesh) = handles.meshes.get(&id) {
                        let mut part = children.spawn((crate::stage_render_binding::StageRenderEntity,
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(handles.object_material.clone()),
                            Transform::default(),
                        ));
                        crate::afterglow::SetPiece::attach_common(&mut part, id, None);
                    }
                }
            });
    }
}

fn sync_vehicle_models(
    mut vehicles: Query<(&Body, &Fighter, &mut Transform), With<VehicleVisualAttached>>,
) {
    for (body, fighter, mut transform) in &mut vehicles {
        transform.translation = Vec3::new(body.position.x, 0.0, body.position.y);
        transform.rotation = Quat::from_rotation_y(fighter.facing.x.atan2(-fighter.facing.y));
    }
}

fn attach_runtime_objects(
    mut commands: Commands,
    handles: Res<StageMeshHandles>,
    objects: Query<(Entity, &WorldObjectVisual), Without<crate::stage_render_binding::StageRenderAttachment>>,
) {
    for (entity, object) in &objects {
        let Some(mesh) = handles.meshes.get(&object.model_id) else {
            error!("missing runtime stage model {:#x}", object.model_id);
            continue;
        };
        crate::afterglow::SetPiece::attach_common(&mut commands.entity(entity), object.model_id, None);
        commands.entity(entity).insert((crate::stage_render_binding::StageRenderAttachment,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(handles.object_material.clone()),
            Transform::from_translation(object.position).with_rotation(Quat::from_rotation_y(
                -(object.heading as f32) * std::f32::consts::TAU / 65536.0,
            )),
        ));
    }
}

///Runtime Props use the same canonical model/pose fields as staticProps.
///WorldObjectVisual is initial attachment metadata, not a frozen model owner.
fn sync_runtime_props(handles:Res<StageMeshHandles>,
    mut objects:Query<(&Prop,&WorldObjectVisual,&mut Mesh3d,&mut Transform,&mut Visibility)>,
){
    for(prop,_,mut mesh,mut pose,mut visibility)in &mut objects{
        if prop.model_id==0x37{*visibility=Visibility::Hidden;continue}
        let Some(source)=handles.meshes.get(&prop.model_id)else{
            error!("runtime Prop model{:#x} has no source mesh",prop.model_id);*visibility=Visibility::Hidden;continue
        };
        mesh.0=source.clone();*visibility=Visibility::Visible;
        let xz=prop.source_position.world();pose.translation=Vec3::new(xz.x,super::world_collision::FixedPoint::height_world(prop.bounce_y_fixed),xz.y);
        let angle=|v:i16|-f32::from(v)*std::f32::consts::TAU/65536.0;
        pose.rotation=Quat::from_rotation_y(angle(prop.source_heading))*Quat::from_rotation_x(angle(prop.tilt_angle))*Quat::from_rotation_z(angle(prop.roll_angle));
    }
}

/// Reuse the recovered PC draw decision rather than moving the camera or
/// making arbitrary foreground walls transparent.
fn sync_camera_selected_geometry(
    run: Res<StageRun>,
    heading: Res<super::camera_heading::CameraHeading>,
    handles: Res<StageMeshHandles>,
    mut parts: Query<(&CameraSelectedGeometry, &mut Mesh3d, &mut Visibility)>,
) {
    use fighting_force_pc_core::pc_scene_model_callbacks::{
        submit_models, CallbackKind, ObjectAngles, SceneCallbackContext,
    };
    let draws = submit_models(CallbackKind::Hq1, 0x38,
        ObjectAngles { x: 0, y: 0, z: 0 },
        SceneCallbackContext {
            stage_state: run.source_stage_state(), camera_heading: i32::from(heading.current),
            // HQ does not consult these generic callback inputs.
            visible: true, camera_depth_fixed: 0, initial_light: 0,
            animated_z_offset_fixed: 0, facing_player_y_angle: 0,
            final_car_vertical_fixed: 0, final_car_turn: 0,
        });
    for (part, mut mesh, mut visibility) in &mut parts {
        let gated_draws;
        let draw = match part {
            CameraSelectedGeometry::HeadquartersBuilding => draws.iter().find(|draw| draw.model_id != 0x3b),
            CameraSelectedGeometry::HeadquartersLandscaping => draws.iter().find(|draw| draw.model_id == 0x3b),
            CameraSelectedGeometry::HeadingGate { model_id, heading: object_heading } => {
                gated_draws = submit_models(CallbackKind::HeadingGate, *model_id,
                    ObjectAngles { x: 0, y: *object_heading, z: 0 },
                    SceneCallbackContext {
                        stage_state: run.source_stage_state(), camera_heading: i32::from(heading.current),
                        visible: true, camera_depth_fixed: 0, initial_light: 0,
                        animated_z_offset_fixed: 0, facing_player_y_angle: 0,
                        final_car_vertical_fixed: 0, final_car_turn: 0,
                    });
                gated_draws.first()
            }
        };
        *visibility = if draw.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        if let Some(draw) = draw {
            let selected = handles.meshes.get(&draw.model_id).expect("PC HQ variant mesh loaded");
            if mesh.0.id() != selected.id() {
                info!("PC camera-selected scene model={:#x} phase={} yaw={}",
                    draw.model_id, run.source_stage_state(), heading.current);
                mesh.0 = selected.clone();
            }
        }
    }
}

fn sync_static_visibility(
    rails: Res<crate::game::rail_weapon::ExtractedRails>,
    props: Query<&Prop>,
    handles: Res<StageMeshHandles>,
    sequence: Option<Res<crate::scripted_object_runtime::SequenceObjects>>,
    collision: Res<crate::world_collision::WorldCollision>,
    mut models: Query<(&StaticVisual, Option<&crate::game::static_scene_rows::visual::StaticSceneRowVisual>, &mut Visibility, &mut Mesh3d, &mut Transform)>,
) {
    for (model, source_slot, mut visibility, mut mesh, mut transform) in &mut models {
        // Rail extraction mutates a scene object, not a destructible Prop.
        if let Some(broken)=collision.extraction_regions().iter()
            .find(|region|source_slot.map_or(region.source_mpd_offset==model.source_mpd_offset,|slot|region.source_scene_slot==slot.slot)).map(|region|rails.model(region)) {
            if let Some(replacement)=handles.meshes.get(&broken) {mesh.0=replacement.clone();}
            *visibility=Visibility::Visible;
            continue;
        }
        if !model.destructible {
            continue;
        }
        let prop = props
            .iter()
            .find(|prop| prop.source_mpd_offset == model.source_mpd_offset);
        *visibility = if prop.is_some_and(|prop| {
            prop.collision_code > 0
                || !matches!(
                    prop.kind,
                    super::content::PropKind::Crate
                )
        }) {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if let Some(prop) = prop {
            if let Some(body) = crate::game::parked_wheels::visual::body_transform(collision.executable(), prop) {
                *transform = body;
            } else if prop.uses_simple_motion_pose() {
                let angle = |value: i16| f32::from(value) * std::f32::consts::TAU / 65536.0;
                transform.translation.y = super::world_collision::FixedPoint::height_world(prop.bounce_y_fixed);
                transform.rotation = Quat::from_rotation_y(-angle(prop.source_heading))
                    * Quat::from_rotation_x(-angle(prop.tilt_angle))
                    * Quat::from_rotation_z(-angle(prop.roll_angle));
            }
            if prop.traffic_speed.is_some() {
                let position = prop.source_position.world();
                transform.translation.x = position.x;
                transform.translation.z = position.y;
                transform.translation.y = super::world_collision::FixedPoint::height_world(
                    prop.bounce_y_fixed,
                );
                if matches!(prop.model_id, 0x55..=0x58) {
                    transform.rotation = Quat::from_rotation_y(
                        -(prop.source_heading as f32) * std::f32::consts::TAU / 65536.0,
                    ) * Quat::from_rotation_x(
                        -(prop.bounce_angle as f32) * std::f32::consts::TAU / 65536.0,
                    );
                }
            }
            if let Some(motion) = prop.gate_motion {
                let position = prop.source_position.world();
                transform.translation.x = position.x;
                transform.translation.z = position.y;
                // Stage MOD vertices mirror local Z in Bevy, reversing the
                // source's X rotation from the generic 004096e0 callback.
                transform.rotation = Quat::from_rotation_y(
                    -(prop.source_heading as f32) * std::f32::consts::TAU / 65536.0,
                ) * Quat::from_rotation_x(
                    -(motion.angle as f32) * std::f32::consts::TAU / 65536.0,
                );
            }
            if let Some(object) = sequence.as_ref().and_then(|s|s.placement(prop.source_mpd_offset)) {
                if object.model_id == 0x37 { *visibility = Visibility::Hidden; continue; }
                *transform = crate::stage_scene_visual::source_object_transform(collision.executable(),object)
                    .expect("source sequence object draw tables");
            }
            if let Some(updated) = handles.meshes.get(&prop.model_id) {
                if mesh.0 != *updated {
                    mesh.0 = updated.clone();
                    info!(
                        "stage object {:#x} switched to PC model {:#x}",
                        model.source_mpd_offset, prop.model_id
                    );
                }
            }
        }
    }
}






impl StageVisualAssets{
    pub(crate) fn validate_render_data(&self)->Result<(),String>{
        for model in self.models.values(){if !matches!(model.group,0|7|70|71){return Err(format!("stage11 unsupported texture group {}",model.group))}}
        for row in &self.instances{self.mesh(row.model_id)?;if row.model_id==0x38{self.mesh(0x3b)?;}}
        Ok(())
    }
    pub(crate) fn render_topology(&self)->[u8;32]{
        let mut hash=blake3::Hasher::new();hash.update(b"Stage11");
        for row in &self.instances{hash.update(&row.source_scene_slot.to_le_bytes());hash.update(&row.source_mpd_offset.to_le_bytes());hash.update(&row.model_id.to_le_bytes());hash.update(&row.heading.to_le_bytes());for v in row.position.to_array(){hash.update(&v.to_bits().to_le_bytes());}}
        *hash.finalize().as_bytes()
    }
}
pub(crate) fn validate_render_world(world:&World)->Result<(),String>{
    if !world.contains_resource::<crate::content::StageBlueprint>(){return Err("stage11 render blueprint absent".into())}Ok(())
}
pub(crate) fn release_render_cache(world:&mut World){
    world.remove_resource::<StageMeshHandles>();
    let attached:Vec<_>=world.query_filtered::<Entity,With<VehicleVisualAttached>>().iter(world).collect();
    for entity in attached{world.entity_mut(entity).remove::<VehicleVisualAttached>();}
}

pub(crate) fn rebuild_live_attachments(world:&mut World)->Result<(),String>{
    use bevy::ecs::system::RunSystemOnce;
    world.run_system_once(attach_vehicle_models).map_err(|e|format!("vehicle render attachments: {e}"))?;
    world.run_system_once(attach_runtime_objects).map_err(|e|format!("object render attachments: {e}"))?;
    Ok(())
}








