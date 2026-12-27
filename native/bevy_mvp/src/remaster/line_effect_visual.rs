//! Source36E electrical/volley textured ribbons. WorldEffects preserves the
//! pre-retirement line views; GPU geometry is rebuilt as the camera moves.
use crate::{effect_visual::EffectSpriteAtlasHandles,game::world_effects::WorldEffects,
    presentation::FollowCamera};
use bevy::{asset::RenderAssetUsages,prelude::*,render::render_resource::PrimitiveTopology};
use fighting_force_pc_core::pc_line_effect::LineView;

#[derive(Component)]
#[require(Visibility)]
struct LineVisual(usize);
#[derive(Resource)]
struct LineMaterial(Handle<StandardMaterial>);
pub(crate) struct LineEffectVisualPlugin;
impl Plugin for LineEffectVisualPlugin {
    fn build(&self,app:&mut App){app.add_systems(PostUpdate,(setup_material,sync_lines).chain().run_if(crate::stage_render_binding::ordinary_projection_active).before(bevy::transform::TransformSystems::Propagate));}
}
fn setup_material(mut commands:Commands,atlas:Option<Res<EffectSpriteAtlasHandles>>,
    material:Option<Res<LineMaterial>>,mut materials:ResMut<Assets<StandardMaterial>>) {
    let Some(atlas)=atlas else{return};
    if let Some(material)=material {
        if atlas.is_changed() && let Some(mut material)=materials.get_mut(&material.0){
            material.base_color_texture=Some(atlas.texture.clone());
        }
        return;
    }
    //448BC0 overwrites4456D0's caller RGB/alpha with78FFFFFF on every
    //submitted vertex. The source packed color is intentionally not a tint.
    commands.insert_resource(LineMaterial(materials.add(StandardMaterial{
        base_color:Color::srgba(1.0,1.0,1.0,120.0/255.0),base_color_texture:Some(atlas.texture.clone()),
        alpha_mode:AlphaMode::Blend,unlit:true,double_sided:true,cull_mode:None,..default()
    })));
}
///4456D0 projects first, then subtracts32 from endpoint depths without
///changing screen XY. Move along the camera rays to preserve those centers,
///then use the original signed endpoint widths for a tapered textured quad.
///The GPU performs near/viewport clipping; no point-sprite substitute is used.
fn line_positions(view:&LineView,descriptor_width:u16,camera:&Transform,
    perspective:&PerspectiveProjection)->Option<[Vec3;4]> {
    let world=|p:[i32;3]|Vec3::new(p[0] as f32,-(p[1] as f32),p[2] as f32)/(65536.0*256.0);
    let first=world(view.start);let second=world(view.end);
    let inverse=camera.rotation.inverse();let fv=inverse*(first-camera.translation);let sv=inverse*(second-camera.translation);
    let fd= -fv.z;let sd= -sv.z;
    if !fd.is_finite()||!sd.is_finite()||fd.abs()<f32::EPSILON||sd.abs()<f32::EPSILON{return None}
    let delta=sv.truncate()/sd-fv.truncate()/fd;
    let perpendicular=Vec2::new(-delta.y,delta.x).try_normalize()?;
    let axis=camera.rotation*Vec3::new(perpendicular.x,perpendicular.y,0.0);
    let biased=|point:Vec3,depth:f32|camera.translation+(point-camera.translation)*((depth-32.0/256.0)/depth);
    let first=biased(first,fd);let second=biased(second,sd);
    let focal=480.0/(2.0*(perspective.fov*0.5).tan());let scale=639.0/320.0;
    let coefficient=f32::from(descriptor_width)*0.5*scale*scale/(focal*256.0);
    let first_width=axis*(f32::from(view.endpoint_widths[0])*coefficient);
    let second_width=axis*(f32::from(view.endpoint_widths[1])*coefficient);
    let points=[first-first_width,second-second_width,second+second_width,first+first_width];
    points.iter().all(|point|point.is_finite()).then_some(points)
}
fn line_mesh(positions:[Vec3;4],uv:[[f32;2];4])->Mesh {
    let order=[0,1,2,0,2,3];let mut mesh=Mesh::new(PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD|RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION,order.map(|i|positions[i].to_array()).to_vec());
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0,order.map(|i|uv[i]).to_vec());mesh.compute_flat_normals();mesh
}
fn sync_lines(mut commands:Commands,effects:Res<WorldEffects>,atlas:Option<Res<EffectSpriteAtlasHandles>>,
    material:Option<Res<LineMaterial>>,mut meshes:ResMut<Assets<Mesh>>,
    camera:Query<(&Transform,&Projection),(With<FollowCamera>,Without<LineVisual>)>,
    mut visuals:Query<(Entity,&LineVisual,&Mesh3d,&mut Visibility),Without<FollowCamera>>) {
    let (Some(atlas),Some(material))=(atlas,material) else{return};
    let Ok((camera,Projection::Perspective(perspective)))=camera.single() else{return};
    let current=effects.line_presentations();let mut existing=std::collections::HashSet::new();
    for (entity,visual,mesh,mut visible) in &mut visuals {
        let Some(view)=current.iter().find(|view|view.slot==visual.0) else {
            meshes.remove(mesh.id());commands.entity(entity).despawn();continue;
        };
        existing.insert(view.slot);
        let Some((size,uv))=usize::try_from(view.descriptor).ok().and_then(|ordinal|
            atlas.source_sizes.get(ordinal).zip(atlas.uvs.get(ordinal))) else {
            *visible=Visibility::Hidden;continue;
        };
        let Some(points)=line_positions(view,size[0],camera,perspective) else{*visible=Visibility::Hidden;continue};
        *visible=Visibility::Inherited;
        if let Some(mut mesh)=meshes.get_mut(mesh.id()){*mesh=line_mesh(points,*uv);}
    }
    for view in current {
        if existing.contains(&view.slot){continue}
        let Some((size,uv))=usize::try_from(view.descriptor).ok().and_then(|ordinal|
            atlas.source_sizes.get(ordinal).zip(atlas.uvs.get(ordinal))) else {continue};
        let Some(points)=line_positions(view,size[0],camera,perspective) else{continue};
        commands.spawn((LineVisual(view.slot),Mesh3d(meshes.add(line_mesh(points,*uv))),
            MeshMaterial3d(material.0.clone()),Transform::default()));
    }
}


