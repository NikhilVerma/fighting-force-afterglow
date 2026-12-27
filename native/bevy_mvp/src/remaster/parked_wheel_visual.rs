//! The parked body and its following wheel row have independent draw poses.
use bevy::prelude::*;
use crate::{game::{Prop,scene_update_order::{SceneOwner,SceneUpdateOrder}},stage_visual::item_visual::ItemMeshHandles,world_collision::FixedPoint};
use fighting_force_pc_core::{pc_scene_callback_inputs::final_car_motion, pc_scene_matrix::SceneMatrix};

/// 00448EB0 lifts the body after drawing the ground shadow, before the
/// impact rotations. 00445860 lowers it as the wheels break away. Neither
/// translation belongs on the 0040FBE0 wheel mesh or in the collision row.
pub(crate) fn body_transform(exe: &[u8], prop: &Prop) -> Option<Transform> {
    let frame = prop.car_frame?;
    let lift = match prop.model_id {
        0x5e | 0x5f | 0x6c | 0x6d => 0x28_0000,
        0x60 | 0x6e => final_car_motion(exe, frame.phase).expect("parked car phase table").0,
        _ => return None,
    };

    let mut matrix = SceneMatrix::identity();
    matrix.translate([prop.source_position.x, prop.bounce_y_fixed, prop.source_position.z]);
    matrix.rotate_x(exe, 0x8000).expect("scene X flip");
    if prop.source_heading != 0 {
        matrix.rotate_y(exe, i32::from(prop.source_heading)).expect("parked car yaw");
    }
    matrix.translate([0, lift, 0]);
    if prop.roll_angle != 0 {
        matrix.rotate_z(exe, i32::from(prop.roll_angle)).expect("parked car roll");
    }
    if prop.tilt_angle != 0 {
        matrix.rotate_x(exe, i32::from(prop.tilt_angle)).expect("parked car pitch");
    }
    Some(crate::stage_scene_visual::source_matrix_transform(matrix))
}

#[derive(Component)]pub(crate) struct ParkedWheelVisual{pub slot:usize}
pub(crate) fn sync(order:Option<Res<SceneUpdateOrder>>,handles:Option<Res<ItemMeshHandles>>,props:Query<&Prop>,
    mut views:Query<(&ParkedWheelVisual,&mut Mesh3d,&mut MeshMaterial3d<StandardMaterial>,&mut Transform,&mut Visibility)>){
    let(Some(order),Some(handles))=(order,handles)else{return};
    for(view,mut mesh,mut material,mut pose,mut visible)in &mut views{
        let wheel=order.slot(view.slot).and_then(|slot|order.owner(slot)).ok().and_then(|owner|match owner{
            SceneOwner::PropFollowing(entity)=>props.get(entity).ok().and_then(|p|p.parked_wheels.as_ref()),_=>None});
        let Some(wheel)=wheel else{*visible=Visibility::Hidden;continue};
        if wheel.model==0x37{*visible=Visibility::Hidden;continue}
        let Some((next_mesh,next_material))=handles.0.get(&wheel.model)else{*visible=Visibility::Hidden;continue};
        mesh.0=next_mesh.clone();material.0=next_material.clone();
        let xz=FixedPoint{x:wheel.position[0],z:wheel.position[2]}.world();
        *pose=Transform::from_translation(Vec3::new(xz.x,FixedPoint::height_world(wheel.position[1]),xz.y))
            .with_rotation(Quat::from_rotation_y(-f32::from(wheel.orientation.yaw)*std::f32::consts::TAU/65536.)*
                Quat::from_rotation_z(-f32::from(wheel.orientation.roll)*std::f32::consts::TAU/65536.)*
                Quat::from_rotation_x(f32::from(wheel.orientation.pitch)*std::f32::consts::TAU/65536.));
        *visible=Visibility::Visible;
    }
}
