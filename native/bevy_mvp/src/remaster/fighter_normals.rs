//! Render-only finishing for the skinned ACH faces from 00427180.
//! The main-world mesh is also the input to the next animation blend. Work
//! on the extracted copy, after that blend, before Bevy uploads its buffers.
use crate::{
    character_visual::{CharacterAssets, CharacterVisual},
    content::CharacterId,
    game::Fighter,
    remaster_rendering::RemasterRenderingSettings,
};
use bevy::tasks::{ComputeTaskPool, ParallelSliceMut};
use bevy::{
    asset::{AssetEventSystems, AssetId},
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        mesh::{RenderMesh, allocator::allocate_and_free_meshes},
        render_asset::ExtractedAssets,
    },
};
use bevy::{
    mesh::{MeshVertexAttribute, VertexAttributeValues},
    render::render_resource::VertexFormat,
};
use std::collections::{HashMap, HashSet};
#[path = "surface_tangents.rs"]
mod surface_tangents;

// Only the extracted mesh exposes previous pose. A gameplay animation blend
// and the next simulation tick always see the original ACH vertex stream.
pub(crate) const PREVIOUS_POSE: MeshVertexAttribute =
    MeshVertexAttribute::new("PreviousPose", 0x4650_4f53_4501, VertexFormat::Float32x3);
#[path = "fighter_surface.rs"]
mod fighter_surface;
use fighter_surface::Surface;

type Fighters = (With<CharacterVisual>, With<Fighter>);

#[derive(Resource, Default)]
struct FighterMeshes {
    revision: Option<bevy::ecs::change_detection::Tick>,
    actors: HashMap<AssetId<Mesh>, CharacterId>,
    surfaces: HashMap<CharacterId, Surface>,
    velocity: bool,
    previous: HashMap<AssetId<Mesh>, (CharacterId, Vec<[f32; 3]>)>,
}

pub(super) fn install(app: &mut App) {
    app.add_systems(PostUpdate, refresh_on_toggle.before(AssetEventSystems))
        .add_systems(PostUpdate, settle_pose.after(AssetEventSystems));
    app.sub_app_mut(RenderApp)
        .init_resource::<FighterMeshes>()
        .add_systems(ExtractSchedule, extract_fighters)
        .add_systems(
            Render,
            finish_fighters
                .in_set(RenderSystems::PrepareAssets)
                .before(allocate_and_free_meshes),
        );
}

fn tracks_pose(settings: &RemasterRenderingSettings) -> bool {
    settings.stylized() && (settings.motion_blur || settings.temporal_aa)
}

// A paused fighter may have no pose change. Refresh its draw buffers once
// on either transition, including the return to the original flat mesh.
fn refresh_on_toggle(
    settings: Res<RemasterRenderingSettings>,
    actors: Query<&Mesh3d, Fighters>,
    mut previous: Local<Option<(bool, bool)>>,
    mut events: MessageWriter<AssetEvent<Mesh>>,
) {
    let active = (settings.stylized(), tracks_pose(&settings));
    if previous.replace(active).is_some_and(|old| old != active) {
        for mesh in &actors {
            events.write(AssetEvent::Modified { id: mesh.0.id() });
        }
    }
}

// When animation stops, publish its final pose once more. The next draw
// then has zero limb velocity even if the camera alone continues moving.
fn settle_pose(
    settings: Res<RemasterRenderingSettings>,
    actors: Query<&Mesh3d, Fighters>,
    mut events: ParamSet<(
        MessageReader<AssetEvent<Mesh>>,
        MessageWriter<AssetEvent<Mesh>>,
    )>,
    mut pending: Local<HashSet<AssetId<Mesh>>>,
) {
    if !tracks_pose(&settings) {
        pending.clear();
        events.p0().clear();
        return;
    }
    let active: HashSet<_> = actors.iter().map(|m| m.0.id()).collect();
    let changed: HashSet<_> = events
        .p0()
        .read()
        .filter_map(|e| match *e {
            AssetEvent::Added { id } | AssetEvent::Modified { id } if active.contains(&id) => {
                Some(id)
            }
            _ => None,
        })
        .collect();
    for id in pending.drain() {
        if active.contains(&id) && !changed.contains(&id) {
            events.p1().write(AssetEvent::Modified { id });
        }
    }
    events.p0().clear(); // don't treat our own settling draw as fresh motion
    *pending = changed;
}

fn extract_fighters(
    settings: Extract<Res<RemasterRenderingSettings>>,
    art: Extract<Option<Res<CharacterAssets>>>,
    actors: Extract<Query<(&Mesh3d, &CharacterId), Fighters>>,
    mut targets: ResMut<FighterMeshes>,
) {
    targets.actors.clear();
    targets.velocity = tracks_pose(&settings);
    let Some(art) = art.as_ref() else { return };
    if targets.revision.replace(art.last_changed()) != Some(art.last_changed()) {
        targets.surfaces.clear();
        targets.previous.clear();
    }
    if !settings.stylized() {
        return;
    }
    for (mesh, &id) in &actors {
        if let std::collections::hash_map::Entry::Vacant(slot) = targets.surfaces.entry(id) {
            let Some(panels) = art.fighter_panels(id) else {
                continue;
            };
            slot.insert(Surface::new(panels));
        }
        targets.actors.insert(mesh.0.id(), id);
    }
}

fn finish_fighters(
    mut targets: ResMut<FighterMeshes>,
    mut meshes: ResMut<ExtractedAssets<RenderMesh>>,
) {
    let FighterMeshes {
        actors,
        surfaces,
        velocity,
        previous,
        ..
    } = &mut *targets;
    previous.retain(|id, (owner, _)| *velocity && actors.get(id) == Some(owner));
    // Each patch mesh is independent. Share subdivision and tangent work
    // across Bevy's workers, then update the pose cache on the render thread.
    let finish = |_: usize, chunk: &mut [(AssetId<Mesh>, Mesh)]| {
        for (id, mesh) in chunk {
            if let Some(actor) = actors.get(id) {
                surfaces[actor].finish(mesh);
            }
            // Static meshes are uploaded only once. Install TBN even when
            // the pack starts off so enabling it won't reload the level.
            surface_tangents::add(mesh);
        }
    };
    if meshes.extracted.len() > 1 {
        meshes
            .extracted
            .par_splat_map_mut(ComputeTaskPool::get(), None, finish);
    } else {
        finish(0, &mut meshes.extracted);
    }
    if !*velocity {
        return;
    }
    for (id, mesh) in &mut meshes.extracted {
        if let Some(actor) = actors.get(id)
            && mesh.contains_attribute(Mesh::ATTRIBUTE_UV_1)
            && let Some(VertexAttributeValues::Float32x3(current)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        {
            let old = previous.insert(*id, (*actor, current.clone()));
            let pose = old
                .filter(|(_, p)| p.len() == current.len())
                .map_or_else(|| current.clone(), |(_, p)| p);
            mesh.insert_attribute(PREVIOUS_POSE, pose);
        }
    }
}


