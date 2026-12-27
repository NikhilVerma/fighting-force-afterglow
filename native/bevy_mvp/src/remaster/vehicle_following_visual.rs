//! Disposable presentation for the actual following row owned by a bodyProp.
//! Checkpoint restore may replace the owner entity; stale views are retired and
//! rebuilt from canonical pair data, never used as saved gameplay state.
use bevy::prelude::*;
use crate::{game::Prop,stage_visual::item_visual::ItemMeshHandles,world_collision::FixedPoint};
#[derive(Component)]
pub(crate) struct FollowingView{owner:Entity,last_model:i32}
fn transform(position:[i32;3],heading:i16)->Transform{
    let xz=FixedPoint{x:position[0],z:position[2]}.world();
    Transform::from_translation(Vec3::new(xz.x,FixedPoint::height_world(position[1]),xz.y))
        .with_rotation(Quat::from_rotation_y(-f32::from(heading)*std::f32::consts::TAU/65536.0))
}
pub(crate) fn sync(
    mut commands:Commands,handles:Res<ItemMeshHandles>,props:Query<(Entity,&Prop)>,
    mut views:Query<(Entity,&mut FollowingView,Option<&mut Mesh3d>,Option<&mut MeshMaterial3d<StandardMaterial>>,&mut Transform,&mut Visibility)>,
){
    let mut represented=std::collections::HashSet::new();
    for(entity,mut view,mesh,material,mut pose,mut visibility)in &mut views{
        let Some(pair)=props.get(view.owner).ok().and_then(|(_,p)|p.vehicle_body.as_ref())else{commands.entity(entity).despawn();continue};
        represented.insert(view.owner);
        *pose=transform(pair.following_position,pair.following_heading);
        if pair.following_model==0x37{*visibility=Visibility::Hidden;view.last_model=pair.following_model;continue}
        if let Some((source_mesh,source_material))=handles.0.get(&pair.following_model){
            if let Some(mut mesh)=mesh{mesh.0=source_mesh.clone()}else{commands.entity(entity).insert(Mesh3d(source_mesh.clone()));}
            if let Some(mut material)=material{material.0=source_material.clone()}else{commands.entity(entity).insert(MeshMaterial3d(source_material.clone()));}
            *visibility=Visibility::Visible;
        }else{
            if view.last_model!=pair.following_model{error!("vehicle following model{:#x} has no source mesh binding; canonical state retained",pair.following_model);}
            *visibility=Visibility::Hidden;
        }
        view.last_model=pair.following_model;
    }
    for(owner,prop)in &props{
        let Some(pair)=prop.vehicle_body.as_ref()else{continue};
        if represented.contains(&owner){continue}
        let mut view = commands.spawn((
            crate::stage_render_binding::StageRenderEntity,
            FollowingView { owner, last_model: i32::MIN },
            transform(pair.following_position, pair.following_heading),
            Visibility::Hidden,
        ));
        // The parked assembly gets a new scene entity when the moving
        // vehicle retires. Resolve its authored finish on restore as well.
        crate::afterglow::SetPiece::attach_common(&mut view, pair.following_model, None);
    }
}
