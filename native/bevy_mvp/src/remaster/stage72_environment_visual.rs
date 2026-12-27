//!44BD80 draw projections consume Stage72MotionHost; no second lift clock.
use crate::{stage_visual::item_visual::ItemMeshHandles, stage72_motion::Stage72MotionHost};
use bevy::prelude::*;
use fighting_force_pc_core::pc_stage72_environment_draw::{DRAW_BAND_COUNT, additional_parts};
#[derive(Component)]
pub(crate) struct Stage72EnvironmentRoot;
#[derive(Component)]
#[require(Visibility)]
struct LiftBand {
    ordinal: usize,
}
pub(crate) struct Stage72EnvironmentVisualPlugin;
impl Plugin for Stage72EnvironmentVisualPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn)
            .add_systems(Update, sync.run_if(crate::stage_render_binding::ordinary_projection_active));
    }
}
pub(crate) fn spawn(
    mut commands: Commands,
    roots: Query<Entity, With<Stage72EnvironmentRoot>>,
    handles: Option<Res<ItemMeshHandles>>,
) {
    if roots.is_empty() {
        return;
    }
    let Some(handles) = handles else {
        error!("Stage72 lift surfaces absent");
        return;
    };
    let Some((mesh, material)) = handles.0.get(&0x1b8) else {
        error!("Stage72 registered LIFTBOT2 surface absent");
        return;
    };
    for root in &roots {
        commands.entity(root).with_children(|children| {
            for ordinal in 0..DRAW_BAND_COUNT {
                children.spawn((
                    LiftBand { ordinal },
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::default(),
                    Visibility::Hidden,
                ));
            }
        });
    }
}
fn sync(
    motion: Option<Res<Stage72MotionHost>>,
    handles: Option<Res<ItemMeshHandles>>,
    mut bands: Query<(
        &LiftBand,
        &mut Mesh3d,
        &mut MeshMaterial3d<StandardMaterial>,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    let (Some(motion), Some(handles)) = (motion, handles) else {
        for (_, _, _, _, mut visibility) in &mut bands {
            *visibility = Visibility::Hidden;
        }
        return;
    };
    let parts = additional_parts(motion.motion.environment_offset);
    for (binding, mut mesh, mut material, mut transform, mut visibility) in &mut bands {
        let Some(part) = parts.get(binding.ordinal) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let Some((geometry, surface)) = handles.0.get(&part.model) else {
            error!("Stage72 lift model{:x} surface absent", part.model);
            *visibility = Visibility::Hidden;
            continue;
        };
        mesh.0 = geometry.clone();
        material.0 = surface.clone();
        //Child inherits the actual static object's placement/yaw. Source local
        //Y points down; MOD projection uses256source units perworld unit.
        *transform = Transform::from_xyz(0., -(part.translation_y as f32) / 65536. / 256., 0.);
        *visibility = Visibility::Visible;
    }
}

