//! Source448F90/4454A0 model241 presentation: an opaque RGB100 square,
//! two source pixels across. No substitute model, texture or stage bank.
use bevy::{prelude::*,asset::RenderAssetUsages,render::render_resource::PrimitiveTopology,
    light::{NotShadowCaster,NotShadowReceiver}};
use crate::{game::world_effects::WorldEffects,presentation::FollowCamera};
use std::collections::HashMap;

#[derive(Component)]
#[require(Visibility)]
struct CasingVisual(usize);
#[derive(Resource)]
struct CasingHandles{mesh:Handle<Mesh>,material:Handle<StandardMaterial>}
pub(crate) struct CasingVisualPlugin;
impl Plugin for CasingVisualPlugin{
    fn build(&self,app:&mut App){app.add_systems(PostUpdate,(setup,sync,sync_shotgun).chain().run_if(crate::stage_render_binding::ordinary_projection_active).before(bevy::transform::TransformSystems::Propagate));}
}
fn setup(mut commands:Commands,handles:Option<Res<CasingHandles>>,mut meshes:ResMut<Assets<Mesh>>,
    mut materials:ResMut<Assets<StandardMaterial>>){
    if handles.is_some(){return}
    let mesh=Mesh::new(PrimitiveTopology::TriangleList,RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION,vec![[0.,0.,0.],[1.,0.,0.],[1.,-1.,0.],
            [0.,0.,0.],[1.,-1.,0.],[0.,-1.,0.]])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL,vec![[0.,0.,1.];6]);
    let material=StandardMaterial{base_color:Color::srgb(100./255.,100./255.,100./255.),
        unlit:true,alpha_mode:AlphaMode::Opaque,cull_mode:None,double_sided:true,..default()};
    commands.insert_resource(CasingHandles{mesh:meshes.add(mesh),material:materials.add(material)});
}
fn transform(position:[i32;3],camera:&Transform,projection:&PerspectiveProjection)->Option<Transform>{
    let world=Vec3::new(position[0] as f32,-(position[1] as f32),position[2] as f32)/(65536.*256.);
    let depth= -camera.compute_affine().inverse().transform_point3(world).z;
    if depth<=0.{return None}
    //4454A0 anchors at projected XY and adds2 to right/bottom. The 3D
    //billboard scales with depth to preserve2px on the source480px viewport.
    let size=depth*2.*(projection.fov*0.5).tan()*(2./480.);
    //The production source camera mirrorsX. Preserve its full linear
    //basis so a local(+X,-Y) corner remains screen(right,down), rather
    //than putting the two-pixel square left of its source anchor.
    Some(Transform{translation:world,rotation:camera.rotation,scale:camera.scale*size})
}
fn sync(mut commands:Commands,effects:Res<WorldEffects>,handles:Option<Res<CasingHandles>>,
    camera:Query<(&Transform,&Projection),(With<FollowCamera>,Without<CasingVisual>)>,
    mut visuals:Query<(Entity,&CasingVisual,&mut Transform,&mut Visibility)>){
    let Some(handles)=handles else{return};let Ok((camera,Projection::Perspective(projection)))=camera.single()else{return};
    let mut current:HashMap<_,_>=effects.casing_points().into_iter().map(|view|(view.slot,view.position)).collect();
    for (entity,visual,mut t,mut visibility) in &mut visuals{
        if let Some(position)=current.remove(&visual.0){
            if let Some(next)=transform(position,camera,projection){*t=next;*visibility=Visibility::Inherited;}
            else{*visibility=Visibility::Hidden;}
        }else{commands.entity(entity).despawn();}
    }
    for (slot,position) in current{
        let Some(t)=transform(position,camera,projection)else{continue};
        commands.spawn((CasingVisual(slot),Mesh3d(handles.mesh.clone()),MeshMaterial3d(handles.material.clone()),
            t,NotShadowCaster,NotShadowReceiver));
    }
}




///449000 draws SHELCASE242 from the existing action ring using its MOD.
#[derive(Component)]
#[require(Visibility)]
pub(crate) struct ShotgunCasingVisual {pub slot:usize,pub model:i32}
fn shotgun_transform(exe:&[u8],position:[i32;3],heading:u16)->Result<Transform,String>{
    let mut matrix=fighting_force_pc_core::pc_scene_matrix::SceneMatrix::identity();
    matrix.translate(position);
    //449036..43: sign-extend row10, multiply32, subtract from4000.
    //No item-Xflip, pitch or billboard belongs to this draw callback.
    matrix.rotate_y(exe,0x4000i32.wrapping_sub(i32::from(heading as i16).wrapping_shl(5)))
        .map_err(str::to_owned)?;
    Ok(crate::stage_scene_visual::source_matrix_transform(matrix))
}
fn sync_shotgun(mut commands:Commands,effects:Res<WorldEffects>,
    collision:Option<Res<crate::world_collision::WorldCollision>>,
    handles:Option<Res<crate::stage_visual::item_visual::ItemMeshHandles>>,
    mut visuals:Query<(Entity,&ShotgunCasingVisual,&mut Transform)>){
    let Some(collision)=collision else{return};
    let Some(handles)=handles else{return};
    let mut current:HashMap<_,_>=effects.shotgun_casing_points().into_iter().map(|view|(view.slot,view)).collect();
    for (entity,visual,mut transform) in &mut visuals {
        if let Some(view)=current.remove(&visual.slot){
            match shotgun_transform(collision.executable(),view.position,view.heading){
                Ok(next)=>*transform=next,Err(error)=>error!("242 casing transform: {error}"),
            }
        }else{commands.entity(entity).despawn();}
    }
    for (slot,view) in current {
        let Some((mesh,material))=handles.0.get(&0x242)else{error!("source SHELCASE242 render handle missing");continue};
        let transform=match shotgun_transform(collision.executable(),view.position,view.heading){Ok(value)=>value,Err(error)=>{error!("242 casing transform: {error}");continue}};
        commands.spawn((ShotgunCasingVisual{slot,model:0x242},Mesh3d(mesh.clone()),MeshMaterial3d(material.clone()),transform,NotShadowCaster,NotShadowReceiver));
    }
}


