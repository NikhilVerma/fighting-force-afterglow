//! PC melee impact presentation shared by every native stage.
//! Gameplay owns the source effect and item pools; these entities only draw them.

use super::{
    game::{
        world_effects::{ExplosionSpriteView, WorldEffects},
        world_items::{ItemLocation, WorldItems},
    },
    presentation::FollowCamera,
};
use crate::stage_catalog::StageId;
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
};
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository,
    pc_assets,
    pc_character_texture_pages::{Descriptor, TexturePages},
    pc_effect_registry::{self,EffectDraw,EffectUpdate,ExplosionStyle},
};
use std::collections::{HashMap, HashSet};

#[path = "encoded_billboards.rs"]
pub(crate) mod encoded_billboards;

const WORLD_SCALE: f32 = 1.0 / 256.0;

#[derive(Resource,Clone)]
pub struct ImpactArt {
    pixels: Vec<u8>,
    descriptors: Vec<Descriptor>,
}

impl ImpactArt {
    pub fn from_stage(repository: &AssetRepository, stage: &StageId) -> Result<Self, String> {
        // PC 004292b0 installs group zero from each stage WAD before the other
        // groups. It uses the same FXSPRITE descriptor ordinals in every stage.
        Self::from_archive(repository,&stage.stage_wad())
    }
    pub(crate) fn pixels(&self)->&[u8]{&self.pixels}
    pub(crate) fn descriptors(&self)->&[Descriptor]{&self.descriptors}
    pub(crate) fn from_archive(repository:&AssetRepository,archive:&str)->Result<Self,String>{
        let record = repository.read_record(archive, "FXSPRITE.PDT")?;
        let mut pages = TexturePages::default();
        pages.append_normal_group(&record.region[..record.declared_len], false)?;
        let mut pixels = vec![0u8; 1024 * 1024 * 4];
        for page in 0..14 {
            let source = pages.source_page(page).ok_or("missing PC effect page")?;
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
            pixels,
            descriptors: pages.descriptors,
        })
    }

    fn frame(&self, kind: usize, frame: usize) -> (&Descriptor, [[f32; 2]; 4]) {
        // PC 00449110: model 0x361 starts at ordinal 7, 0x362 at 0x42.
        self.ordinal(if kind == 0 { 7 } else { 0x42 } + frame)
    }
    fn ordinal(&self, ordinal: usize) -> (&Descriptor, [[f32; 2]; 4]) {
        let descriptor = &self.descriptors[ordinal * 2];
        let [left, right, top, bottom] = descriptor.bounds;
        let page_x = f32::from(descriptor.page % 4);
        let page_y = f32::from(descriptor.page / 4);
        (
            descriptor,
            [
                [(page_x + left) / 4.0, (page_y + top) / 4.0],
                [(page_x + right) / 4.0, (page_y + top) / 4.0],
                [(page_x + right) / 4.0, (page_y + bottom) / 4.0],
                [(page_x + left) / 4.0, (page_y + bottom) / 4.0],
            ],
        )
    }
}

#[derive(Component)]
#[require(bevy::light::NotShadowCaster)]
struct ImpactPoint(usize);

#[derive(Component)]
#[require(bevy::light::NotShadowCaster)]
struct ImpactFlash(usize);
#[derive(Component)]
struct ScorePopupVisual(usize);

// Authored light imagery is visible geometry, never a physical shadow caster.
#[derive(Component)]
#[require(bevy::light::NotShadowCaster)]
struct ExplosionSpriteVisual(usize);

#[derive(Component)]
#[require(bevy::light::NotShadowCaster)]
struct SmokeVisual(SmokeSlot);
#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
enum SmokeSlot { Item(usize), Effect(usize) }

#[derive(Clone,Copy,Debug,Hash,PartialEq,Eq)]
struct ExplosionFrameKey {ordinal:i32,light:u32}
impl From<ExplosionStyle> for ExplosionFrameKey {
    fn from(style:ExplosionStyle)->Self{Self{ordinal:style.ordinal,light:style.light}}
}
#[derive(Clone)]
struct ExplosionFrame {mesh:Handle<Mesh>,material:Handle<StandardMaterial>,source_size:[u16;2]}
/// Prepare verified capabilities, not a list of models to draw. An admitted
/// live draw callback with an undefined style is rejected during projection.
fn explosion_style_inventory()->Result<Vec<ExplosionStyle>,String>{
    let models=pc_effect_registry::registered_models().filter(|&model|matches!(pc_effect_registry::draw(model),
        Ok(EffectDraw::ExplosionSprite|EffectDraw::GiantExplosionSprite))).collect::<Vec<_>>();
    let max_age=models.iter().filter_map(|&model|match pc_effect_registry::update(model){
        Ok(Some(EffectUpdate::Timed{last_visible_age}))=>Some(last_visible_age),_=>None}).max()
        .ok_or("explosion registry has no verified timed billboard")?;
    let mut styles=HashMap::new();
    for model in models {for age in 0..=max_age {
        //37F is registered but its source size is undefined. It gets no
        //invented asset; any LIVE37F is an explicit projection error below.
        if let Ok(style)=pc_effect_registry::explosion_style(model,age){styles.entry(ExplosionFrameKey::from(style)).or_insert(style);}
    }}
    let mut styles=styles.into_values().collect::<Vec<_>>();
    styles.sort_by_key(|style|(style.ordinal,style.light));
    if styles.is_empty(){return Err("explosion registry has no verified draw styles".into())}
    Ok(styles)
}
fn explosion_alpha(descriptor:&Descriptor,style:ExplosionStyle)->f32 {
    if descriptor.flags&8!=0{1.0}else{style.light as f32/255.0}
}

#[derive(Resource)]
struct ImpactHandles {
    smoke_frames: HashMap<ExplosionFrameKey,ExplosionFrame>,
    smoke_source_size: [u16; 2],
    point_mesh: Handle<Mesh>,
    point_materials: [Handle<StandardMaterial>; 2],
    opening_dust_materials: [Handle<StandardMaterial>;16],
    flash_meshes: [[Handle<Mesh>; 7]; 2],
    flash_materials: [[Handle<StandardMaterial>; 7]; 2],
    flash_sizes: [[[u16; 2]; 7]; 2],
    explosion_frames:HashMap<ExplosionFrameKey,ExplosionFrame>,
    
    
    owned:ImpactOwnedAssets,
}
struct ImpactOwnedAssets{meshes:Vec<Handle<Mesh>>,materials:Vec<Handle<StandardMaterial>>,texture:Handle<Image>}

#[path="grenade_countdown.rs"]
pub(crate) mod grenade_countdown;

pub struct ImpactVisualPlugin;

impl Plugin for ImpactVisualPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, grenade_countdown::sync.after(bevy::camera::CameraUpdateSystems).run_if(crate::stage_render_binding::ordinary_projection_active).run_if(bevy::ecs::schedule::common_conditions::resource_exists::<ImpactArt>).run_if(bevy::ecs::schedule::common_conditions::resource_exists::<ImpactHandles>))
            .add_plugins(encoded_billboards::EncodedBillboardPlugin)
            .add_systems(Startup, setup.run_if(bevy::ecs::schedule::common_conditions::resource_exists::<ImpactArt>).run_if(bevy::ecs::schedule::common_conditions::resource_exists::<crate::character_visual::CharacterAssets>))
            .add_systems(Update, configure_encoded_camera.run_if(crate::stage_render_binding::ordinary_projection_active))
            .add_systems(Update, attach_smoke_visuals.run_if(crate::stage_render_binding::ordinary_projection_active).run_if(bevy::ecs::schedule::common_conditions::resource_exists::<ImpactHandles>))
            .add_systems(PostUpdate, sync_smoke_visuals.before(bevy::transform::TransformSystems::Propagate).run_if(crate::stage_render_binding::ordinary_projection_active).run_if(bevy::ecs::schedule::common_conditions::resource_exists::<ImpactHandles>))
            .add_systems(Update, (attach_points, sync_points).chain().run_if(crate::stage_render_binding::ordinary_projection_active).run_if(bevy::ecs::schedule::common_conditions::resource_exists::<ImpactHandles>))
            .add_systems(Update, (sync_flash_strength, attach_flashes, sync_flashes).chain().run_if(crate::stage_render_binding::ordinary_projection_active).run_if(bevy::ecs::schedule::common_conditions::resource_exists::<ImpactHandles>))
            .add_systems(PostUpdate, sync_impact_sampler.before(bevy::asset::AssetEventSystems)
                .run_if(crate::stage_render_binding::ordinary_projection_active)
                .run_if(bevy::ecs::schedule::common_conditions::resource_exists::<ImpactHandles>))
            .add_systems(PostUpdate, sync_score_popups.before(bevy::ui::UiSystems::Layout).run_if(crate::stage_render_binding::ordinary_projection_active).run_if(bevy::ecs::schedule::common_conditions::resource_exists::<ImpactHandles>))
            .add_systems(PostUpdate, sync_explosion_sprites.before(bevy::transform::TransformSystems::Propagate).run_if(crate::stage_render_binding::ordinary_projection_active).run_if(bevy::ecs::schedule::common_conditions::resource_exists::<ImpactHandles>));
    }
}

fn configure_encoded_camera(
    mut commands: Commands,
    cameras: Query<Entity, (With<FollowCamera>, Without<encoded_billboards::EncodedBillboardCamera>, Without<bevy::camera::Hdr>)>,
) {
    for camera in &cameras { commands.entity(camera).insert(encoded_billboards::EncodedBillboardCamera); }
}

fn quad(uv: [[f32; 2]; 4]) -> Mesh {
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
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        order.map(|corner| corners[corner]).to_vec(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        order.map(|corner| uv[corner]).to_vec(),
    );
    mesh.compute_flat_normals();
    mesh
}

///Preflight and replacement of disposable impact presentation only.
pub struct PreparedImpactRender{gpu:Option<PreparedImpactGpu>}
struct PreparedImpactGpu{art:ImpactArt,palette:[[u8;3];16],explosions:Vec<ExplosionStyle>}
fn graphics_available(world:&World)->Result<bool,String>{
    let stores=[world.contains_resource::<Assets<Mesh>>(),world.contains_resource::<Assets<StandardMaterial>>(),world.contains_resource::<Assets<Image>>()];
    if stores.iter().all(|&present|present){return Ok(true)}
    if stores.iter().all(|&present|!present){
        if world.contains_resource::<ImpactHandles>(){return Err("impact GPU owner remains without its asset stores".into())}
        return Ok(false)
    }
    Err("impact presentation requires all three graphics stores or an explicit headless World".into())
}
impl PreparedImpactRender{
    pub fn prepare(world:&World,art:&ImpactArt,exe:&[u8])->Result<Self,String>{
        let explosions=explosion_style_inventory()?;
        let largest=explosions.iter().map(|style|style.ordinal).max().ok_or("empty explosion style inventory")?;
        let required=usize::try_from(largest).map_err(|_|"negative explosion atlas ordinal")?*2+1;
        if art.pixels.len()!=1024*1024*4||art.descriptors.len()<required{
            return Err("impact atlas lacks required source pixels/descriptors".into())
        }
        let palette=fighting_force_pc_core::pc_opening_dust_draw::palette(exe)?;
        let gpu=graphics_available(world)?.then(||PreparedImpactGpu{art:art.clone(),palette,explosions});
        Ok(Self{gpu})
    }
    pub fn apply(self,world:&mut World)->Result<(),String>{
        self.admit(world)?.publish(world); Ok(())
    }
    pub(crate) fn admit(self,backend:&World)->Result<AdmittedImpactRender,String>{
        let available=graphics_available(backend)?;
        if available!=self.gpu.is_some(){return Err("impact graphics mode changed after preparation".into())}
        Ok(AdmittedImpactRender(self.gpu))
    }
}
pub(crate) struct AdmittedImpactRender(Option<PreparedImpactGpu>);
impl AdmittedImpactRender{
    pub(crate) fn publish(self,world:&mut World){
        grenade_countdown::release(world);
        let Some(prepared)=self.0 else{return};
        let modern = world.get_resource::<crate::remaster_rendering::RemasterRenderingSettings>()
            .is_some_and(|settings| settings.modern_raster);
        let (handles,score,encoded)=world.resource_scope(|world,mut meshes:Mut<Assets<Mesh>>|{
            world.resource_scope(|world,mut materials:Mut<Assets<StandardMaterial>>|{
                allocate(&prepared.art,prepared.palette,modern,&prepared.explosions,&mut meshes,&mut materials,&mut world.resource_mut::<Assets<Image>>())
            })
        });
        let views=world.iter_entities().filter(|entity|entity.contains::<ImpactPoint>()||entity.contains::<ImpactFlash>()||entity.contains::<ScorePopupVisual>()||entity.contains::<ExplosionSpriteVisual>()||entity.contains::<SmokeVisual>()).map(|entity|entity.id()).collect::<Vec<_>>();
        for entity in views{world.despawn(entity);}
        if let Some(old)=world.remove_resource::<ImpactHandles>(){
            for mesh in old.owned.meshes{world.resource_mut::<Assets<Mesh>>().remove(mesh.id());}
            for material in old.owned.materials{world.resource_mut::<Assets<StandardMaterial>>().remove(material.id());}
            world.resource_mut::<Assets<Image>>().remove(old.owned.texture.id());
        }
        world.insert_resource(prepared.art);world.insert_resource(handles);world.insert_resource(score);world.insert_resource(encoded);
    }
}
fn setup(world:&mut World){
    let plan=PreparedImpactRender::prepare(world,world.resource::<ImpactArt>(),world.resource::<crate::character_visual::CharacterAssets>().executable());
    if let Err(error)=plan.and_then(|plan|plan.apply(world)){error!("impact presentation setup: {error}");}
}
fn allocate(art:&ImpactArt,palette:[[u8;3];16],modern:bool,explosions:&[ExplosionStyle],meshes:&mut Assets<Mesh>,materials:&mut Assets<StandardMaterial>,images:&mut Assets<Image>)->(ImpactHandles,ScorePopupArt,encoded_billboards::Billboards){
    let mut texture = Image::new(
        Extent3d {
            width: 1024,
            height: 1024,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        art.pixels.clone(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    // Captured PC 00428560/00428600 filter_global=0 leaves magnification
    // at point sampling. Do not inherit Bevy's implicit linear sampler in
    // source comparison mode; modern raster explicitly keeps smoothing.
    texture.sampler = impact_sampler(modern);
    info!("PC impact/explosion texture sampler: {}", if modern { "linear (modern raster)" } else { "nearest (source baseline)" });
    let texture = images.add(texture);
    let encoded=encoded_billboards::Billboards { texture: texture.clone(), rows: Vec::new() };
    let point_mesh = meshes.add(quad([[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]));
    // PC 445640/4455B0 use 4454A0 packet 5 with alpha blending disabled.
    // Keep the existing depth policy and use full coverage in the Blend pass.
    let point_materials = [
        materials.add(StandardMaterial {
            base_color: Color::srgb_u8(0x9b, 0, 0),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        materials.add(StandardMaterial {
            base_color: Color::srgb_u8(0xc8, 0xc8, 0xc8),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
    ];
    // 44C1B0 uses the same untextured packet 5 for opening dust.
    let opening_dust_materials=palette.map(|[r,g,b]|materials.add(StandardMaterial{
        base_color:Color::srgb_u8(r,g,b),alpha_mode:AlphaMode::Opaque,
        unlit:true,double_sided:true,cull_mode:None,..default()
    }));
    let flash_meshes:[[Handle<Mesh>;7];2] = std::array::from_fn(|kind| {
        std::array::from_fn(|frame| meshes.add(quad(art.frame(kind, frame).1)))
    });
    let flash_materials:[[Handle<StandardMaterial>;7];2] = std::array::from_fn(|kind| {
        std::array::from_fn(|frame| {
            let descriptor = art.frame(kind, frame).0;
            materials.add(StandardMaterial {
                base_color: Color::srgba(
                    1.0,
                    1.0,
                    1.0,
                    if descriptor.flags & 8 != 0 {
                        1.0
                    } else {
                        0x50 as f32 / 255.0
                    },
                ),
                base_color_texture: Some(texture.clone()),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                double_sided: true,
                cull_mode: None,
                ..default()
            })
        })
    });
    let flash_sizes =
        std::array::from_fn(|kind| std::array::from_fn(|frame| art.frame(kind, frame).0.size));
    let mut explosion_frames=HashMap::new();
    for &style in explosions {
        let(descriptor,uv)=art.ordinal(style.ordinal as usize);
        let frame=ExplosionFrame {
            mesh:meshes.add(quad(uv)),source_size:descriptor.size,
            material:materials.add(StandardMaterial {
                base_color:Color::srgba(1.0,1.0,1.0,explosion_alpha(descriptor,style)),
                base_color_texture:Some(texture.clone()),alpha_mode:AlphaMode::Blend,
                unlit:true,double_sided:true,cull_mode:None,..default()
            }),
        };
        explosion_frames.insert(ExplosionFrameKey::from(style),frame);
    }
    //Immutable compatibility aliases for existing normal-callback checks.
    //No production draw admission or model identity is inferred from these.
    
    
    
    
    // 00449110 maps models35e..360 to FXSPRITE ordinals0e..10.
    let score=ScorePopupArt {
        texture: texture.clone(),
        rectangles: std::array::from_fn(|kind| {
            let uv = art.ordinal(0x0e + kind).1;
            Rect::from_corners(Vec2::from_array(uv[0]) * 1024.0, Vec2::from_array(uv[2]) * 1024.0)
        }),
        sizes: std::array::from_fn(|kind| art.ordinal(0x0e + kind).0.size),
        alpha: std::array::from_fn(|kind| if art.ordinal(0x0e + kind).0.flags & 8 != 0 { 1.0 } else { 80.0 / 255.0 }),
    };
    let mut smoke_frames=HashMap::new();
    for (model, lifetime) in fighting_force_pc_core::pc_smoke_style::LIFETIMES {
        for age in 0..lifetime as i16 {
            let style=fighting_force_pc_core::pc_smoke_style::style(model,age).unwrap();
            let key=ExplosionFrameKey{ordinal:style.ordinal,light:style.light as u32};
            smoke_frames.entry(key).or_insert_with(|| {
                let (descriptor,uv)=art.ordinal(style.ordinal as usize);
                let alpha=if descriptor.flags&8!=0 {1.0}else{style.light as f32/255.0};
                ExplosionFrame{mesh:meshes.add(quad(uv)),material:materials.add(StandardMaterial{
                    base_color:Color::srgba(1.0,1.0,1.0,alpha),base_color_texture:Some(texture.clone()),
                    alpha_mode:AlphaMode::Blend,unlit:true,double_sided:true,cull_mode:None,..default()
                }),source_size:descriptor.size}
            });
        }
    }
    let owned=ImpactOwnedAssets{
        meshes:std::iter::once(point_mesh.clone()).chain(smoke_frames.values().map(|frame|frame.mesh.clone()))
            .chain(flash_meshes.iter().flatten().cloned()).chain(explosion_frames.values().map(|frame|frame.mesh.clone())).collect(),
        materials:point_materials.iter().cloned().chain(opening_dust_materials.iter().cloned())
            .chain(flash_materials.iter().flatten().cloned()).chain(explosion_frames.values().map(|frame|frame.material.clone()))
            .chain(smoke_frames.values().map(|frame|frame.material.clone())).collect(),texture:texture.clone(),
    };
    let handles=ImpactHandles {
        smoke_frames, smoke_source_size: art.ordinal(0x49).0.size,
        point_mesh,
        point_materials,
        opening_dust_materials,
        flash_meshes,
        flash_materials,
        flash_sizes,
        explosion_frames,
        
        
        owned,
    };
    (handles,score,encoded)
}

fn source_position(position: [i32; 3]) -> Vec3 {
    Vec3::new(
        position[0] as f32 / 65536.0 * WORLD_SCALE,
        -(position[1] as f32) / 65536.0 * WORLD_SCALE,
        position[2] as f32 / 65536.0 * WORLD_SCALE,
    )
}

fn attach_points(
    mut commands: Commands,
    effects: Res<WorldEffects>,
    handles: Res<ImpactHandles>,
    visuals: Query<&ImpactPoint>,
) {
    if !effects.is_changed() && !handles.is_changed() {
        return;
    }
    let existing: HashSet<_> = visuals.iter().map(|visual| visual.0).collect();
    let mut attached = 0;
    for point in effects.impact_points() {
        if existing.contains(&point.slot) {
            continue;
        }
        commands.spawn((
            ImpactPoint(point.slot),
            Mesh3d(handles.point_mesh.clone()),
            MeshMaterial3d(handles.point_materials[usize::from(point.kind == 6)].clone()),
            Transform::default(),
            Visibility::Hidden,
        ));
        attached += 1;
    }
    if attached > 0 {
        info!("attached {attached} PC impact points");
    }
}

fn sync_points(
    mut commands: Commands,
    effects: Res<WorldEffects>,
    handles: Res<ImpactHandles>,
    camera: Query<(&Transform, &Projection), (With<FollowCamera>, Without<ImpactPoint>)>,
    mut visuals: Query<
        (
            Entity,
            &ImpactPoint,
            &mut Transform,
            &mut Visibility,
            &mut MeshMaterial3d<StandardMaterial>,
        ),
        Without<FollowCamera>,
    >,
) {
    if !effects.is_changed() && !handles.is_changed() {
        return;
    }
    let Ok((camera, Projection::Perspective(perspective))) = camera.single() else {
        return;
    };
    let focal_pixels = 480.0 / (2.0 * (perspective.fov * 0.5).tan());
    let forward = camera.rotation * Vec3::NEG_Z;
    let current: HashMap<_, _> = effects
        .impact_points()
        .into_iter()
        .map(|point| (point.slot, point))
        .collect();
    for (entity, visual, mut transform, mut visibility, mut material) in &mut visuals {
        let Some(point) = current.get(&visual.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        let position = source_position(point.position);
        let depth = (position - camera.translation).dot(forward);
        *visibility = if depth > 0.0 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        let source_pixels = if point.kind==7 || point.age > 0x10 { 1.0 } else { 2.0 };
        let size = source_pixels * depth.max(0.0) / focal_pixels;
        transform.translation = position;
        transform.rotation = camera.rotation;
        transform.scale = Vec3::new(size, size, 1.0);
        material.0 = if point.kind==7 {
            let Ok(index)=fighting_force_pc_core::pc_opening_dust_draw::palette_index(point.age)else{*visibility=Visibility::Hidden;continue};
            //Source square starts at projected X/Y; existing points are centred.
            transform.translation += (camera.rotation*Vec3::X-camera.rotation*Vec3::Y)*(size*0.5);
            handles.opening_dust_materials[index].clone()
        }else{handles.point_materials[usize::from(point.kind == 6)].clone()};
    }
}

// These 14 materials belong only to the two contact sprite families.
// Recompute from the descriptor on every preference or stage change so
// repeated changes, including 0 -> 100, restore the original alpha exactly.
fn impact_sampler(modern: bool) -> ImageSampler {
    if modern { ImageSampler::linear() } else { ImageSampler::nearest() }
}

fn sync_impact_sampler(
    settings: Option<Res<crate::remaster_rendering::RemasterRenderingSettings>>,
    handles: Res<ImpactHandles>,
    mut images: ResMut<Assets<Image>>,
    mut events: MessageWriter<AssetEvent<StandardMaterial>>,
) {
    use bevy::image::ImageFilterMode::{Linear, Nearest};

    let modern = settings.is_some_and(|settings| settings.modern_raster);
    let owned = &handles.owned;
    let Some(image) = images.get(&owned.texture) else { return };
    // This atlas only uses the two explicit presets. Check the live image so
    // a replacement atlas never inherits the previous stage's toggle state.
    let filter = if modern { Linear } else { Nearest };
    if matches!(&image.sampler, ImageSampler::Descriptor(s)
        if s.mag_filter == filter && s.min_filter == filter)
    {
        return;
    }
    let Some(mut image) = images.get_mut(&owned.texture) else { return };
    image.sampler = impact_sampler(modern);
    // Material bind groups retain the old sampler even with the same image ID.
    for material in &owned.materials {
        events.write(AssetEvent::Modified { id: material.id() });
    }
}

fn sync_flash_strength(
    comfort: Option<Res<crate::user_settings::ImpactComfort>>,
    handles: Res<ImpactHandles>,
    art: Option<Res<ImpactArt>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (Some(comfort), Some(art)) = (comfort, art) else { return };
    if !comfort.is_changed() && !handles.is_changed() && !art.is_changed() { return; }
    for (kind, family) in handles.flash_materials.iter().enumerate() {
        for (frame, handle) in family.iter().enumerate() {
            let flags = art.frame(kind, frame).0.flags;
            let alpha = if flags & 8 != 0 { 1.0 } else { 0x50 as f32 / 255.0 };
            if let Some(mut material) = materials.get_mut(handle) {
                material.base_color = Color::WHITE.with_alpha(alpha * comfort.flash_strength());
            }
        }
    }
}

fn attach_flashes(
    mut commands: Commands,
    items: Res<WorldItems>,
    handles: Res<ImpactHandles>,
    visuals: Query<&ImpactFlash>,
) {
    if !items.is_changed() && !handles.is_changed() {
        return;
    }
    let existing: HashSet<_> = visuals.iter().map(|visual| visual.0).collect();
    for (slot, item) in items.slots.iter().enumerate() {
        let ItemLocation::ImpactFlash { frame } = item.location else {
            continue;
        };
        if existing.contains(&slot) {
            continue;
        }
        let kind = match item.model_id {
            0x361 => 0,
            0x362 => 1,
            _ => continue,
        };
        let frame = usize::from(frame).min(6);
        commands.spawn((
            ImpactFlash(slot),
            Mesh3d(handles.flash_meshes[kind][frame].clone()),
            MeshMaterial3d(handles.flash_materials[kind][frame].clone()),
            Transform::default(),
        ));
        info!(
            "attached PC {:#x} impact flash slot {slot} frame {frame}",
            item.model_id
        );
    }
}

fn sync_flashes(
    mut commands: Commands,
    items: Res<WorldItems>,
    handles: Res<ImpactHandles>,
    camera: Query<(&Transform, &Projection), (With<FollowCamera>, Without<ImpactFlash>)>,
    mut visuals: Query<
        (
            Entity,
            &ImpactFlash,
            &mut Transform,
            &mut Mesh3d,
            &mut MeshMaterial3d<StandardMaterial>,
        ),
        Without<FollowCamera>,
    >,
) {
    if !items.is_changed() && !handles.is_changed() {
        return;
    }
    let Ok((camera, Projection::Perspective(perspective))) = camera.single() else {
        return;
    };
    let focal_pixels = 480.0 / (2.0 * (perspective.fov * 0.5).tan());
    for (entity, visual, mut transform, mut mesh, mut material) in &mut visuals {
        let Some(item) = items.slots.get(visual.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        let ItemLocation::ImpactFlash { frame } = item.location else {
            commands.entity(entity).despawn();
            continue;
        };
        let kind = match item.model_id {
            0x361 => 0,
            0x362 => 1,
            _ => {
                commands.entity(entity).despawn();
                continue;
            }
        };
        let frame = usize::from(frame).min(6);
        let [width, height] = handles.flash_sizes[kind][frame];
        transform.translation = Vec3::new(
            item.position.x as f32 / 65536.0 * WORLD_SCALE,
            -(item.y_fixed as f32) / 65536.0 * WORLD_SCALE,
            item.position.z as f32 / 65536.0 * WORLD_SCALE,
        );
        transform.rotation = camera.rotation;
        // PC 00449110 draws the descriptor at size 0x100 with the 640x480
        // display scale. Preserve the Stage 11 projection for every stage.
        const HUD_SCALE_X: f32 = 639.0 / 320.0;
        const HUD_SCALE_Y: f32 = 479.0 / 240.0;
        transform.scale = Vec3::new(
            f32::from(width) * HUD_SCALE_X * 256.0 * HUD_SCALE_X / (focal_pixels * 256.0),
            f32::from(height) * HUD_SCALE_Y * 256.0 * HUD_SCALE_X / (focal_pixels * 256.0),
            1.0,
        );
        mesh.0 = handles.flash_meshes[kind][frame].clone();
        material.0 = handles.flash_materials[kind][frame].clone();
    }
}

fn source_sprite_scale(source_size: [u16; 2], size: f32, focal_pixels: f32) -> Vec3 {
    const HUD_SCALE_X: f32 = 639.0 / 320.0;
    const HUD_SCALE_Y: f32 = 479.0 / 240.0;
    Vec3::new(
        f32::from(source_size[0]) * HUD_SCALE_X * size * HUD_SCALE_X / (focal_pixels * 256.0),
        f32::from(source_size[1]) * HUD_SCALE_Y * size * HUD_SCALE_X / (focal_pixels * 256.0),
        1.0,
    )
}
fn explosion_transform(
    sprite: &ExplosionSpriteView,
    source_size: [u16; 2],
    style:ExplosionStyle,
    camera: &Transform,
    focal_pixels: f32,
) -> Transform {
    Transform {
        translation: Vec3::new(
            sprite.position[0] as f32 / 65536.0 * WORLD_SCALE,
            -(sprite.position[1] as f32) / 65536.0 * WORLD_SCALE,
            sprite.position[2] as f32 / 65536.0 * WORLD_SCALE,
        ),
        rotation: camera.rotation,
        scale: source_sprite_scale(source_size, f32::from(style.size), focal_pixels),
    }
}

fn sync_explosion_sprites(
    mut commands:Commands,mut encoded:ResMut<encoded_billboards::Billboards>,effects:Res<WorldEffects>,
    handles:Res<ImpactHandles>,
    camera:Query<(&Transform,&Projection),(With<FollowCamera>,Without<ExplosionSpriteVisual>)>,
    mut visuals:Query<(Entity,&ExplosionSpriteVisual,&mut Transform,&mut Mesh3d,&mut MeshMaterial3d<StandardMaterial>),Without<FollowCamera>>,
){
    //Ordinary explosions share the engine transparent phase with world meshes.
    //Only global ordinary rows are ours; camera-local source streams stay intact.
    encoded.rows.clear();
    let Ok((camera,projection))=camera.single()else{return};
    let Projection::Perspective(perspective)=projection else{return};
    let focal_pixels=480.0/(2.0*(perspective.fov*0.5).tan());
    let mut projected=Vec::new();
    for sprite in effects.explosion_sprites() {
        let style = match pc_effect_registry::explosion_style(sprite.model_id, sprite.age) {
            Ok(style) if style.size == 0 => continue, // Zero-area PC quad. The pool still owns its lifetime.
            Ok(style) => style,
            Err(error) => {
                error!("source explosion projection slot{} model{:#x} age{}: {error}", sprite.slot, sprite.model_id, sprite.age);
                continue;
            }
        };
        if let Some(frame) = handles.explosion_frames.get(&ExplosionFrameKey::from(style)) {
            projected.push((sprite, style, frame));
        } else {
            error!("live explosion style outside prepared source frames: model{:#x} age{}", sprite.model_id, sprite.age);
        }
    }
    let current=projected.into_iter().map(|(sprite,style,frame)|(sprite.slot,(sprite,style,frame))).collect::<HashMap<_,_>>();
    let mut existing=HashSet::new();
    for(entity,visual,mut transform,mut mesh,mut material)in &mut visuals {
        let Some((sprite,style,frame))=current.get(&visual.0)else{commands.entity(entity).despawn();continue};
        *transform=explosion_transform(sprite,frame.source_size,*style,camera,focal_pixels);
        mesh.0=frame.mesh.clone();material.0=frame.material.clone();existing.insert(visual.0);
    }
    for(sprite,style,frame)in current.values(){
        if existing.contains(&sprite.slot){continue}
        commands.spawn((ExplosionSpriteVisual(sprite.slot),Mesh3d(frame.mesh.clone()),
            MeshMaterial3d(frame.material.clone()),explosion_transform(sprite,frame.source_size,*style,camera,focal_pixels)));
    }
}

#[derive(Resource)]
struct ScorePopupArt {
    texture: Handle<Image>, rectangles: [Rect; 3], sizes: [[u16; 2]; 3], alpha: [f32; 3],
}
/// 00449110 emits a screen-space sprite after projecting the world anchor.
/// The UI owns that quad; it is not lit or occluded as a world mesh.
fn sync_score_popups(
    mut commands: Commands, items: Res<WorldItems>, art: Res<ScorePopupArt>,
    cameras: Query<(Entity, &Camera, &Transform), With<FollowCamera>>,
    mut visuals: Query<(Entity, &ScorePopupVisual, &mut Node, &mut ImageNode, &mut Visibility)>,
) {
    let Ok((camera_entity, camera, pose)) = cameras.single() else { return; };
    let Some(viewport) = camera.logical_viewport_size() else { return; };
    let sx = viewport.x / 320.0; let sy = viewport.y / 240.0;
    let presentation = |item: &super::game::world_items::WorldItem| {
        let kind = (item.model_id - 0x35e) as usize;
        let anchor = source_position([item.position.x, item.y_fixed, item.position.z]);
        let screen = camera.world_to_viewport(&GlobalTransform::from(*pose), anchor).ok();
        let screen = screen.unwrap_or(Vec2::splat(-10000.0));
        let node = Node { position_type: PositionType::Absolute,
            left: px(screen.x - 12.0 * sx), top: px(screen.y - 8.0 * sy),
            width: px(f32::from(art.sizes[kind][0]) * sx),
            height: px(f32::from(art.sizes[kind][1]) * sy), ..default() };
        let image = ImageNode { image: art.texture.clone(), rect: Some(art.rectangles[kind]),
            color: Color::srgba(1.0, 1.0, 1.0, art.alpha[kind]), ..default() };
        (node, image)
    };
    for (entity, visual, mut node, mut image, mut visibility) in &mut visuals {
        let Some(item) = items.slots.get(visual.0).filter(|item| matches!(item.location, ItemLocation::ScorePopup { .. })) else {
            commands.entity(entity).despawn(); continue;
        };
        let (next_node, next_image) = presentation(item); *node = next_node; *image = next_image;
        *visibility = Visibility::Inherited;
    }
    for (slot, item) in items.slots.iter().enumerate().filter(|(_,item)| matches!(item.location, ItemLocation::ScorePopup { .. })) {
        if visuals.iter().any(|(_,visual,..)|visual.0 == slot) { continue; }
        let (node, image) = presentation(item);
        commands.spawn((ScorePopupVisual(slot), node, image, UiTargetCamera(camera_entity), GlobalZIndex(5)));
    }
}

fn smoke_views(items:&WorldItems,effects:&WorldEffects)->Vec<(SmokeSlot,i32,i16,[i32;3])>{
    let mut views=items.slots.iter().enumerate().filter(|(_,item)|item.location==ItemLocation::Smoke)
        .map(|(slot,item)|(SmokeSlot::Item(slot),item.model_id,item.use_count,[item.position.x,item.y_fixed,item.position.z])).collect::<Vec<_>>();
    views.extend(effects.smoke_sprites().into_iter().map(|view|(SmokeSlot::Effect(view.slot),view.model_id,view.age,view.position)));
    views
}
fn attach_smoke_visuals(mut commands:Commands,items:Res<WorldItems>,effects:Res<WorldEffects>,handles:Res<ImpactHandles>,visuals:Query<&SmokeVisual>){
    let existing:HashSet<_>=visuals.iter().map(|v|v.0).collect();
    for (slot,model,age,_) in smoke_views(&items,&effects){
        if existing.contains(&slot){continue;}
        let Some(style)=fighting_force_pc_core::pc_smoke_style::style(model,age) else {error!("unsupported smoke model {model:x} at {slot:?}");continue;};
        let key=ExplosionFrameKey{ordinal:style.ordinal,light:style.light as u32};
        let Some(frame)=handles.smoke_frames.get(&key) else {error!("smoke frame outside source lifetime: {slot:?} model {model:x} age {age}");continue;};
        commands.spawn((SmokeVisual(slot),Mesh3d(frame.mesh.clone()),MeshMaterial3d(frame.material.clone()),Transform::default()));
    }
}
fn sync_smoke_visuals(mut commands:Commands,items:Res<WorldItems>,effects:Res<WorldEffects>,handles:Res<ImpactHandles>,plumes:Option<Res<crate::afterglow::Plumes>>,camera:Query<(&Transform,&Projection),(With<FollowCamera>,Without<SmokeVisual>)>,mut visuals:Query<(Entity,&SmokeVisual,&mut Transform,&mut Mesh3d,&mut MeshMaterial3d<StandardMaterial>),Without<FollowCamera>>){
    let Ok((camera,Projection::Perspective(perspective)))=camera.single() else{return};
    let focal=480.0/(2.0*(perspective.fov*0.5).tan());
    let views=smoke_views(&items,&effects).into_iter().map(|v|(v.0,v)).collect::<HashMap<_,_>>();
    for (entity,visual,mut transform,mut mesh,mut material) in &mut visuals{
        // Fragment smoke turns over many slots together. Only an active
        // slot with no drawable frame is an error. Expiry is routine.
        let Some(&(_, model, age, position)) = views.get(&visual.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        let frame = fighting_force_pc_core::pc_smoke_style::style(model, age)
            .and_then(|style| {
                let key = ExplosionFrameKey { ordinal: style.ordinal, light: style.light as u32 };
                handles.smoke_frames.get(&key).map(|frame| (style, frame))
            });
        let Some((style, frame)) = frame else {
            error!("live smoke has no prepared frame at {:?}, model {model:#x} age {age}", visual.0);
            commands.entity(entity).despawn();
            continue;
        };
        let art = plumes.as_ref().and_then(|bank| bank.at(model, age));
        transform.translation=Vec3::new(position[0] as f32/65536.0*WORLD_SCALE,-(position[1] as f32)/65536.0*WORLD_SCALE,position[2] as f32/65536.0*WORLD_SCALE);
        transform.rotation=camera.rotation;transform.scale=source_sprite_scale(frame.source_size,style.size as f32,focal);
        if let Some(cloud) = art {
            mesh.0 = cloud.mesh.clone();
            material.0 = cloud.material.clone();
        } else {
            mesh.0 = frame.mesh.clone();
            material.0 = frame.material.clone();
        }
    }
}















