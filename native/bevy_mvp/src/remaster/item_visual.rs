//! Shared held and dropped item mesh handles for source stage MOD records.

use super::super::game::world_items::{ItemLocation, WorldItem, WorldItems};
use bevy::prelude::*;
use crate::cinematic_render_offsets::RenderOffsets;
use fighting_force_pc_core::{pc_scene_debris::{RigidPartKind, SceneDebris}, pc_scene_matrix::SceneMatrix};
use std::collections::{HashMap, HashSet};

const WORLD_SCALE: f32 = 1.0 / 256.0;

/// Each stage loader supplies the MODs actually registered by its PC loader,
/// with meshes decoded against that stage's PDT descriptor groups.
#[derive(Resource)]
pub(crate) struct ItemMeshHandles(pub HashMap<i32, (Handle<Mesh>, Handle<StandardMaterial>)>);

#[derive(Component)]
pub(crate) struct GroundItemVisual {
    pub slot: usize,
    pub model_id: i32,
}

fn transform(item: &WorldItem, exe: &[u8], offsets: Option<&RenderOffsets>) -> Transform {
    if let ItemLocation::HoverBike { flight, .. } = item.location {
        // All four HBIKMEN MOD headers have height zero, checked by the
        // Stage63 asset decoder. Other item callbacks retain their own path.
        let matrix = crate::stage_scene_visual::source_item_matrix(exe, flight.position,
            flight.heading, flight.pitch, flight.bank).expect("source hover-bike matrix tables");
        return crate::stage_scene_visual::source_matrix_transform(matrix);
    }
    if let Some(debris @ (SceneDebris::Rigid { .. } | SceneDebris::Window(_) | SceneDebris::Paper(_))) =
        item.scene_debris
    {
        let mut position = [item.position.x, item.y_fixed, item.position.z];
        let mut heading = item.heading;
        match debris {
            SceneDebris::Paper(paper) => {
                // 40B270 applies phase to display Z only and omits item yaw.
                let phase = usize::from(paper.phase & 0x1ff) * 4;
                let cosine = fighting_force_pc_core::pc_collision_math::cos(exe, phase)
                    .expect("source paper phase table");
                position[2] = position[2].wrapping_sub(cosine * 0x200);
                heading = 0;
            }
            _ => {
                // The default 449620 draw adds the loader's C651C0 value.
                let height = offsets.map_or(0, |offsets| {
                    offsets.get(item.model_id).expect("source loose debris model ID")
                });
                position[1] = position[1].wrapping_add(height);
            }
        }
        let [pitch, roll] = debris.angles();
        // 401DF0/401F00/401CE0 use (angle >> 5) & 0x7ff.
        let angle = |word: i16| i32::from(word) & !31;
        let mut matrix = SceneMatrix::identity();
        matrix.translate(position);
        matrix.rotate_x(exe, 0x8000).expect("source debris X flip");
        if heading != 0 {
            matrix.rotate_y(exe, angle(heading)).expect("source debris yaw");
        }
        if pitch != 0 {
            matrix.rotate_x(exe, angle(pitch)).expect("source debris pitch");
        }
        if roll != 0 {
            matrix.rotate_z(exe, angle(roll)).expect("source debris roll");
        }
        return crate::stage_scene_visual::source_matrix_transform(matrix);
    }
    Transform::from_translation(Vec3::new(
        item.position.x as f32 / 65536.0 * WORLD_SCALE,
        -(item.y_fixed as f32) / 65536.0 * WORLD_SCALE,
        item.position.z as f32 / 65536.0 * WORLD_SCALE,
    ))
    .with_rotation(Quat::from_rotation_y(
        -(item.heading as f32) * std::f32::consts::TAU / 65536.0,
    ) * Quat::from_rotation_x(-f32::from(item.presentation_pitch())
        * std::f32::consts::TAU / 65536.0)
        * Quat::from_rotation_z(-f32::from(item.presentation_roll())*std::f32::consts::TAU/65536.0))
}

fn ground_item_visibility(item: &WorldItem) -> Visibility {
    // The generic draw reads the signed retirement word. Typed debris
    // may use the corresponding physical field for something else.
    let retirement = match item.scene_debris {
        Some(SceneDebris::Rigid { kind: RigidPartKind::Gate, motion }) => motion.retirement,
        None if item.has_consumable_lifetime()
            || fighting_force_pc_core::pc_free_item_physics::retires_when_empty(item.model_id) =>
        {
            item.use_count
        }
        _ => 0,
    };
    if !matches!(item.location, ItemLocation::Ground | ItemLocation::Dropped | ItemLocation::LoosePart | ItemLocation::HoverBike { .. })
        || (retirement < 0 && retirement & 2 != 0)
    {
        Visibility::Hidden
    } else {
        Visibility::Visible
    }
}

pub(crate) fn attach_ground_items(
    mut commands: Commands,
    items: Res<WorldItems>,
    collision: Res<crate::world_collision::WorldCollision>,
    handles: Res<ItemMeshHandles>,
    offsets: Option<Res<RenderOffsets>>,
    visuals: Query<&GroundItemVisual>,
    mut reported: Local<HashSet<(usize, i32)>>,
) {
    if !items.is_changed() { return; }
    let existing: HashSet<_> = visuals.iter().map(|visual| visual.slot).collect();
    for (slot, item) in items.slots.iter().enumerate() {
        if !matches!(item.location, ItemLocation::Ground | ItemLocation::Dropped | ItemLocation::LoosePart | ItemLocation::HoverBike { .. })
            || existing.contains(&slot) { continue; }
        let Some((mesh, material)) = handles.0.get(&item.model_id) else {
            if reported.insert((slot, item.model_id)) {
                error!("ground item slot {slot} model {:#x} has no original MOD mesh/texture", item.model_id);
            }
            continue;
        };
        commands.spawn((
            crate::stage_render_binding::StageRenderEntity,
            GroundItemVisual { slot, model_id: item.model_id },
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            transform(item, collision.executable(), offsets.as_deref()),
            ground_item_visibility(item),
        ));
        info!("attached source MOD for ground item slot {slot} model {:#x}", item.model_id);
    }
}

pub(crate) fn sync_ground_items(
    items: Res<WorldItems>,
    collision: Res<crate::world_collision::WorldCollision>,
    handles: Res<ItemMeshHandles>,
    offsets: Option<Res<RenderOffsets>>,
    mut visuals: Query<(
        &mut GroundItemVisual, &mut Visibility, &mut Transform,
        &mut Mesh3d, &mut MeshMaterial3d<StandardMaterial>,
    )>,
    mut reported: Local<HashSet<(usize, i32)>>,
) {
    if !items.is_changed() { return; }
    for (mut visual, mut visibility, mut pose, mut mesh, mut material) in &mut visuals {
        let Some(item) = items.slots.get(visual.slot) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        *visibility = ground_item_visibility(item);
        if *visibility == Visibility::Hidden { continue; }
        if visual.model_id != item.model_id {
            let Some((next_mesh, next_material)) = handles.0.get(&item.model_id) else {
                if reported.insert((visual.slot, item.model_id)) {
                    error!("ground item slot {} model {:#x} has no original MOD mesh/texture", visual.slot, item.model_id);
                }
                *visibility = Visibility::Hidden;
                continue;
            };
            mesh.0 = next_mesh.clone();
            material.0 = next_material.clone();
            visual.model_id = item.model_id;
        }
        *pose = transform(item, collision.executable(), offsets.as_deref());
    }
}





