//! Optional render-only smoothing between decoded character poses.
//!
//! The fixed-tick `SimulationPose` and all contact points remain authoritative.
//! Only the already generated Bevy mesh positions are blended here.

use super::{CharacterAssets, CharacterId, CharacterVisual, RenderedSkeleton};
use crate::{game::Fighter, remaster_rendering::RemasterRenderingSettings};
use bevy::{ecs::change_detection::Tick, mesh::VertexAttributeValues, prelude::*};
use std::{
    collections::{HashMap, HashSet},
    time::Instant,
};

#[derive(Resource)]
pub(super) struct AnimationSmoothing {
    pub(super) duration_seconds: f32,
    profile: bool,
}

impl AnimationSmoothing {
    pub(super) fn startup(world: &World) -> Option<Self> {
        // The menu overwrites this with the saved slider. Direct Afterglow
        // launches (including films) used to miss the menu's default entirely.
        let duration_ms = std::env::var("FF_MODERN_ANIMATION_MS")
            .ok()
            .and_then(|ms| ms.parse::<u32>().ok())
            .or_else(|| {
                world
                    .get_resource::<RemasterRenderingSettings>()?
                    .stylized()
                    .then(|| crate::user_settings::Settings::default().animation_blend_ms)
            })?
            .min(150);
        Some(Self {
            duration_seconds: duration_ms as f32 / 1000.0,
            profile: std::env::var_os("FF_MODERN_ANIMATION_PROFILE").is_some(),
        })
    }
}

pub(crate) fn configure(world: &mut World, milliseconds: u32) {
    let profile = world
        .get_resource::<AnimationSmoothing>()
        .is_some_and(|s| s.profile);
    world.insert_resource(AnimationSmoothing {
        duration_seconds: milliseconds.min(150) as f32 / 1000.0,
        profile,
    });
}

/// Either component is published only when its fixed target mesh is written.
/// Ordinary NPCs use the retained skeleton. Their CharacterVisual alone can
/// keep the same idle clip for the whole encounter.
#[derive(Clone, Copy, PartialEq, Eq)]
struct PoseKey {
    revision: Tick,
    locomotion: bool,
}

impl PoseKey {
    fn new(visual: Ref<CharacterVisual>, skeleton: Option<Ref<RenderedSkeleton>>) -> Self {
        if let Some(skeleton) = skeleton {
            return Self {
                revision: skeleton.last_changed(),
                locomotion: skeleton.locomotion,
            };
        }
        Self {
            revision: visual.last_changed(),
            locomotion: locomotion(&visual.clip),
        }
    }
}

struct Blend {
    from: Vec<[f32; 3]>,
    to: Vec<[f32; 3]>,
    elapsed: f32,
}

pub(super) struct Track {
    mesh: bevy::asset::AssetId<Mesh>,
    pose: PoseKey,
    displayed: Vec<[f32; 3]>,
    blend: Option<Blend>,
}

/// The same visual blend factor is used by held items to keep them on the
/// rendered hands. Gameplay never reads this component.
#[derive(Component, Default)]
pub(crate) struct PoseBlend {
    pub(crate) active: bool,
    pub(crate) alpha: f32,
}

#[derive(Default)]
pub(super) struct WorkProfile {
    frames: u32,
    vertices: u64,
    elapsed_us: u128,
}

pub(super) fn locomotion(clip: &str) -> bool {
    ["STBY", "WALK", "RUN", "ROT"]
        .iter()
        .any(|prefix| clip.starts_with(prefix))
}

fn positions(mesh: &Mesh) -> Option<Vec<[f32; 3]>> {
    match mesh.attribute(Mesh::ATTRIBUTE_POSITION)? {
        VertexAttributeValues::Float32x3(vertices) => Some(vertices.clone()),
        _ => None,
    }
}

/// Runs after `animate_characters` has installed the exact fixed-tick target.
/// Attack, reaction, death, and grab poses snap immediately so visual feedback
/// does not lag a gameplay action. Actor transforms are never modified.
pub(super) fn smooth_characters(
    time: Res<Time>,
    settings: Res<AnimationSmoothing>,
    art: Option<Res<CharacterAssets>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fighters: Query<
        (
            Entity,
            Ref<CharacterVisual>,
            Option<Ref<RenderedSkeleton>>,
            Option<&CharacterId>,
            &Mesh3d,
            &mut PoseBlend,
        ),
        With<Fighter>,
    >,
    mut tracks: Local<HashMap<Entity, Track>>,
    mut profile: Local<WorkProfile>,
) {
    if settings.duration_seconds <= 0.0 {
        for (entity, visual, skeleton, _, handle, mut blend) in &mut fighters {
            if let Some(track) = tracks.get(&entity)
                && track.mesh == handle.0.id()
                && track.pose == PoseKey::new(visual, skeleton)
                && let Some(target) = &track.blend
                && let Some(mut mesh) = meshes.get_mut(&handle.0)
            {
                mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, target.to.clone());
                mesh.compute_flat_normals();
            }
            blend.active = false;
            blend.alpha = 1.0;
        }
        tracks.clear();
        return;
    }
    let started = settings.profile.then(Instant::now);
    let mut touched = HashSet::new();
    let mut vertices_written = 0u64;
    for (entity, visual, skeleton, actor, mesh_handle, mut pose_blend) in &mut fighters {
        touched.insert(entity);
        let pose = PoseKey::new(visual, skeleton);
        if tracks
            .get(&entity)
            .is_some_and(|track| track.mesh != mesh_handle.0.id())
        {
            tracks.remove(&entity);
        }
        let changed = tracks.get(&entity).is_none_or(|track| track.pose != pose);
        if !changed
            && tracks
                .get(&entity)
                .is_some_and(|track| track.blend.is_none())
        {
            continue;
        }
        let Some(mut mesh) = meshes.get_mut(&mesh_handle.0) else {
            tracks.remove(&entity);
            continue;
        };
        let current = changed.then(|| positions(&mesh)).flatten();
        if changed && current.is_none() {
            tracks.remove(&entity);
            continue;
        }
        let Some(track) = tracks.get_mut(&entity) else {
            pose_blend.active = false;
            pose_blend.alpha = 1.0;
            tracks.insert(
                entity,
                Track {
                    mesh: mesh_handle.0.id(),
                    pose,
                    displayed: current.expect("new track has a source mesh"),
                    blend: None,
                },
            );
            continue;
        };

        if changed {
            let current = current.expect("changed pose has a source mesh");
            let may_blend =
                track.pose.locomotion && pose.locomotion && track.displayed.len() == current.len();
            track.pose = pose;
            if !may_blend {
                track.blend = None;
                track.displayed = current;
                pose_blend.active = false;
                pose_blend.alpha = 1.0;
                continue;
            }
            track.blend = Some(Blend {
                from: track.displayed.clone(),
                to: current,
                elapsed: 0.0,
            });
        }

        let Some(blend) = track.blend.as_mut() else {
            continue;
        };
        blend.elapsed += time.delta_secs();
        let alpha = (blend.elapsed / settings.duration_seconds).clamp(0.0, 1.0);
        pose_blend.alpha = alpha;
        pose_blend.active = alpha < 1.0;
        if alpha >= 1.0 {
            track.displayed.clone_from(&blend.to);
            track.blend = None;
        } else {
            track.displayed.clear();
            track
                .displayed
                .extend(blend.from.iter().zip(&blend.to).map(|(a, b)| {
                    [
                        a[0] + (b[0] - a[0]) * alpha,
                        a[1] + (b[1] - a[1]) * alpha,
                        a[2] + (b[2] - a[2]) * alpha,
                    ]
                }));
            if let (Some(id), Some(art)) = (actor, &art) {
                art.blend_limb_rotations(*id, &blend.from, &blend.to, alpha, &mut track.displayed);
            }
        }
        vertices_written += track.displayed.len() as u64;
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, track.displayed.clone());
        mesh.compute_flat_normals();
    }
    tracks.retain(|entity, _| touched.contains(entity));
    if let Some(started) = started {
        profile.frames += 1;
        profile.vertices += vertices_written;
        profile.elapsed_us += started.elapsed().as_micros();
        if profile.frames >= 300 {
            info!(
                "modern animation smoothing: avg_cpu_us={:.1} avg_vertices={:.0}",
                profile.elapsed_us as f64 / profile.frames as f64,
                profile.vertices as f64 / profile.frames as f64,
            );
            *profile = WorkProfile::default();
        }
    }
}


