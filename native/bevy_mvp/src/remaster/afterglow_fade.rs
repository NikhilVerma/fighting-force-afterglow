//! Transparent edges of the player cutaway. The opaque pass leaves a
//! window in its depth buffer. A second draw shades just the transition
//! over the revealed scene, so neither TAA nor a noise mask has to invent
//! partial coverage. Only nearby, intersecting meshes need the second draw.
use super::{
    super::{CityMaterial, Finish},
    Frame,
};
use crate::remaster_rendering::RemasterRenderingSettings;
use bevy::{
    asset::AssetId,
    camera::{primitives::Aabb, visibility::RenderLayers},
    light::NotShadowCaster,
    math::Affine3A,
    mesh::MeshTag,
    prelude::*,
};
use std::collections::HashMap;

#[derive(Component)]
pub(in crate::afterglow::city) struct Edge;

const SOFT_EDGE: u32 = 1 << 25;

pub(in crate::afterglow::city) fn prepare(
    mut commands: Commands,
    settings: Res<RemasterRenderingSettings>,
    rows: Query<
        (
            Entity,
            &Mesh3d,
            Ref<MeshMaterial3d<CityMaterial>>,
            &MeshTag,
            Option<&RenderLayers>,
        ),
        Without<Edge>,
    >,
    edges: Query<Entity, With<Edge>>,
    mut paints: ResMut<Assets<CityMaterial>>,
    mut cache: Local<HashMap<AssetId<CityMaterial>, Handle<CityMaterial>>>,
) {
    if !settings.stylized() || !settings.scene.clear_view {
        for id in &edges {
            commands.entity(id).try_despawn();
        }
        cache.clear();
        return;
    }
    cache.retain(|source, _| paints.contains(*source));
    let reset = cache.is_empty();
    for (entity, mesh, material, tag, mask) in &rows {
        if tag.value & 255 == Finish::Ground as u32 {
            continue;
        }
        let key = material.0.id();
        let Some(source) = paints.get(key) else {
            continue;
        };
        let cutoff = match source.base.alpha_mode {
            AlphaMode::Opaque => 0,
            AlphaMode::Mask(c) => (255. * c).round() as u32,
            _ => continue,
        };
        let needs_map = match cache.get(&key).and_then(|m| paints.get(m)) {
            None => true,
            Some(m) => crate::remaster_rendering::response_changed(&m.base, &source.base),
        };
        if needs_map {
            let mut edge = source.clone();
            edge.base.alpha_mode = AlphaMode::Blend;
            edge.extension.cutaway = true;
            if let Some(id) = cache.get(&key) {
                *paints.get_mut(id).unwrap() = edge;
            } else {
                cache.insert(key, paints.add(edge));
            }
        }
        if reset || material.is_added() {
            commands.spawn((
                Edge,
                ChildOf(entity),
                Transform::IDENTITY,
                Visibility::Hidden,
                NotShadowCaster,
                mask.cloned().unwrap_or_default(),
                mesh.clone(),
                MeshMaterial3d(cache[&key].clone()),
                MeshTag::with_type::<Edge>(tag.value | SOFT_EDGE | (cutoff << 16)),
            ));
        }
    }
}

// Bound the box in eye space and intersect that with the frustum of
// each player's aperture. A little slack keeps the shader in charge of
// all pixel decisions. Objects entirely behind both players cost no draw.
pub(super) fn intersects(eye_from_local: Affine3A, bounds: &Aabb, frame: &Frame) -> bool {
    let center = eye_from_local.transform_point3a(bounds.center);
    let half = eye_from_local.matrix3.abs() * bounds.half_extents;
    let near = (-center.z - half.z).max(0.0);
    for hero in frame[1..].chunks_exact(2) {
        let far = (-center.z + half.z).min(hero[1][0]);
        if near >= far {
            continue;
        }
        let [x, y, sx, sy] = hero[0];
        // Street view uses a 0.255-span feather. Include a little room
        // for the edges of a pixel at low resolution.
        let feather = 0.27 / hero[1][2];
        let spans = |c: f32, h: f32, offset: f32, radius: f32| {
            let lo = offset - radius - feather;
            let hi = offset + radius + feather;
            c + h >= (near * lo).min(far * lo) && c - h <= (near * hi).max(far * hi)
        };
        if spans(center.x, half.x, x, sx) && spans(center.y, half.y, y, sy) {
            return true;
        }
    }
    false
}


