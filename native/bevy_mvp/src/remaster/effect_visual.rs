//! Reusable source effects renderer for every native stage. Scene geometry
//! and gameplay remain separate; actual stage/common registrations own art.
use super::game::{StageRun,world_items::{ItemLocation,WorldItems},
    world_effects::{BlastView,DebrisSpriteView,ReactionBlastView,WorldEffects}};
use super::presentation::FollowCamera;
use super::stage_visual::item_visual;
use bevy::{asset::RenderAssetUsages,prelude::*,render::render_resource::{Extent3d,Face,
    PrimitiveTopology,TextureDimension,TextureFormat}};
use fighting_force_pc_core::{pc_asset_repository::AssetRepository,pc_assets,
    pc_character_texture_pages::{Descriptor,TexturePages},pc_registered_model_lookup::RegisteredModels};
use std::{collections::{HashMap,HashSet},path::Path};
const WORLD_SCALE:f32=1.0/256.0;
// Shared point-sprite families; ground flash36f reuses the same atlas/material pipeline.
const POINT_SPRITE_MODELS: [i32;8]=[0x366,0x367,0x36f,0x36d,0x36a,0x370,0x368,0x369];
const POINT_SPRITE_COUNT: usize = POINT_SPRITE_MODELS.len();
const POINT_SPRITE_LIFETIMES: [usize;POINT_SPRITE_COUNT]=[14,28,4,8,56,32,28,28];
pub(crate) fn point_sprite_lifetimes() -> impl Iterator<Item=(i32,usize)> {
    POINT_SPRITE_MODELS.into_iter().zip(POINT_SPRITE_LIFETIMES)
}
fn scene_sprite_style(kind: usize, age: usize) -> fighting_force_pc_core::pc_effect_sprite::EffectSpriteStyle {
    fighting_force_pc_core::pc_effect_sprite::effect_sprite_style(POINT_SPRITE_MODELS[kind],age as i16)
        .expect("known source point-sprite family")
}

struct EffectAtlas {
    sheet: pc_assets::RgbaSheet,
    descriptors: Vec<Descriptor>,
}

impl EffectAtlas {
    fn from_stage(repository: &AssetRepository, stage:&crate::stage_catalog::StageId) -> Result<Self, String> {
        let pdt = repository.read_record(&stage.stage_wad(), "FXSPRITE.PDT")?;
        let mut pages = TexturePages::default();
        pages.append_normal_group(&pdt.region[..pdt.declared_len], false)?;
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
        Ok(Self {
            sheet: pc_assets::RgbaSheet {
                width: 1024,
                height: 1024,
                pixels,
            },
            descriptors: pages.descriptors,
        })
    }

    fn uv_corners(&self, ordinal: usize, reversed: bool) -> Result<[[f32; 2]; 4], String> {
        let index = ordinal
            .checked_mul(2)
            .and_then(|index| index.checked_add(usize::from(reversed)))
            .ok_or("MOD texture ordinal overflow")?;
        let descriptor = self
            .descriptors
            .get(index)
            .ok_or_else(|| format!("MOD descriptor {index} outside group"))?;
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


#[derive(Resource)]
pub struct EffectVisualAssets {
    models:HashMap<i32,pc_assets::Model>,atlas:EffectAtlas,unsupported:Vec<String>,
}
impl EffectVisualAssets {
    pub fn from_stage(repository:&AssetRepository,_root:&Path,stage:&crate::stage_catalog::StageId)->Result<Self,String>{
        //The dedicated Stage11 extractor is the verified final aggregate
        //for31510/412120, including its aliases. Later stages use the separate
        //ordered stage/common registry; do not substitute another stage.
        let bindings:Vec<_>=if stage.as_str()=="11" {
            fighting_force_pc_core::pc_stage11_scene_catalog::opening_models()?.iter().map(|&(id,record,texture_group)|
                (id,fighting_force_pc_core::pc_registered_model_lookup::ModelRegistration{record,texture_group})).collect()
        } else {RegisteredModels::from_stage(stage.as_str())?.iter().collect()};
        let mut models=HashMap::new();let mut unsupported=Vec::new();
        for (id,binding) in bindings.into_iter().filter(|(_,binding)|binding.texture_group==0){
            let record=repository.read_record(&stage.models_wad(),binding.record)?;
            match pc_assets::model(&record.region[..record.declared_len]){
                Ok(model)=>{models.insert(id,model);},
                Err(error) if matches!(id,0x25b|0x25c|0x25e)=>return Err(format!("stage{} required effect{id:#x} {}: {error}",stage.as_str(),binding.record)),
                Err(error)=>unsupported.push(format!("{id:#x} {}: {error}",binding.record)),
            }
        }
        Ok(Self{models,atlas:EffectAtlas::from_stage(repository,stage)?,unsupported})
    }
    fn mesh(&self, id: i32) -> Result<Mesh, String> {
        let model = self
            .models
            .get(&id)
            .ok_or_else(|| format!("missing model {id}"))?;
        let atlas=&self.atlas;
        let mut positions = Vec::with_capacity(model.triangles.len() * 6);
        let mut uvs = Vec::with_capacity(positions.capacity());
        for (triangle, surface) in model
            .triangles
            .iter()
            .zip(&model.surfaces)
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
                    let vertex = model.vertices[triangle[corner]];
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
#[derive(Resource)]
pub(crate) struct EffectSpriteAtlasHandles {
    pub texture:Handle<Image>,pub uvs:Vec<[[f32;2];4]>,pub source_sizes:Vec<[u16;2]>,
}
#[derive(Resource)]
struct EffectMeshHandles {
    meshes:HashMap<i32,Handle<Mesh>>,materials:HashMap<i32,Handle<StandardMaterial>>,
    debris_meshes:[Vec<Handle<Mesh>>;POINT_SPRITE_COUNT],debris_materials:[Vec<Handle<StandardMaterial>>;POINT_SPRITE_COUNT],
    debris_source_sizes:[Vec<[u16;2]>;POINT_SPRITE_COUNT],
    owned:EffectOwnedAssets,
}
struct EffectOwnedAssets {
    meshes:Vec<Handle<Mesh>>,materials:Vec<Handle<StandardMaterial>>,texture:Handle<Image>,
}
pub struct EffectsVisualPlugin;
impl Plugin for EffectsVisualPlugin {
    fn build(&self,app:&mut App){
        app.add_plugins((crate::jet_ribbon_visual::JetRibbonVisualPlugin,
            crate::line_effect_visual::LineEffectVisualPlugin,
            crate::casing_visual::CasingVisualPlugin))
            .add_systems(PostStartup,setup_effects.run_if(bevy::ecs::schedule::common_conditions::resource_exists::<EffectVisualAssets>)).add_systems(Update,(
            (attach_missile_models,sync_missile_models).chain(),
            inject_blast_fixture.before(sync_blast_visuals),
            inject_explosion_fixture.before(attach_debris_sprites),sync_blast_visuals,
            (attach_reaction_blasts,sync_reaction_blasts).chain(),
            (attach_debris_sprites,sync_debris_sprites).chain(),
            (attach_car_fragments,sync_car_fragments).chain(),
        ).run_if(crate::stage_render_binding::ordinary_projection_active).run_if(bevy::ecs::schedule::common_conditions::resource_exists::<EffectMeshHandles>));
    }
}
#[derive(Component)]
pub(crate) struct MissileVisual(usize);


#[derive(Component)]
#[require(bevy::light::NotShadowCaster)]
struct BlastVisual(usize);

#[derive(Component)]
#[require(bevy::light::NotShadowCaster)]
struct ReactionBlastVisual(usize);

#[derive(Component)]
#[require(bevy::light::NotShadowCaster)]
struct DebrisSpriteVisual(usize);

/// Developer capture input; coordinates use the native stage world metres.
#[derive(Resource)]
pub struct BlastFixture {
    pub position: [i32; 3],
    pub age: i16,
    pub placed: bool,
}

#[derive(Resource)]
pub struct ExplosionFixture {
    pub model_id: i32,
    pub position: [i32; 3],
    pub age: i16,
    pub placed: bool,
}

#[derive(Component)]
pub(crate) struct ModelFragmentVisual(usize);

fn smoke_quad(uv: [[f32; 2]; 4]) -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    let corners = [
        [-0.5, 0.5, 0.0],
        [0.5, 0.5, 0.0],
        [0.5, -0.5, 0.0],
        [-0.5, -0.5, 0.0],
    ];
    let order = [0, 1, 2, 0, 2, 3];
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION,
        order.map(|corner| corners[corner]).to_vec());
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0,
        order.map(|corner| uv[corner]).to_vec());
    mesh.compute_flat_normals();
    mesh
}

///CPU-validated effect projection rebuild, applied after new stage/item handles.
///None means an explicitly headless World, not fabricated empty GPU assets.
pub(crate) struct PreparedEffectRender {gpu:Option<PreparedEffectGpu>}
struct PreparedEffectGpu {
    texture:Image,models:Vec<(i32,Mesh)>,
    debris_meshes:[Vec<Mesh>;POINT_SPRITE_COUNT],debris_alpha:[Vec<f32>;POINT_SPRITE_COUNT],debris_sizes:[Vec<[u16;2]>;POINT_SPRITE_COUNT],
    uvs:Vec<[[f32;2];4]>,source_sizes:Vec<[u16;2]>,
}
fn graphics_available(world:&World)->Result<bool,String>{
    let present=[world.contains_resource::<Assets<Mesh>>(),world.contains_resource::<Assets<StandardMaterial>>(),world.contains_resource::<Assets<Image>>()];
    if present.iter().all(|&p|!p){return Ok(false)}
    if present.iter().all(|&p|p){return Ok(true)}
    Err("effect projection needs all three GPU asset stores or an explicit headless World".into())
}
impl PreparedEffectRender {
    pub(crate) fn prepare(world:&World,art:&EffectVisualAssets)->Result<Self,String>{
        if !graphics_available(world)? {
            if world.contains_resource::<EffectMeshHandles>()||world.contains_resource::<EffectSpriteAtlasHandles>() {
                return Err("headless World retains an effect GPU cache without its stores".into());
            }
            return Ok(Self{gpu:None})
        }
        for unsupported in &art.unsupported {debug!("source non-polygon effect resource: {unsupported}");}
        let mut models=Vec::new();
        for &id in art.models.keys(){match art.mesh(id){
            Ok(mesh)=>models.push((id,mesh)),
            Err(error) if matches!(id,0x25b|0x25c|0x25e)=>return Err(format!("required effect{id:#x}: {error}")),
            Err(error)=>debug!("source non-polygon effect{id:#x}: {error}"),
        }}
        let mut debris_meshes:[Vec<Mesh>;POINT_SPRITE_COUNT]=std::array::from_fn(|_|Vec::new());
        let mut debris_alpha:[Vec<f32>;POINT_SPRITE_COUNT]=std::array::from_fn(|_|Vec::new());
        let mut debris_sizes:[Vec<[u16;2]>;POINT_SPRITE_COUNT]=std::array::from_fn(|_|Vec::new());
        for kind in 0..POINT_SPRITE_MODELS.len(){for age in 0..POINT_SPRITE_LIFETIMES[kind]{
            let style=scene_sprite_style(kind,age);let ordinal=style.ordinal as usize;
            let descriptor=art.atlas.descriptors.get(ordinal*2).ok_or("source point-sprite descriptor absent")?;
            debris_meshes[kind].push(smoke_quad(art.atlas.uv_corners(ordinal,false)?));
            debris_alpha[kind].push(if descriptor.flags&8!=0{1.0}else{style.light as f32/255.0});
            debris_sizes[kind].push(descriptor.size);
        }}
        let count=art.atlas.descriptors.len()/2;
        let uvs=(0..count).map(|ordinal|art.atlas.uv_corners(ordinal,false)).collect::<Result<Vec<_>,_>>()?;
        let source_sizes=(0..count).map(|ordinal|art.atlas.descriptors[ordinal*2].size).collect();
        let texture=Image::new(Extent3d{width:art.atlas.sheet.width,height:art.atlas.sheet.height,depth_or_array_layers:1},
            TextureDimension::D2,art.atlas.sheet.pixels.clone(),TextureFormat::Rgba8UnormSrgb,RenderAssetUsages::default());
        Ok(Self{gpu:Some(PreparedEffectGpu{texture,models,debris_meshes,debris_alpha,debris_sizes,uvs,source_sizes})})
    }
    pub(crate) fn apply(self,world:&mut World)->Result<(),String>{
        let admitted=self.admit(world)?;
        let borrowed=if admitted.0.is_some(){world.get_resource::<item_visual::ItemMeshHandles>().ok_or("effect apply requires newly installed stage/item handles")?.0.clone()}else{HashMap::new()};
        admitted.publish(world,borrowed); Ok(())
    }
    pub(crate) fn admit(self,backend:&World)->Result<AdmittedEffectRender,String>{
        if graphics_available(backend)?!=self.gpu.is_some(){return Err("effect graphics mode changed after preparation".into())}
        Ok(AdmittedEffectRender(self.gpu))
    }
}
///Borrowed stage models are supplied by the accepted stage generation, never
///looked up as an optional old-stage cache after outgoing ownership is released.
pub(crate) struct AdmittedEffectRender(Option<PreparedEffectGpu>);
impl AdmittedEffectRender{
    pub(crate) fn publish(self,world:&mut World,borrowed:HashMap<i32,(Handle<Mesh>,Handle<StandardMaterial>)>){
        let Some(prepared)=self.0 else{return};
        let texture=world.resource_mut::<Assets<Image>>().add(prepared.texture);
        let mut materials=world.resource_mut::<Assets<StandardMaterial>>();
        let blast=materials.add(StandardMaterial{base_color:Color::srgba(1.,1.,1.,128./255.),base_color_texture:Some(texture.clone()),alpha_mode:AlphaMode::Blend,unlit:true,cull_mode:Some(Face::Front),..default()});
        let reaction=materials.add(StandardMaterial{base_color:Color::srgba(1.,1.,1.,60./255.),base_color_texture:Some(texture.clone()),alpha_mode:AlphaMode::Blend,unlit:true,cull_mode:Some(Face::Front),..default()});
        let mut owned_materials=vec![blast.clone(),reaction.clone()];
        let debris_materials=prepared.debris_alpha.map(|frames|frames.into_iter().map(|alpha|{
            let material=materials.add(StandardMaterial{base_color:Color::srgba(1.,1.,1.,alpha),base_color_texture:Some(texture.clone()),alpha_mode:AlphaMode::Blend,unlit:true,double_sided:true,cull_mode:None,..default()});owned_materials.push(material.clone());material
        }).collect());
        drop(materials);
        let mut model_meshes=borrowed.iter().map(|(&id,(mesh,_))|(id,mesh.clone())).collect::<HashMap<_,_>>();
        let mut model_materials=borrowed.iter().map(|(&id,(_,material))|(id,material.clone())).collect::<HashMap<_,_>>();
        let mut meshes=world.resource_mut::<Assets<Mesh>>();let mut owned_meshes=Vec::new();
        for(id,mesh)in prepared.models{let mesh=meshes.add(mesh);owned_meshes.push(mesh.clone());model_meshes.insert(id,mesh);model_materials.insert(id,if id==0x25e{reaction.clone()}else{blast.clone()});}
        let debris_meshes=prepared.debris_meshes.map(|frames|frames.into_iter().map(|mesh|{let mesh=meshes.add(mesh);owned_meshes.push(mesh.clone());mesh}).collect());
        drop(meshes);
        let views=world.iter_entities().filter(|entity|entity.contains::<MissileVisual>()||entity.contains::<BlastVisual>()||entity.contains::<ReactionBlastVisual>()||entity.contains::<DebrisSpriteVisual>()||entity.contains::<ModelFragmentVisual>()||entity.contains::<crate::casing_visual::ShotgunCasingVisual>()).map(|entity|entity.id()).collect::<Vec<_>>();
        for entity in views{world.despawn(entity);}
        if let Some(old)=world.remove_resource::<EffectMeshHandles>(){
            //ONLY our own allocations. Borrowed stage meshes/materials belong
            //to StageRender and can remain live in other stage projections.
            for mesh in old.owned.meshes{world.resource_mut::<Assets<Mesh>>().remove(mesh.id());}
            for material in old.owned.materials{world.resource_mut::<Assets<StandardMaterial>>().remove(material.id());}
            world.resource_mut::<Assets<Image>>().remove(old.owned.texture.id());
        }
        world.insert_resource(EffectSpriteAtlasHandles{texture:texture.clone(),uvs:prepared.uvs,source_sizes:prepared.source_sizes});
        world.insert_resource(EffectMeshHandles{meshes:model_meshes,materials:model_materials,debris_meshes,debris_materials,debris_source_sizes:prepared.debris_sizes,
            owned:EffectOwnedAssets{meshes:owned_meshes,materials:owned_materials,texture}});
    }
}
fn setup_effects(world:&mut World){
    let prepared=PreparedEffectRender::prepare(world,world.resource::<EffectVisualAssets>());
    match prepared.and_then(|prepared|prepared.apply(world)){Ok(())=>{},Err(error)=>error!("source effects setup: {error}")}
}
fn attach_missile_models(
    mut commands: Commands,
    items: Res<WorldItems>,
    handles: Res<EffectMeshHandles>,
    visuals: Query<&MissileVisual>,
) {
    if !items.is_changed() && !handles.is_changed() { return; }
    let existing: HashSet<_> = visuals.iter().map(|visual| visual.0).collect();
    for (slot, item) in items.slots.iter().enumerate() {
        if item.location != ItemLocation::InFlight || existing.contains(&slot) { continue; }
        let (Some(mesh), Some(material)) = (
            handles.meshes.get(&item.model_id),
            handles.materials.get(&item.model_id),
        ) else {
            error!("missile item slot {slot} model {:#x} has no source MOD", item.model_id);
            continue;
        };
        commands.spawn((
            MissileVisual(slot), Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()),
            Transform::from_translation(Vec3::new(
                item.position.x as f32 / 65536.0 * WORLD_SCALE,
                -(item.y_fixed as f32) / 65536.0 * WORLD_SCALE,
                item.position.z as f32 / 65536.0 * WORLD_SCALE,
            )).with_rotation(Quat::from_rotation_y(
                -(item.heading as f32) * std::f32::consts::TAU / 65536.0,
            )),
        ));
    }
}

fn sync_missile_models(
    mut commands: Commands,
    items: Res<WorldItems>,
    handles: Res<EffectMeshHandles>,
    mut visuals: Query<(Entity, &MissileVisual, &mut Transform, &mut Mesh3d)>,
) {
    if !items.is_changed() && !handles.is_changed() { return; }
    for (entity, visual, mut transform, mut mesh) in &mut visuals {
        let Some(item) = items.slots.get(visual.0)
            .filter(|item| item.location == ItemLocation::InFlight)
        else {
            commands.entity(entity).despawn();
            continue;
        };
        if let Some(source_mesh) = handles.meshes.get(&item.model_id) {
            mesh.0 = source_mesh.clone();
        }
        transform.translation = Vec3::new(
            item.position.x as f32 / 65536.0 * WORLD_SCALE,
            -(item.y_fixed as f32) / 65536.0 * WORLD_SCALE,
            item.position.z as f32 / 65536.0 * WORLD_SCALE,
        );
        transform.rotation = Quat::from_rotation_y(
            -(item.heading as f32) * std::f32::consts::TAU / 65536.0,
        );
    }
}

/// Move along the camera ray, preserving the projected centre while using
/// source depth-minus-bias for both depth and apparent billboard size.
fn source_sprite_depth_position(position: Vec3, camera: &Transform, bias: i32) -> Option<Vec3> {
    if bias == 0 {return Some(position);}
    let delta=position-camera.translation;
    let depth=-(camera.rotation.conjugate()*delta).z;
    let adjusted=depth-bias as f32*WORLD_SCALE;
    if adjusted<=0.0 {return None;}
    Some(camera.translation+delta*(adjusted/depth))
}

/// The source callback supplies descriptor dimensions and a size word;
/// Bevy's perspective camera supplies the vertical focal length.
fn source_sprite_scale(source_size: [u16; 2], size: f32, focal_pixels: f32) -> Vec3 {
    const HUD_SCALE_X: f32 = 639.0 / 320.0;
    const HUD_SCALE_Y: f32 = 479.0 / 240.0;
    Vec3::new(
        f32::from(source_size[0]) * HUD_SCALE_X * size * HUD_SCALE_X
            / (focal_pixels * 256.0),
        f32::from(source_size[1]) * HUD_SCALE_Y * size * HUD_SCALE_X
            / (focal_pixels * 256.0),
        1.0,
    )
}

fn fragment_transform(fragment: &fighting_force_pc_core::pc_car_final_effects::ModelFragmentView) -> Transform {
    let angle = |word: i16| word as f32 * std::f32::consts::TAU / 65536.0;
    Transform::from_translation(Vec3::new(
        fragment.position[0] as f32 / 65536.0 * WORLD_SCALE,
        -(fragment.position[1] as f32) / 65536.0 * WORLD_SCALE,
        fragment.position[2] as f32 / 65536.0 * WORLD_SCALE,
    )).with_rotation(
        Quat::from_rotation_y(-angle(fragment.angles[0]))
            * Quat::from_rotation_x(angle(fragment.angles[1]))
            * Quat::from_rotation_z(-angle(fragment.angles[2])),
    )
}

fn inject_blast_fixture(
    fixture: Option<ResMut<BlastFixture>>,
    run: Res<StageRun>,
    mut effects: ResMut<WorldEffects>,
) {
    let Some(mut fixture) = fixture else { return; };
    if !run.started || fixture.placed { return; }
    let slot = effects.fixture_blast(fixture.position, fixture.age);
    info!("developer BLAST1 fixture effect slot {slot:?} at age {}", fixture.age);
    fixture.placed = true;
}

fn inject_explosion_fixture(
    fixture: Option<ResMut<ExplosionFixture>>,
    run: Res<StageRun>,
    mut effects: ResMut<WorldEffects>,
) {
    let Some(mut fixture) = fixture else { return; };
    if !run.started || fixture.placed { return; }
    let slot = effects.fixture_explosion(fixture.model_id, fixture.position, fixture.age);
    info!("developer explosion fixture effect slot {slot:?} at age {}", fixture.age);
    fixture.placed = true;
}

fn sync_blast_visuals(
    mut commands: Commands,
    effects: Res<WorldEffects>,
    handles: Res<EffectMeshHandles>,
    mut visuals: Query<(Entity, &BlastVisual, &mut Transform, &mut Mesh3d, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    if !effects.is_changed() && !handles.is_changed() { return; }
    let current: HashMap<_, _> = effects.blasts().into_iter()
        .map(|blast| (blast.slot, blast)).collect();
    for (entity, visual, mut transform, mut mesh, mut material) in &mut visuals {
        let Some(blast) = current.get(&visual.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        *transform = blast_transform(blast);
        if let (Some(next_mesh),Some(next_material))=(handles.meshes.get(&blast.model_id),handles.materials.get(&blast.model_id)) {
            mesh.0=next_mesh.clone();material.0=next_material.clone();
        }
    }
    let existing: HashSet<_> = visuals.iter().map(|(_, visual, _, _, _)| visual.0).collect();
    for blast in current.values() {
        if !existing.contains(&blast.slot) {
            let (Some(mesh),Some(material))=(handles.meshes.get(&blast.model_id),handles.materials.get(&blast.model_id)) else {
                error!("source blast model {:#x} has no mesh/material",blast.model_id);continue;
            };
            commands.spawn((
                BlastVisual(blast.slot),
                Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()),
                blast_transform(blast),
            ));
        }
    }
}

// BLAST1/2 are flat and the lower edge of BLAST3 is at local Y=0.
// 00423ea0 draws terrain at constant far depth. Bevy uses true depth,
// so separate ground rings by a quarter of a PC unit (<1 mm). Leave
// airborne effects and the underlying world records where they are.
fn blast_origin([x, y, z]: [i32; 3]) -> Vec3 {
    let units = WORLD_SCALE / 65536.0;
    let height = if y == 0 {
        WORLD_SCALE / 4.0
    } else {
        -(y as f32) * units
    };
    Vec3::new(x as f32 * units, height, z as f32 * units)
}

fn blast_transform(blast: &BlastView) -> Transform {
    // PC 00445bb0 draws BLAST1 at (age << 12) in 16.16 scale.
    // StageArt::mesh already bakes the source baseX180 and Y-up conversion.
    // Conjugate the remaining rotations through that localZ reflection.
    let angle = |word: i16| word as f32 * std::f32::consts::TAU / 65536.0;
    Transform::from_translation(blast_origin(blast.position))
        .with_rotation(
            Quat::from_rotation_y(-angle(blast.angles[0]))
                * Quat::from_rotation_x(-angle(blast.angles[1]))
                * Quat::from_rotation_z(angle(blast.angles[2])),
        )
        .with_scale(Vec3::splat(blast.age as f32 / 16.0))
}

fn attach_reaction_blasts(
    mut commands: Commands,
    effects: Res<WorldEffects>,
    handles: Res<EffectMeshHandles>,
    visuals: Query<&ReactionBlastVisual>,
) {
    if !effects.is_changed() && !handles.is_changed() { return; }
    let existing: HashSet<_> = visuals.iter().map(|visual| visual.0).collect();
    let (Some(mesh), Some(material)) = (handles.meshes.get(&0x25e), handles.materials.get(&0x25e)) else {
        error!("BLAST3.MOD model 0x25e has no source mesh or material");
        return;
    };
    for blast in effects.reaction_blasts() {
        if !existing.contains(&blast.slot) {
            commands.spawn((
                ReactionBlastVisual(blast.slot), Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()), reaction_blast_transform(&blast),
            ));
            info!("attached PC BLAST3 effect slot {} age {}", blast.slot, blast.age);
        }
    }
}

fn sync_reaction_blasts(
    mut commands: Commands,
    effects: Res<WorldEffects>,
    mut visuals: Query<(Entity, &ReactionBlastVisual, &mut Transform)>,
) {
    if !effects.is_changed() { return; }
    let current: HashMap<_, _> = effects.reaction_blasts().into_iter()
        .map(|blast| (blast.slot, blast)).collect();
    for (entity, visual, mut transform) in &mut visuals {
        let Some(blast) = current.get(&visual.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        *transform = reaction_blast_transform(blast);
    }
}

fn reaction_blast_transform(blast: &ReactionBlastView) -> Transform {
    let angle = |word: i16| word as f32 * std::f32::consts::TAU / 65536.0;
    // `0044b740`: (age << 13) * EXE double at 0045e020.
    const SCALE_PER_AGE: f32 = 8192.0 * 3.0601628e-5;
    Transform::from_translation(blast_origin(blast.position)).with_rotation(
        Quat::from_rotation_y(-angle(blast.angles[0]))
            * Quat::from_rotation_x(angle(blast.angles[1]))
            * Quat::from_rotation_z(-angle(blast.angles[2])),
    ).with_scale(Vec3::splat(f32::from(blast.age) * SCALE_PER_AGE))
}

fn debris_frame(debris: &DebrisSpriteView) -> Option<(usize, usize)> {
    let kind = POINT_SPRITE_MODELS.iter().position(|model| *model==debris.model_id)?;
    let age = usize::try_from(debris.age).ok()?;
    (age < POINT_SPRITE_LIFETIMES[kind]).then_some((kind, age))
}

fn attach_debris_sprites(
    mut commands: Commands,
    effects: Res<WorldEffects>,
    handles: Res<EffectMeshHandles>,
    visuals: Query<&DebrisSpriteVisual>,
) {
    if !effects.is_changed() && !handles.is_changed() { return; }
    let existing: HashSet<_> = visuals.iter().map(|visual| visual.0).collect();
    for debris in effects.debris_sprites() {
        if existing.contains(&debris.slot) { continue; }
        let Some((kind, age)) = debris_frame(&debris) else { continue; };
        commands.spawn((
            DebrisSpriteVisual(debris.slot),
            Mesh3d(handles.debris_meshes[kind][age].clone()),
            MeshMaterial3d(handles.debris_materials[kind][age].clone()),
            Transform::default(),
        ));
    }
}

fn sync_debris_sprites(
    mut commands: Commands,
    effects: Res<WorldEffects>,
    handles: Res<EffectMeshHandles>,
    plumes: Option<Res<crate::afterglow::Plumes>>,
    camera: Query<(&Transform, &Projection), (With<FollowCamera>, Without<DebrisSpriteVisual>)>,
    mut visuals: Query<(
        Entity, &DebrisSpriteVisual, &mut Transform, &mut Mesh3d,
        &mut MeshMaterial3d<StandardMaterial>,
    ), Without<FollowCamera>>,
) {
    let Ok((camera, projection)) = camera.single() else { return; };
    let Projection::Perspective(perspective) = projection else { return; };
    let focal_pixels = 480.0 / (2.0 * (perspective.fov * 0.5).tan());
    let current: HashMap<_, _> = effects.debris_sprites().into_iter()
        .map(|debris| (debris.slot, debris)).collect();
    for (entity, visual, mut transform, mut mesh, mut material) in &mut visuals {
        let Some(debris) = current.get(&visual.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        let Some((kind, age)) = debris_frame(debris) else {
            commands.entity(entity).despawn();
            continue;
        };
        let position = Vec3::new(
            debris.position[0] as f32 / 65536.0 * WORLD_SCALE,
            -(debris.position[1] as f32) / 65536.0 * WORLD_SCALE,
            debris.position[2] as f32 / 65536.0 * WORLD_SCALE,
        );
        let Some(position)=source_sprite_depth_position(position,camera,
            fighting_force_pc_core::pc_effect_sprite::effect_sprite_depth_bias(debris.model_id)) else {
            commands.entity(entity).despawn();
            continue;
        };
        transform.translation = position;
        transform.rotation = camera.rotation;
        transform.scale = source_sprite_scale(
            handles.debris_source_sizes[kind][age], scene_sprite_style(kind,age).size as f32, focal_pixels,
        );
        if let Some(puff) = plumes.as_ref().and_then(|bank| bank.at(debris.model_id, debris.age)) {
            mesh.0 = puff.mesh.clone();
            material.0 = puff.material.clone();
        } else {
            mesh.0 = handles.debris_meshes[kind][age].clone();
            material.0 = handles.debris_materials[kind][age].clone();
        }
    }
}

pub(crate) fn attach_car_fragments(
    mut commands: Commands,
    effects: Res<WorldEffects>,
    handles: Res<item_visual::ItemMeshHandles>,
    visuals: Query<&ModelFragmentVisual>,
) {
    if !effects.is_changed() && !handles.is_changed() { return; }
    let existing: HashSet<_> = visuals.iter().map(|visual| visual.0).collect();
    for fragment in effects.fragments() {
        if existing.contains(&fragment.slot) { continue; }
        let Some((mesh, material)) = handles.0.get(&fragment.model_id) else {
            error!("fragment model {:#x} has no source MOD", fragment.model_id);
            continue;
        };
        commands.spawn((
            ModelFragmentVisual(fragment.slot),
            Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()),
            fragment_transform(&fragment),
        ));
    }
}

pub(crate) fn sync_car_fragments(
    mut commands: Commands,
    effects: Res<WorldEffects>,
    handles: Res<item_visual::ItemMeshHandles>,
    mut visuals: Query<(Entity, &ModelFragmentVisual, &mut Transform, &mut Mesh3d)>,
) {
    if !effects.is_changed() && !handles.is_changed() { return; }
    let current: HashMap<_, _> = effects.fragments().into_iter()
        .map(|fragment| (fragment.slot, fragment)).collect();
    for (entity, visual, mut transform, mut mesh) in &mut visuals {
        let Some(fragment) = current.get(&visual.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        if let Some((source_mesh, _)) = handles.0.get(&fragment.model_id) {
            mesh.0 = source_mesh.clone();
        }
        *transform = fragment_transform(fragment);
    }
}











