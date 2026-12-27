//! Read-only main-world camera/render evidence. No visibility or camera policy.
use crate::{
    game::{ActorSlot, Player, StageRun},
    presentation::FollowCamera,
};
use bevy::{
    camera::{
        primitives::{Aabb, Frustum, MeshAabb},
        visibility::{NoFrustumCulling, RenderLayers, VisibleEntities},
        CameraProjection,
    },
    prelude::*,
};
use serde_json::{json, Value};
fn local(t: &Transform) -> Value {
    json!({"translation":t.translation.to_array(),"rotation_xyzw":t.rotation.to_array(),"scale":t.scale.to_array(),"matrix_columns":t.to_matrix().to_cols_array()})
}
fn global(t: &GlobalTransform) -> Value {
    json!({"translation":t.translation().to_array(),"matrix_columns":t.to_matrix().to_cols_array(),"determinant":t.affine().matrix3.determinant()})
}
fn bounds(a: Aabb, t: Option<&GlobalTransform>) -> Value {
    let world=t.map(|t|{
  let corners=corners(a).map(|p|t.transform_point(p));
  let min=corners.iter().copied().fold(Vec3::splat(f32::INFINITY),Vec3::min);
  let max=corners.iter().copied().fold(Vec3::splat(f32::NEG_INFINITY),Vec3::max);
  json!({"axis_aligned_min":min.to_array(),"axis_aligned_max":max.to_array(),"corners":corners.map(|v| v.to_array())})
 });
    json!({"local_center":a.center.to_array(),"local_half_extents":a.half_extents.to_array(),"world":world})
}
fn corners(a: Aabb) -> [Vec3; 8] {
    std::array::from_fn(|i| {
        Vec3::from(a.center)
            + Vec3::from(a.half_extents)
                * Vec3::new(
                    if i & 1 == 0 { -1. } else { 1. },
                    if i & 2 == 0 { -1. } else { 1. },
                    if i & 4 == 0 { -1. } else { 1. },
                )
    })
}
fn projection(p: &Projection) -> Value {
    let config = match p {
        Projection::Perspective(p) => {
            json!({"kind":"perspective","fov_radians":p.fov,"aspect_ratio":p.aspect_ratio,"near_world":p.near,"far_world":p.far})
        }
        Projection::Orthographic(p) => {
            json!({"kind":"orthographic","near_world":p.near,"far_world":p.far,"scale":p.scale,"area_min":p.area.min.to_array(),"area_max":p.area.max.to_array(),"scaling_mode":format!("{:?}",p.scaling_mode)})
        }
        Projection::Custom(p) => json!({"kind":"custom","description":format!("{p:?}")}),
    };
    json!({"configuration":config,"configured_clip_from_view_columns":p.get_clip_from_view().to_cols_array()})
}
fn target(world: &World, t: &bevy::camera::RenderTarget) -> Value {
    use bevy::{
        camera::RenderTarget,
        window::{PrimaryWindow, WindowRef},
    };
    match t {
        RenderTarget::Window(reference) => {
            let entity = match reference {
                WindowRef::Entity(e) => Some(*e),
                WindowRef::Primary => world
                    .iter_entities()
                    .find(|e| e.contains::<PrimaryWindow>())
                    .map(|e| e.id()),
            };
            let window = entity.and_then(|e| world.get::<Window>(e));
            json!({"kind":"window","reference":format!("{reference:?}"),"entity":entity.map(Entity::to_bits),"physical_size":window.map(|w|[w.physical_width(),w.physical_height()]),"logical_size":window.map(|w|[w.width(),w.height()]),"scale_factor":window.map(Window::scale_factor)})
        }
        RenderTarget::Image(t) => {
            let image = world
                .get_resource::<Assets<Image>>()
                .and_then(|a| a.get(&t.handle));
            json!({"kind":"image","asset_id":format!("{:?}",t.handle.id()),"scale_factor":t.scale_factor,"physical_size":image.map(|i|[i.texture_descriptor.size.width,i.texture_descriptor.size.height])})
        }
        RenderTarget::TextureView(t) => json!({"kind":"texture_view","handle":t.0}),
        RenderTarget::None { size } => {
            json!({"kind":"no_color_target","physical_size":size.to_array()})
        }
    }
}
fn project_point(camera: &Camera, transform: Option<&GlobalTransform>, point: Vec3) -> Value {
    let Some(transform) = transform else {
        return json!({"world":point.to_array(),"projection_unavailable":"camera GlobalTransform missing"});
    };
    if camera.computed.target_info.is_none() {
        return json!({"world":point.to_array(),"projection_unavailable":"camera render target has not been prepared"});
    }
    let matrix = camera.clip_from_view();
    if !matrix.is_finite() || matrix.determinant() == 0. {
        return json!({"world":point.to_array(),"projection_unavailable":"computed camera projection is uninitialized or non-finite"});
    }
    let world_from_view = transform.to_matrix();
    if !world_from_view.is_finite() || world_from_view.determinant() == 0. {
        return json!({"world":point.to_array(),"projection_unavailable":"camera GlobalTransform is singular or non-finite"});
    }
    let view = transform.affine().inverse().transform_point3(point);
    let clip = matrix * view.extend(1.);
    let ndc = (clip.w != 0. && clip.is_finite()).then(|| clip.truncate() / clip.w);
    let pixels = ndc.zip(camera.physical_viewport_rect()).map(|(p, rect)| {
        [
            rect.min.x as f32 + (p.x + 1.) * rect.width() as f32 / 2.,
            rect.min.y as f32 + (1. - p.y) * rect.height() as f32 / 2.,
        ]
    });
    json!({"world":point.to_array(),"view":view.to_array(),"clip":clip.to_array(),"ndc":ndc.map(|v| v.to_array()),"physical_viewport_pixel":pixels,"behind_camera":view.z>=0.,"clip_w_nonpositive":clip.w<=0.})
}
fn player_root(world: &World, mut e: Entity) -> Option<Entity> {
    // Existing player body mesh is on its actor. Also trace actual descendants,
    // so diagnostics remain useful if the renderer moves it under an actor.
    for _ in 0..64 {
        if world.get::<Player>(e).is_some() {
            return Some(e);
        }
        e = world.get::<ChildOf>(e)?.parent();
    }
    None
}
/// Captured at the call site; no system scheduling, transforms or visibility
/// are updated here. Explicitly distinguish stored post-update state from
/// potentially newer local Update values.
pub(super) fn capture(world: &World) -> Value {
    let mut cameras = Vec::new();
    let mut meshes = Vec::new();
    let players=world.iter_entities().filter(|e|e.contains::<Player>()).map(|e|json!({"entity":e.id().to_bits(),"slot":e.get::<ActorSlot>().map(|s|s.0),"has_mesh3d":e.contains::<Mesh3d>(),"has_character_visual":e.contains::<crate::character_visual::CharacterVisual>()})).collect::<Vec<_>>();
    let camera_entities = world
        .iter_entities()
        .filter(|e| e.contains::<FollowCamera>())
        .map(|e| e.id())
        .collect::<Vec<_>>();
    for e in world.iter_entities() {
        let Some(handle) = e.get::<Mesh3d>() else {
            continue;
        };
        let Some(root) = player_root(world, e.id()) else {
            continue;
        };
        let asset = world
            .get_resource::<Assets<Mesh>>()
            .and_then(|assets| assets.get(&handle.0));
        let asset_bounds = asset.and_then(MeshAabb::get_aabb);
        let aabb = e.get::<Aabb>().copied();
        let transform = e.get::<GlobalTransform>();
        let points = transform
            .map(|t| {
                let mut points = vec![("mesh_origin", t.translation())];
                if let Some(a) = asset_bounds.or(aabb) {
                    let center = Vec3::from(a.center);
                    let y = Vec3::Y * a.half_extents.y;
                    points.extend([
                        ("bounds_center", t.transform_point(center)),
                        ("bounds_top_center", t.transform_point(center + y)),
                        ("bounds_bottom_center", t.transform_point(center - y)),
                    ]);
                }
                points
            })
            .unwrap_or_default();
        let per_camera=camera_entities.iter().filter_map(|id|{
   let camera=world.get::<Camera>(*id)?;let stored_frustum=world.get::<Frustum>(*id);
   let list=world.get::<VisibleEntities>(*id);
   Some(json!({"camera_entity":id.to_bits(),"points":points.iter().map(|(name,p)|json!({"name":name,"projection":project_point(camera,world.get::<GlobalTransform>(*id),*p)})).collect::<Vec<_>>(),"listed_in_stored_camera_visible_meshes":list.map(|l|l.get(std::any::TypeId::of::<Mesh3d>()).contains(&e.id())),"stored_frustum_intersects_component_aabb":stored_frustum.zip(aabb).zip(transform).map(|((f,a),t)|f.intersects_obb(&a,&t.affine(),true,true))}))
  }).collect::<Vec<_>>();
        let visual = e.get::<crate::character_visual::CharacterVisual>();
        let material=e.get::<MeshMaterial3d<StandardMaterial>>().map(|handle|{
            let asset=world.get_resource::<Assets<StandardMaterial>>().and_then(|assets|assets.get(&handle.0));
            json!({"asset_id":format!("{:?}",handle.0.id()),"asset_present":asset.is_some(),"configuration":asset.map(|m|json!({"base_color_linear_rgba":m.base_color.to_linear().to_f32_array(),"alpha_mode":format!("{:?}",m.alpha_mode),"cull_mode":format!("{:?}",m.cull_mode),"double_sided":m.double_sided,"unlit":m.unlit}))})
        });
        meshes.push(json!({"render_entity":e.id().to_bits(),"player_root_entity":root.to_bits(),"slot":world.get::<ActorSlot>(root).map(|s|s.0),"is_character_body_mesh":visual.is_some(),"mesh_asset_id":format!("{:?}",handle.0.id()),"mesh_asset_present":asset.is_some(),"standard_material":material,"vertex_count":asset.map(Mesh::count_vertices),"rendered_pose":visual.map(|p|json!({"clip":p.clip,"frame":p.frame,"vertical_root":p.vertical_root,"local_forward_offset":p.local_forward_offset})),"local_transform":e.get::<Transform>().map(local),"global_transform":transform.map(global),"visibility":e.get::<Visibility>().map(|v|format!("{v:?}")),"inherited_visibility":e.get::<InheritedVisibility>().map(|v|v.get()),"any_view_visibility":e.get::<ViewVisibility>().map(|v|v.get()),"no_frustum_culling":e.contains::<NoFrustumCulling>(),"explicit_render_layers":e.get::<RenderLayers>().map(|l|l.iter().collect::<Vec<_>>()),"component_aabb":aabb.map(|a|bounds(a,transform)),"current_mesh_asset_aabb":asset_bounds.map(|a|bounds(a,transform)),"projected_bounds_source":if asset_bounds.is_some(){"current_mesh_asset"}else if aabb.is_some(){"stored_component_aabb"}else{"none"},"camera_projections":per_camera}));
    }
    for id in camera_entities {
        let e = world.entity(id);
        let camera = e.get::<Camera>();
        cameras.push(json!({"entity":id.to_bits(),"local_transform":e.get::<Transform>().map(local),"global_transform":e.get::<GlobalTransform>().map(global),"projection":e.get::<Projection>().map(projection),"camera":camera.map(|c|json!({"active":c.is_active,"order":c.order,"clear_color":format!("{:?}",c.clear_color),"explicit_viewport":c.viewport.as_ref().map(|v|json!({"physical_position":v.physical_position.to_array(),"physical_size":v.physical_size.to_array(),"depth":[v.depth.start,v.depth.end]})),"physical_viewport_rect":c.physical_viewport_rect().map(|r|json!({"min":r.min.to_array(),"max":r.max.to_array()})),"logical_viewport_size":c.logical_viewport_size().map(|v| v.to_array()),"target_info":c.computed.target_info.as_ref().map(|t|json!({"physical_size":t.physical_size.to_array(),"scale_factor":t.scale_factor})),"computed_clip_from_view_columns":c.clip_from_view().to_cols_array(),"sub_camera_view":c.sub_camera_view.as_ref().map(|s|json!({"full_size":s.full_size.to_array(),"size":s.size.to_array(),"offset":s.offset.to_array()}))})),"render_target":e.get::<bevy::camera::RenderTarget>().map(|t|target(world,t)),"explicit_render_layers":e.get::<RenderLayers>().map(|l|l.iter().collect::<Vec<_>>()),"hdr":e.contains::<bevy::camera::Hdr>(),"stored_frustum":e.get::<Frustum>().map(|f|f.half_spaces.map(|p|p.normal_d().to_array()))}));
    }
    json!({"schema":1,"projection_basis":"stored computed camera matrix and GlobalTransform; viewport is its current main-world value; no phase synchronization is performed","capture_scope":"Read-only main-world state at issue_context call. F8 normally calls from Update without ordering against camera/animation Update. Local transforms/mesh assets may be newer than last completed PostUpdate global transforms, computed camera projection, AABB and visibility. Screenshot completes asynchronously; this is not a guaranteed matching GPU frame.","occlusion_assessment":"not_available_without_depth; clip points and visibility flags do not establish pixel occlusion","frame_count":world.get_resource::<bevy::diagnostic::FrameCount>().map(|f|f.0),"simulation_tick":world.get_resource::<StageRun>().map(|r|r.ticks),"game_phase":world.get_resource::<State<crate::game::GamePhase>>().map(|s|format!("{:?}",s.get())),"virtual_time":world.get_resource::<Time<Virtual>>().map(|t|json!({"elapsed_seconds":t.elapsed_secs_f64(),"delta_seconds":t.delta_secs_f64(),"paused":t.is_paused()})),"fixed_time":world.get_resource::<Time<Fixed>>().map(|t|json!({"elapsed_seconds":t.elapsed_secs_f64(),"timestep_seconds":t.timestep().as_secs_f64(),"overstep_seconds":t.overstep().as_secs_f64()})),"source_tracking":world.get_resource::<crate::camera_heading::CameraHeading>().map(|c|c.diagnostic_state()),"players":players,"follow_cameras":cameras,"player_render_meshes":meshes})
}

