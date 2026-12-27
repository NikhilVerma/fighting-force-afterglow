//!Disposable screen-space sky generation; canonical camera/scroll/motion owners
//!are borrowed at commit. No renderer clock or copied gameplay state.
use super::*;
use bevy::camera::{visibility::RenderLayers,ScalingMode};
#[derive(Resource)]
struct SkyRenderAssets{
    main:Entity,original_clear:ClearColorConfig,entities:Vec<Entity>,
    meshes:Vec<Handle<Mesh>>,materials:Vec<Handle<ColorMaterial>>,images:Vec<Handle<Image>>,
}
pub(crate) struct PreparedSkyRender{art:Option<SkyArt>,texture:Option<Image>,graphics:bool}
fn graphics_available(world:&World)->Result<bool,String>{
    let stores=[world.contains_resource::<Assets<Mesh>>(),world.contains_resource::<Assets<ColorMaterial>>(),world.contains_resource::<Assets<Image>>()];
    if stores.iter().all(|v|!*v){return Ok(false)}
    if !stores.iter().all(|v|*v){return Err("sky renderer needs Mesh, ColorMaterial and Image stores together".into())}
    Ok(true)
}
impl PreparedSkyRender{
    pub(crate) fn prepare(world:&World,art:Option<&SkyArt>)->Result<Self,String>{
        if art.is_some_and(|a|a.recipe.textured()&&a.pixels.len()!=256*256*4){return Err("textured sky must contain one256x256 RGBA atlas".into())}
        let graphics=graphics_available(world)?;
        let texture=if graphics{art.filter(|a|a.recipe.textured()).map(|a|Image::new(
            Extent3d{width:256,height:256,depth_or_array_layers:1},TextureDimension::D2,
            a.pixels.clone(),TextureFormat::Rgba8UnormSrgb,RenderAssetUsages::default()))}else{None};
        Ok(Self{art:art.cloned(),texture,graphics})
    }
    ///Incoming CPU SkyArt must already be installed. Current pose/offset are
    ///resolved before old GPU ownership is touched; missing owners are errors.
    pub(crate) fn apply(self,world:&mut World)->Result<(),String>{
        self.admit(world,world)?.publish(world); Ok(())
    }
    pub(crate) fn admit(self,backend:&World,domain:&World)->Result<AdmittedSkyRender,String>{
        if graphics_available(backend)?!=self.graphics{return Err("sky graphics mode changed after preparation".into())}
        if domain.get_resource::<SkyArt>()!=self.art.as_ref(){return Err("prepared sky differs from final saved CPU recipe".into())}
        if !self.graphics{return Ok(AdmittedSkyRender::Headless)}
        let Some(art)=self.art else{return Ok(AdmittedSkyRender::Remove)};
        let pose=domain.get_resource::<CameraHeading>().ok_or("sky source camera owner absent")?.pose();
        let offset=lift_offset(&art,domain.get_resource::<crate::stage72_motion::Stage72MotionHost>(),domain.get_resource::<SkyPresentationState>())?;
        let cameras=backend.iter_entities().filter(|e|e.contains::<FollowCamera>()).filter_map(|e|e.get::<Camera>().map(|camera|(e.id(),camera.clear_color.clone(),e.get::<bevy::camera::RenderTarget>().cloned().unwrap_or_default(),e.contains::<bevy::camera::Hdr>()))).collect::<Vec<_>>();
        let[(main,clear,target,hdr)]=cameras.as_slice()else{return Err(format!("sky needs one actual FollowCamera, found{}",cameras.len()))};
        let original_clear=backend.get_resource::<SkyRenderAssets>().filter(|old|old.main==*main).map_or_else(||clear.clone(),|old|old.original_clear.clone());
        let packets=recipe_packets(&art,pose.yaw,pose.pitch,offset);
        use fighting_force_pc_core::pc_stage72_sky::Layer;
        let layers=[Layer::Upper,Layer::Texture,Layer::Lower].into_iter().filter(|layer|*layer!=Layer::Texture||art.recipe.textured()).map(|layer|(layer,lift_packet_mesh(&packets,layer),layer_depth(&art,layer))).collect::<Vec<_>>();
        if art.recipe.textured()!=self.texture.is_some(){return Err("prepared sky texture branch differs from incoming recipe".into())}
        Ok(AdmittedSkyRender::Install(AdmittedSkyLayers{main:*main,original_clear,target:target.clone(),hdr:*hdr,heading:pose.yaw,pitch:pose.pitch,offset,layers,texture:self.texture}))
    }
}
pub(crate) enum AdmittedSkyRender{Headless,Remove,Install(AdmittedSkyLayers)}
pub(crate) struct AdmittedSkyLayers{
    main:Entity,original_clear:ClearColorConfig,target:bevy::camera::RenderTarget,hdr:bool,
    heading:i16,pitch:i16,offset:Option<i32>,
    layers:Vec<(fighting_force_pc_core::pc_stage72_sky::Layer,Mesh,f32)>,texture:Option<Image>,
}
impl AdmittedSkyRender{
    pub(crate) fn publish(self,world:&mut World){
        let prepared=match self{Self::Headless=>return,Self::Remove=>{release(world);return},Self::Install(prepared)=>prepared};
        let AdmittedSkyLayers{main,original_clear,target,hdr,heading,pitch,offset,layers,texture}=prepared;
        use fighting_force_pc_core::pc_stage72_sky::Layer;
        //All fallible state/recipe validation preceded allocation and release.
        let mut images=Vec::new();let mut materials=Vec::new();
        let textured=texture.map(|image|{
            let image=world.resource_mut::<Assets<Image>>().add(image);images.push(image.clone());
            let material=world.resource_mut::<Assets<ColorMaterial>>().add(ColorMaterial::from(image));materials.push(material.clone());material
        });
        let solid=world.resource_mut::<Assets<ColorMaterial>>().add(ColorMaterial::default());materials.push(solid.clone());
        release(world);
        world.get_mut::<Camera>(main).expect("borrowed main camera retained during admitted exclusive commit").clear_color=ClearColorConfig::None;
        world.entity_mut(main).insert(SkyAttached);
        let camera=world.spawn((Camera2d,Camera{order:-1,clear_color:ClearColorConfig::Custom(Color::BLACK),..default()},
            Projection::Orthographic(OrthographicProjection{scaling_mode:ScalingMode::Fixed{width:VIEW_WIDTH,height:VIEW_HEIGHT},..OrthographicProjection::default_2d()}),
            target,bevy::core_pipeline::tonemapping::Tonemapping::None,bevy::core_pipeline::tonemapping::DebandDither::Disabled,
            Msaa::Off,RenderLayers::layer(SKY_LAYER),ScreenSpaceSkyCamera)).id();
        if hdr{world.entity_mut(camera).insert(bevy::camera::Hdr);}
        let mut entities=vec![camera];let mut meshes=Vec::new();
        for(layer,mesh,depth)in layers{
            let count = mesh.count_vertices();
            let visible = if count > 0 {Visibility::Inherited} else {Visibility::Hidden};
            let mesh=world.resource_mut::<Assets<Mesh>>().add(mesh);meshes.push(mesh.clone());
            info!("Sky {layer:?} mesh {:?}, {count} vertices", mesh.id());
            let material=if layer==Layer::Texture{textured.as_ref().expect("admitted textured layer has its texture").clone()}else{solid.clone()};
            entities.push(world.spawn((Mesh2d(mesh),MeshMaterial2d(material),Transform::from_xyz(0.,0.,depth),RenderLayers::layer(SKY_LAYER),
                visible,LiftSkyLayer(layer),SkyBackdrop{heading,pitch,offset})).id());
        }
        world.insert_resource(SkyRenderAssets{main,original_clear,entities,meshes,materials,images});
    }
}
fn release(world:&mut World){
    let Some(old)=world.remove_resource::<SkyRenderAssets>()else{return};world.flush();
    for entity in old.entities{if let Ok(entity)=world.get_entity_mut(entity){entity.despawn();}}
    if let Ok(mut main)=world.get_entity_mut(old.main){if let Some(mut camera)=main.get_mut::<Camera>(){camera.clear_color=old.original_clear;}main.remove::<SkyAttached>();}
    for mesh in old.meshes{world.resource_mut::<Assets<Mesh>>().remove(mesh.id());}
    for material in old.materials{world.resource_mut::<Assets<ColorMaterial>>().remove(material.id());}
    for image in old.images{world.resource_mut::<Assets<Image>>().remove(image.id());}
    world.flush();
}
pub(super) fn attach(world:&mut World){
    if crate::cinematic_view_isolation::active(world){return;}
    let needs=world.query_filtered::<Entity,(With<FollowCamera>,Without<SkyAttached>)>().iter(world).next().is_some();
    if world.contains_resource::<SkyArt>(){
        if !needs{return}
    }else if !world.contains_resource::<SkyRenderAssets>(){return}
    let result=(||PreparedSkyRender::prepare(world,world.get_resource::<SkyArt>())?.apply(world))();
    if let Err(error)=result{error!("sky presentation: {error}");}
}

