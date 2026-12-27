//! Original score/name-entry glyph geometry drawn by native Bevy Mesh2d.
//! Only static source atlas pixels are uploaded; no whole-frame rasterizer.
//! A source Gradient command can be flat: the supplied name palette at46E990
//! contains twelve15 bytes. Preserve its actual colors rather than invent a ramp.
use bevy::{prelude::*,asset::RenderAssetUsages,camera::{ScalingMode,visibility::RenderLayers},
    render::render_resource::{Extent3d,TextureDimension,TextureFormat,PrimitiveTopology},mesh::Indices};
use fighting_force_pc_core::{pc_asset_repository::AssetRepository,pc_high_score_view::ScoreDrawCommand,
    pc_frontend_selection_frame::FrontSelectionDraw,pc_background_packet::BackgroundVertex,pc_assets::pc_rgb555_rgba};
use crate::{score_present::ScorePresenter,post_game_host::PostGameScreen};
use std::collections::HashMap;
//Reserved render-layer allocation:0=world,30=post-game,31=screen-space sky.
//A clearing camera must not also see the sky mesh: it would repaint the clear.
const LAYER:usize=30;
#[derive(Resource)]
pub(crate) struct PostGameArt{presenter:ScorePresenter,executable:Vec<u8>}
impl PostGameArt{
    pub(crate) fn load(repository:&AssetRepository,exe:&[u8])->Result<Self,String>{
        Ok(Self{presenter:ScorePresenter::load(repository)?,executable:exe.to_vec()})
    }
    fn geometry(&self,commands:&[ScoreDrawCommand])->Result<Vec<(i16,Mesh)>,String>{
        self.presenter.frame(&self.executable,commands)?.draws.into_iter().map(|draw|match draw{
            FrontSelectionDraw::Indexed{page,flags,vertices,indices}=>{
                if flags&3!=0{return Err("unverified post-game font blend flags".into())}
                Ok((page,quad_mesh(vertices,indices)))
            }
            _=>Err("post-game score command produced nonfont geometry".into()),
        }).collect()
    }
}
fn quad_mesh(vertices:[BackgroundVertex;4],indices:[u16;6])->Mesh{
    let positions:Vec<_>=vertices.iter().map(|v|[v.x-320.,240.-v.y,0.]).collect();
    let uv:Vec<_>=vertices.iter().map(|v|[v.u,v.v]).collect();
    let colors:Vec<_>=vertices.iter().map(|v|{
        Color::srgba(((v.diffuse>>16)&255)as f32/255.,((v.diffuse>>8)&255)as f32/255.,
            (v.diffuse&255)as f32/255.,(v.diffuse>>24)as f32/255.).to_linear().to_f32_array()
    }).collect();
    Mesh::new(PrimitiveTopology::TriangleList,RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION,positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0,uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR,colors)
        .with_inserted_indices(Indices::U16(indices.to_vec()))
}
fn page_pixels(words:&[u16])->Result<Vec<u8>,String>{
    if words.len()!=256*256{return Err("post-game source font page is not256x256".into())}
    Ok(words.iter().flat_map(|&word|if word==0{[0;4]}else{pc_rgb555_rgba(word)}).collect())
}
#[derive(Component)]struct ScoreCamera;
#[derive(Resource)]struct RenderState{
    materials:HashMap<i16,Handle<ColorMaterial>>,glyphs:Vec<(Entity,Handle<Mesh>)>,last:Option<Vec<ScoreDrawCommand>>,
}
pub(crate) struct PostGameVisualPlugin;
impl Plugin for PostGameVisualPlugin{
    fn build(&self,app:&mut App){app.add_systems(PostUpdate,(setup,sync).chain().before(bevy::transform::TransformSystems::Propagate));}
}
fn setup(mut commands:Commands,art:Option<Res<PostGameArt>>,state:Option<Res<RenderState>>,
    world_cameras:Query<Option<&bevy::camera::RenderTarget>,With<crate::presentation::FollowCamera>>){
    if art.is_none()||state.is_some(){return}
    let Ok(target)=world_cameras.single()else{return};
    //HUD/UI must target the existing world camera (IsDefaultUiCamera), so
    //this later opaque pass covers it instead of becoming its new UI target.
    commands.spawn((ScoreCamera,Camera2d,target.cloned().unwrap_or_default(),Camera{order:1000,is_active:false,
        clear_color:ClearColorConfig::Custom(Color::BLACK),..default()},
        Projection::Orthographic(OrthographicProjection{scaling_mode:ScalingMode::FixedVertical{viewport_height:480.},
            ..OrthographicProjection::default_2d()}),Msaa::Off,
        bevy::core_pipeline::tonemapping::Tonemapping::None,
        bevy::core_pipeline::tonemapping::DebandDither::Disabled,RenderLayers::layer(LAYER)));
    commands.insert_resource(RenderState{materials:HashMap::new(),glyphs:vec![],last:None});
}
fn sync(mut commands:Commands,screen:Option<Res<PostGameScreen>>,art:Option<Res<PostGameArt>>,
    state:Option<ResMut<RenderState>>,mut cameras:Query<&mut Camera,With<ScoreCamera>>,
    mut meshes:ResMut<Assets<Mesh>>,mut materials:ResMut<Assets<ColorMaterial>>,mut images:ResMut<Assets<Image>>){
    let showing=screen.as_ref().is_some_and(|screen|screen.showing);
    for mut camera in &mut cameras{camera.is_active=showing;}
    let(Some(screen),Some(art),Some(mut state))=(screen,art,state)else{return};
    if !showing{return}
    if state.last.as_ref()==Some(&screen.draw){return}
    let geometry=match art.geometry(&screen.draw){Ok(value)=>value,Err(error)=>{error!("post-game native font: {error}");return}};
    let count=geometry.len();
    for (index,(page,mesh)) in geometry.into_iter().enumerate(){
        let material=if let Some(material)=state.materials.get(&page){material.clone()}else{
            let result=usize::try_from(page).ok().and_then(|page|art.presenter.pages.get(page))
                .ok_or_else(||format!("post-game font page{page} missing")).and_then(|words|page_pixels(words));
            let pixels=match result{Ok(value)=>value,Err(error)=>{error!("{error}");return}};
            let mut image=Image::new(Extent3d{width:256,height:256,depth_or_array_layers:1},TextureDimension::D2,
                pixels,TextureFormat::Rgba8UnormSrgb,RenderAssetUsages::default());
            image.sampler=bevy::image::ImageSampler::nearest();
            let material=materials.add(ColorMaterial::from(images.add(image)));
            state.materials.insert(page,material.clone());material
        };
        if let Some((entity,handle))=state.glyphs.get(index){
            if let Some(mut existing)=meshes.get_mut(handle){*existing=mesh;}
            commands.entity(*entity).insert((MeshMaterial2d(material),Transform::from_xyz(0.,0.,index as f32*0.001)));
        }else{
            let handle=meshes.add(mesh);let entity=commands.spawn((Mesh2d(handle.clone()),MeshMaterial2d(material),
                Transform::from_xyz(0.,0.,index as f32*0.001),RenderLayers::layer(LAYER))).id();
            state.glyphs.push((entity,handle));
        }
    }
    for(entity,mesh)in state.glyphs.drain(count..){commands.entity(entity).despawn();meshes.remove(mesh.id());}
    state.last=Some(screen.draw.clone());
}



