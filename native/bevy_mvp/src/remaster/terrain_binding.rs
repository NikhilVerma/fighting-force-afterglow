//!Owned disposable terrain projection. Keeps the existing native plane/material
//!policy; PC terrain decoding and stage selection remain in GameArt/content.
use bevy::{prelude::*,asset::RenderAssetUsages,render::render_resource::{Extent3d,TextureDimension,TextureFormat}};
use crate::{presentation::GameArt,remaster_rendering::RemasterSurfaceRegistry};
#[derive(Component)]
pub(crate) struct TerrainProjection;
#[derive(Resource)]
pub(crate) struct TerrainRenderAssets {
    entity: Entity,
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    image: Handle<Image>,
    finish: terrain_finish::Options,
}
#[path="ground_relief.rs"]
mod ground_relief;
#[path="terrain_finish.rs"]
pub(crate) mod terrain_finish;
fn pc_surface(sheet:&fighting_force_pc_core::pc_assets::RgbaSheet)->PreparedTerrainGpu{
    let image=Image::new(Extent3d{width:sheet.width,height:sheet.height,depth_or_array_layers:1},TextureDimension::D2,
        sheet.pixels.clone(),TextureFormat::Rgba8UnormSrgb,RenderAssetUsages::default());
    let mesh=Plane3d::default().mesh().size(64.0,64.0).build();
    PreparedTerrainGpu{image,mesh}
}
struct PreparedTerrainGpu{image:Image,mesh:Mesh}
pub(crate) struct PreparedTerrainRender{gpu:Option<PreparedTerrainGpu>}
fn graphics_available(world:&World)->Result<bool,String>{
    let stores=[world.contains_resource::<Assets<Mesh>>(),world.contains_resource::<Assets<StandardMaterial>>(),world.contains_resource::<Assets<Image>>()];
    if stores.iter().all(|v|!*v){return Ok(false)}
    if !stores.iter().all(|v|*v)||!world.contains_resource::<RemasterSurfaceRegistry>(){return Err("terrain renderer needs Mesh, StandardMaterial, Image stores and surface registry together".into())}
    Ok(true)
}
impl PreparedTerrainRender{
    ///Prepare from the incoming art before changing stage/gameplay owners.
    pub(crate) fn prepare(world:&World,art:&GameArt)->Result<Self,String>{
        let sheet=&art.terrain;
        let size=usize::try_from(sheet.width).ok().and_then(|w|usize::try_from(sheet.height).ok().and_then(|h|w.checked_mul(h))).and_then(|pixels|pixels.checked_mul(4)).ok_or("terrain image dimensions overflow")?;
        if sheet.width==0||sheet.height==0||sheet.pixels.len()!=size{return Err("terrain image dimensions disagree with RGBA pixels".into())}
        if !graphics_available(world)?{return Ok(Self{gpu:None})}
        Ok(Self{gpu:Some(pc_surface(sheet))})
    }
    ///Apply before Update/extraction. No camera, HUD, light or gameplay owner is
    ///queried/removed. Equal source bytes still replace the disposable generation.
    pub(crate) fn apply(self,world:&mut World)->Result<(),String>{
        self.admit(world)?.publish(world); Ok(())
    }
    ///Read-only backend admission before any outgoing view can be released.
    pub(crate) fn admit(self, backend:&World)->Result<AdmittedTerrainRender,String>{
        let available=graphics_available(backend)?;
        if available!=self.gpu.is_some(){return Err("terrain graphics mode changed after preparation".into())}
        Ok(AdmittedTerrainRender(self.gpu))
    }
}
pub(crate) struct AdmittedTerrainRender(Option<PreparedTerrainGpu>);
impl AdmittedTerrainRender {
    ///Exclusive commit must retain the asset-store contract admitted above.
    pub(crate) fn publish(self,world:&mut World){
        let Some(prepared)=self.0 else{return};
        let image=world.resource_mut::<Assets<Image>>().add(prepared.image);
        let mesh=world.resource_mut::<Assets<Mesh>>().add(prepared.mesh);
        let material = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial {
            base_color_texture: Some(image.clone()),
            alpha_mode: AlphaMode::Mask(0.5),
            perceptual_roughness: 1.0,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            // Authored overlays such as SUBRAIL1 share the plane. Give them
            // priority in Bevy's reverse-Z buffer without lowering the floor.
            depth_bias: -8.0,
            ..default()
        });
        world.resource_mut::<RemasterSurfaceRegistry>().register_ground(&material);
        release(world);
        // PC 00423ea0 submits terrain at world Y=0. Keep both the source
        // plane and the HD tiles on the same plane as the scene placements.
        let entity = world.spawn((
            TerrainProjection,
            crate::afterglow::SetPiece::ground(),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::IDENTITY,
        )).id();
        world.insert_resource(TerrainRenderAssets {
            entity, mesh, material, image,
            finish: terrain_finish::Options::default(),
        });
    }
}
fn release(world:&mut World){
    let Some(old)=world.remove_resource::<TerrainRenderAssets>()else{return};
    world.flush();
    if let Ok(entity)=world.get_entity_mut(old.entity){entity.despawn();}
    world.resource_mut::<RemasterSurfaceRegistry>().unregister(&old.material);
    world.resource_mut::<Assets<Mesh>>().remove(old.mesh.id());
    world.resource_mut::<Assets<StandardMaterial>>().remove(old.material.id());
    world.resource_mut::<Assets<Image>>().remove(old.image.id());
    world.flush();
}
pub(crate) fn startup(world:&mut World){
    let result=(||{let art=world.get_resource::<GameArt>().ok_or("terrain startup art absent")?;
        PreparedTerrainRender::prepare(world,art)?.apply(world)})();
    if let Err(error)=result{error!("terrain presentation: {error}");world.write_message(AppExit::error());}
}

