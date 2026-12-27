//! Jet36B/36C tapered textured ribbons in the native GPU renderer. Both
//! source passes live in one mesh, preserving primitive/blend order.
use crate::{
    effect_visual::EffectSpriteAtlasHandles, game::world_effects::WorldEffects,
    presentation::FollowCamera,
};
use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::PrimitiveTopology};
use fighting_force_pc_core::pc_jet_trail::{JetTrailView, ribbon_style};
#[derive(Component)]
struct JetRibbonVisual(usize);
#[derive(Resource)]
struct RibbonMaterial(Handle<StandardMaterial>);
pub(crate) struct JetRibbonVisualPlugin;
impl Plugin for JetRibbonVisualPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, (setup_material, sync_ribbons).chain().run_if(crate::stage_render_binding::ordinary_projection_active).before(bevy::transform::TransformSystems::Propagate));
    }
}
fn setup_material(
    mut commands: Commands,
    atlas: Option<Res<EffectSpriteAtlasHandles>>,
    material: Option<Res<RibbonMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(atlas) = atlas else {
        return;
    };
    if let Some(material) = material {
        if atlas.is_changed()
            && let Some(mut material) = materials.get_mut(&material.0)
        {
            material.base_color_texture = Some(atlas.texture.clone());
        }
        return;
    }
    commands.insert_resource(RibbonMaterial(materials.add(StandardMaterial {
        base_color: Color::srgba(1., 1., 1., 120.0 / 255.),
        base_color_texture: Some(atlas.texture.clone()),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        double_sided: true,
        cull_mode: None,
        ..default()
    })));
}
/// Match source448bc0's perspective endpoint widths while allowing Bevy's
/// GPU near/screen clipping. Source sizes are PDT pixel widths, not atlasUVs.
fn ribbon_positions(
    view: &JetTrailView,
    width: u16,
    camera: &Transform,
    perspective: &PerspectiveProjection,
) -> Option<[[Vec3; 4]; 2]> {
    let world =
        |p: [i32; 3]| Vec3::new(p[0] as f32, -(p[1] as f32), p[2] as f32) / (65536.0 * 256.0);
    let start = world(view.position);
    let end = world(view.end);
    let inverse = camera.rotation.inverse();
    let sv = inverse * (start - camera.translation);
    let ev = inverse * (end - camera.translation);
    if sv.z >= 0. || ev.z >= 0. {
        return None;
    }
    let delta = sv.truncate() / (-sv.z) - ev.truncate() / (-ev.z);
    let perpendicular = Vec2::new(-delta.y, delta.x).try_normalize()?;
    let axis = camera.rotation * Vec3::new(perpendicular.x, perpendicular.y, 0.);
    let focal = 480.0 / (2.0 * (perspective.fov * 0.5).tan());
    let scale = 639.0 / 320.0;
    let coefficient = f32::from(width) * 0.5 * scale * scale / (focal * 256.0);
    let style = ribbon_style(view.variant).ok()?;
    Some(style.endpoint_widths.map(|[end_width, start_width]| {
        let ew = axis * (f32::from(end_width) * coefficient);
        let sw = axis * (f32::from(start_width) * coefficient);
        [end - ew, start - sw, start + sw, end + ew]
    }))
}
fn ribbon_mesh(positions: [[Vec3; 4]; 2], uv: [[f32; 2]; 4]) -> Mesh {
    let order = [0, 1, 2, 0, 2, 3];
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        positions
            .into_iter()
            .flat_map(|quad| order.map(|i| quad[i].to_array()))
            .collect::<Vec<_>>(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        (0..2)
            .flat_map(|_| order.map(|i| uv[i]))
            .collect::<Vec<_>>(),
    );
    mesh.compute_flat_normals();
    mesh
}
fn sync_ribbons(
    mut commands: Commands,
    effects: Res<WorldEffects>,
    atlas: Option<Res<EffectSpriteAtlasHandles>>,
    material: Option<Res<RibbonMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    camera: Query<(&Transform, &Projection), (With<FollowCamera>, Without<JetRibbonVisual>)>,
    mut visuals: Query<(Entity, &JetRibbonVisual, &Mesh3d, &mut Visibility), Without<FollowCamera>>,
) {
    let (Some(atlas), Some(material)) = (atlas, material) else {
        return;
    };
    let Ok((camera, Projection::Perspective(perspective))) = camera.single() else {
        return;
    };
    let current = effects.jet_presentations();
    let mut existing = std::collections::HashSet::new();
    for (entity, visual, mesh, mut visibility) in &mut visuals {
        let Some(view) = current.iter().find(|v| v.slot == visual.0) else {
            meshes.remove(mesh.id());
            commands.entity(entity).despawn();
            continue;
        };
        existing.insert(view.slot);
        let Some(style) = ribbon_style(view.variant).ok() else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let ordinal = style.ordinal as usize;
        let Some((&width, &uv)) = atlas
            .source_sizes
            .get(ordinal)
            .map(|v| &v[0])
            .zip(atlas.uvs.get(ordinal))
        else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let Some(positions) = ribbon_positions(view, width, camera, perspective) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        *visibility = Visibility::Inherited;
        if let Some(mut mesh) = meshes.get_mut(mesh.id()) {
            *mesh = ribbon_mesh(positions, uv);
        }
    }
    for view in current {
        if existing.contains(&view.slot) {
            continue;
        }
        let Some(style) = ribbon_style(view.variant).ok() else {
            continue;
        };
        let ordinal = style.ordinal as usize;
        let Some((size, uv)) = atlas.source_sizes.get(ordinal).zip(atlas.uvs.get(ordinal)) else {
            continue;
        };
        let Some(positions) = ribbon_positions(view, size[0], camera, perspective) else {
            continue;
        };
        commands.spawn((
            JetRibbonVisual(view.slot),
            Mesh3d(meshes.add(ribbon_mesh(positions, *uv))),
            MeshMaterial3d(material.0.clone()),
            Transform::default(),
        ));
    }
}

