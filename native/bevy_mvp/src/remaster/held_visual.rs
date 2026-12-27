//! Actor hand visuals. PC 00443a20 draws linked right and left items after
//! the posed ACH body; acquisition and use remain in the item subsystem.

use super::super::{
    character_visual::{CharacterAssets, CharacterVisual, RenderedSkeleton, character_smoothing::PoseBlend},
    content::CharacterId,
    game::{
        Fighter,
        world_items::{EnemyEquipment, ItemLocation, PlayerEquipment, WorldItems},
    },
};
use super::item_visual::ItemMeshHandles;
use bevy::prelude::*;
use std::collections::{HashMap, HashSet};

#[derive(Component)]
pub(crate) struct HeldModelVisual {
    actor: Entity,
    left_hand: bool,
    model_id: i32,
    item_slot: Option<usize>,
    source_local: Transform,
    blend_origin: Option<Transform>,
}

pub(crate) fn sync_held_models(
    mut commands: Commands,
    art: Res<CharacterAssets>,
    items: Res<WorldItems>,
    handles: Res<ItemMeshHandles>,
    actors: Query<
        (
            Entity,
            &CharacterId,
            &CharacterVisual,
            Option<&RenderedSkeleton>,
            Option<&PlayerEquipment>,
            Option<&EnemyEquipment>,
            Option<&PoseBlend>,
        ),
        With<Fighter>,
    >,
    mut visuals: Query<(
        Entity,
        &mut HeldModelVisual,
        &mut Visibility,
        &mut Transform,
        &mut Mesh3d,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
    mut reported: Local<HashSet<(Entity, bool, i32, &'static str)>>,
) {
    let existing: HashMap<_, _> = visuals
        .iter()
        .map(|(entity, visual, ..)| ((visual.actor, visual.left_hand), entity))
        .collect();
    for (actor, character, pose, skeleton, player, enemy, blend) in &actors {
        let right = player
            .and_then(|p| p.right)
            .or_else(|| enemy.and_then(|e| e.right));
        let left = player
            .and_then(|p| p.left)
            .or_else(|| enemy.and_then(|e| e.left));
        for (left_hand, slot) in [(false, right), (true, left)] {
            let key = (actor, left_hand);
            let held = slot.and_then(|slot| {
                items.slots.get(slot).filter(|item| item.location == ItemLocation::Held)
                    .map(|item| (slot, item))
            });
            let Some((slot, item)) = held else {
                if let Some(entity) = existing.get(&key)
                    && let Ok((_, mut visual, mut visibility, ..)) = visuals.get_mut(*entity)
                {
                    visual.item_slot = None;
                    *visibility = Visibility::Hidden;
                }
                continue;
            };
            let Some((mesh, material)) = handles.0.get(&item.model_id) else {
                if let Some(entity) = existing.get(&key)
                    && let Ok((_, mut visual, mut visibility, ..)) = visuals.get_mut(*entity)
                {
                    visual.item_slot = None;
                    *visibility = Visibility::Hidden;
                }
                if reported.insert((actor, left_hand, item.model_id, "mesh")) {
                    warn!(
                        "PC held model {:#x} for actor {actor:?} has no loaded MOD visual",
                        item.model_id
                    );
                }
                continue;
            };
            let local = art.actor_render_pose(*character, pose, skeleton)
                .and_then(|pose| art.held_model_transform(*character, pose, item.model_id, left_hand));
            // Canonical skeleton uploads currently snap. Only follow a
            // display blend when the body is using its clip-based blend.
            let blend = blend.filter(|_| skeleton.is_none());
            let local = match local {
                Ok(local) => local,
                Err(error) => {
                    if let Some(entity) = existing.get(&key)
                        && let Ok((_, mut visual, mut visibility, ..)) = visuals.get_mut(*entity)
                    {
                        visual.item_slot = None;
                        *visibility = Visibility::Hidden;
                    }
                    if reported.insert((actor, left_hand, item.model_id, "pose")) {
                        warn!(
                            "PC held model {:#x} for actor {actor:?} has no actor hand pose: {error}",
                            item.model_id
                        );
                    }
                    continue;
                }
            };
            if let Some(entity) = existing.get(&key) {
                if let Ok((
                    _,
                    mut visual,
                    mut visibility,
                    mut transform,
                    mut current_mesh,
                    mut current_material,
                )) = visuals.get_mut(*entity)
                {
                    let new_model =
                        visual.model_id != item.model_id || visual.item_slot != Some(slot)
                            || *visibility == Visibility::Hidden;
                    if visual.model_id != item.model_id {
                        visual.model_id = item.model_id;
                        current_mesh.0 = mesh.clone();
                        current_material.0 = material.clone();
                    }
                    let pose_changed = visual.source_local != local;
                    visual.item_slot = Some(slot);
                    if pose_changed || new_model {
                        visual.source_local = local;
                        visual.blend_origin =
                            if !new_model && blend.is_some_and(|blend| blend.active) {
                                Some(*transform)
                            } else {
                                None
                            };
                    }
                    *transform = match (blend, visual.blend_origin) {
                        (Some(blend), Some(origin)) if blend.active => Transform {
                            translation: origin.translation.lerp(local.translation, blend.alpha),
                            rotation: origin.rotation.slerp(local.rotation, blend.alpha),
                            scale: origin.scale.lerp(local.scale, blend.alpha),
                        },
                        _ => {
                            visual.blend_origin = None;
                            local
                        }
                    };
                    // Visible would bypass the parent actor's boarding or death gate.
                    *visibility = Visibility::Inherited;
                }
            } else {
                let visual = commands
                    .spawn((
                        crate::stage_render_binding::StageRenderEntity,
                        HeldModelVisual {
                            actor,
                            left_hand,
                            model_id: item.model_id,
                            item_slot: Some(slot),
                            source_local: local,
                            blend_origin: None,
                        },
                        Visibility::Inherited,
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(material.clone()),
                        local,
                    ))
                    .id();
                commands.entity(actor).add_child(visual);
            }
        }
    }
}
