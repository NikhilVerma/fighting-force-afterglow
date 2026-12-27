//! A projected window through scenery, shared by every city draw.
//! The game still owns the camera, collision, visibility flags and input yaw.
//! Project the actual posed mesh so crouching, jumps and both players work
//! without consulting stage coordinates or the enemy roster.
#[path = "afterglow_fade.rs"]
mod fade;
pub(super) use fade::prepare;

use crate::{
    character_visual::CharacterVisual, game::Player, presentation::FollowCamera,
    remaster_rendering::RemasterRenderingSettings,
    stage_render_binding::ordinary_projection_active,
};
use bevy::{
    camera::visibility::VisibilitySystems, math::Affine3A, mesh::VertexAttributeValues, prelude::*,
    render::storage::ShaderBuffer,
};

#[derive(Resource)]
pub(super) struct StreetView(pub(super) Handle<ShaderBuffer>);

// One header followed by two (angular bounds, depth limits) pairs. The
// fixed-size buffer is updated in place and shared across material atlases.
type Frame = [[f32; 4]; 5];

// A path attribute in src/bin/remaster.rs places these files under
// "bin/../remaster". Bevy preserves that ".." in WESL module identifiers.
// Give this shared import an explicit name and keep it alive with the app.
#[derive(Resource)]
struct SightLibrary {
    _module: Handle<Shader>,
}

const MODULE_PATH: &str = "embedded://remaster/remaster/street_view.wesl";

pub(super) fn install(app: &mut App) {
    let module = Shader::from_wesl(include_str!("street_view.wesl"), MODULE_PATH);
    let shader = app.world_mut().resource_mut::<Assets<Shader>>().add(module);
    app.insert_resource(SightLibrary { _module: shader });
    let buffer = app
        .world_mut()
        .resource_mut::<Assets<ShaderBuffer>>()
        .add(ShaderBuffer::from(Frame::default().to_vec()));
    app.insert_resource(StreetView(buffer)).add_systems(
        PostUpdate,
        ordinary_projection_active
            .pipe(update)
            .after(TransformSystems::Propagate)
            .before(VisibilitySystems::VisibilityPropagate),
    );
}

fn aperture(eye_from_local: Affine3A, positions: &[[f32; 3]]) -> Option<[[f32; 4]; 2]> {
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    for &p in positions {
        let p = eye_from_local.transform_point3(p.into());
        let depth = -p.z;
        if depth <= 0.01 || !p.is_finite() {
            continue;
        }
        // xy / distance is independent of lens, aspect and temporal jitter.
        let q = Vec3::new(p.x / depth, p.y / depth, depth);
        lo = lo.min(q);
        hi = hi.max(q);
    }
    let extent = hi - lo;
    if !extent.is_finite() || extent.y < 0.001 || extent.x < 0.001 {
        return None;
    }
    let mid = (lo + hi) * 0.5;
    // Keep a slim clear border around the pose and let the cutaway
    // follow a fall or a jump. Use the longest side for a uniform feather.
    let span = extent.x.max(extent.y);
    let half = extent.truncate() * 0.5 + Vec2::splat(0.048 * span);
    let radius = half.min_element() * 0.80;
    Some([
        [mid.x, mid.y, half.x, half.y],
        [
            mid.z,
            (mid.z - lo.z).max(0.04).recip(),
            span.recip(),
            radius,
        ],
    ])
}

fn update(
    In(ordinary): In<bool>,
    settings: Res<RemasterRenderingSettings>,
    time: Res<Time>,
    resource: Res<StreetView>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    meshes: Res<Assets<Mesh>>,
    cameras: Query<(&Camera, &GlobalTransform), With<FollowCamera>>,
    heroes: Query<(&Visibility, &GlobalTransform, &Mesh3d), (With<Player>, With<CharacterVisual>)>,
    mut edges: Query<
        (
            &GlobalTransform,
            Option<&bevy::camera::primitives::Aabb>,
            &mut Visibility,
        ),
        (With<fade::Edge>, Without<Player>),
    >,
    mut previous: Local<Frame>,
) {
    let mut data = Frame::default();
    let mut eye = Affine3A::IDENTITY;
    if ordinary && settings.stylized() {
        if settings.scene.ambience {
            data[0][0] = time.elapsed_secs();
            data[0][1] = 1.;
        }
        if settings.scene.clear_view
            && let Some((_, camera)) = cameras.iter().find(|(c, _)| c.is_active)
        {
            eye = camera.affine().inverse();
            let mut slots = data[1..].chunks_exact_mut(2);
            for (visible, transform, mesh) in &heroes {
                if *visible == Visibility::Hidden {
                    continue;
                }
                let Some(VertexAttributeValues::Float32x3(vertices)) = meshes
                    .get(&mesh.0)
                    .and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION))
                else {
                    continue;
                };
                if let Some(bounds) = aperture(eye * transform.affine(), vertices) {
                    let Some(slot) = slots.next() else {
                        break;
                    };
                    slot.copy_from_slice(&bounds);
                }
            }
        }
    }
    for (pose, bounds, mut visible) in &mut edges {
        let in_frame = data[2][0] > 0.
            && bounds.is_none_or(|b| fade::intersects(eye * pose.affine(), b, &data));
        visible.set_if_neq(if in_frame {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    if *previous != data
        && let Some(mut buffer) = buffers.get_mut(&resource.0)
    {
        buffer
            .cast_slice_mut::<[f32; 4]>()
            .expect("StreetView buffer must retain its layout")
            .copy_from_slice(&data);
        *previous = data;
    }
}


