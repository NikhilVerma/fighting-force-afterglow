//! Additional light and brushwork on the original PC contact sprites.
//! WorldItems owns allocation (00431370) and retirement (0040a2a0).
//! Use the same position and frame as 00449110 / impact_visual, including
//! pool exhaustion, paused frames, slot reuse and mid-flash checkpoint loads.

use crate::{
    game::world_items::{ItemLocation, WorldItem, WorldItems},
    presentation::FollowCamera,
    remaster_rendering::RemasterRenderingSettings,
    stage_render_binding::ordinary_projection_active,
    world_collision::FixedPoint,
};
use bevy::{asset::RenderAssetUsages, light::NotShadowCaster, mesh::PrimitiveTopology, prelude::*};

pub(crate) struct ImpactArtPlugin;

impl Plugin for ImpactArtPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            ordinary_projection_active
                .pipe(draw_impacts)
                .before(bevy::transform::TransformSystems::Propagate),
        );
    }
}

#[derive(Component)]
struct Accent(usize);

// The two source sprite families get contrasting palettes. 0x362 includes
// guarded contacts and scenery deflections, so color never implies damage.
#[derive(Clone, Copy)]
struct Palette {
    light: Color,
    edge: Vec3,
    flame: Vec3,
    core: Vec3,
}

const PALETTES: [Palette; 2] = [
    Palette {
        light: Color::srgb(1.0, 0.57, 0.22),
        edge: Vec3::new(1.5, 0.09, 0.008),
        flame: Vec3::new(4.5, 1.22, 0.055),
        core: Vec3::new(6.8, 4.6, 1.8),
    },
    Palette {
        light: Color::srgb(0.25, 0.78, 1.0),
        edge: Vec3::new(0.04, 0.26, 1.9),
        flame: Vec3::new(0.06, 1.9, 5.0),
        core: Vec3::new(2.1, 5.8, 7.4),
    },
];

// Peak on frame one. The PC item dispatcher can advance a new row once
// before it is ever presented. At 30 Hz the light dies in under 170 ms.
const POWER: [f32; 7] = [0.77, 1.0, 0.71, 0.33, 0.09, 0.0, 0.0];

struct InkFrames {
    meshes: [[Handle<Mesh>; 7]; 2],
    material: Handle<StandardMaterial>,
}

impl InkFrames {
    fn new(meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) -> Self {
        Self {
            meshes: PALETTES
                .map(|palette| std::array::from_fn(|frame| meshes.add(paint(palette, frame)))),
            material: materials.add(StandardMaterial {
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                ..default()
            }),
        }
    }
}

fn flash(item: &WorldItem) -> Option<(usize, usize, Vec3)> {
    let ItemLocation::ImpactFlash {
        frame: frame @ 0..=6,
    } = item.location
    else {
        return None;
    };
    let family = match item.model_id {
        0x361 => 0,
        0x362 => 1,
        _ => return None,
    };
    let ground = item.position.world();
    Some((
        family,
        usize::from(frame),
        Vec3::new(ground.x, FixedPoint::height_world(item.y_fixed), ground.y),
    ))
}

fn draw_impacts(
    In(ordinary): In<bool>,
    comfort: Option<Res<crate::user_settings::ImpactComfort>>,
    mut commands: Commands,
    settings: Res<RemasterRenderingSettings>,
    items: Option<Res<WorldItems>>,
    camera: Query<(&Transform, &Projection), With<FollowCamera>>,
    accents: Query<(Entity, &Accent)>,
    mut frames: Local<Option<InkFrames>>,
    mut applied_strength: Local<Option<f32>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut live = accents
        .iter()
        .map(|(entity, accent)| (accent.0, entity))
        .collect::<std::collections::HashMap<_, _>>();
    let strength = comfort.as_deref().copied().unwrap_or_default().flash_strength();
    if ordinary
        && strength > 0.0
        && settings.stylized()
        && let Some(items) = items
        && let Ok((camera, Projection::Perspective(projection))) = camera.single()
    {
        for (slot, item) in items.slots.iter().enumerate() {
            let Some((family, frame, point)) = flash(item) else {
                continue;
            };
            let delta = point - camera.translation;
            let depth = delta.dot(camera.rotation * Vec3::NEG_Z);
            if depth <= projection.near {
                continue;
            }
            // Ease forward on the viewing ray to clear the contact surface.
            // Preserve the projected anchor and cap the radius in close-ups.
            let bias = (0.17 / depth).min(0.12);
            let radius = 0.34_f32.min(0.24 * depth * (projection.fov * 0.5).tan());
            // The item heading is the original camera yaw. Vary the diagonal
            // by world anchor instead of inferring a strike vector from yaw.
            let tilt = (point.dot(Vec3::new(13.1, 5.2, 9.7))).sin() * 0.54;
            let pose = Transform {
                translation: point - delta * bias,
                rotation: camera.rotation * Quat::from_rotation_z(tilt),
                scale: Vec3::splat(radius * (1.0 - bias)),
            };
            let art = frames.get_or_insert_with(|| InkFrames::new(&mut meshes, &mut materials));
            if *applied_strength != Some(strength) {
                if let Some(mut material) = materials.get_mut(&art.material) {
                    material.base_color = Color::WHITE.with_alpha(strength);
                }
                *applied_strength = Some(strength);
            }
            let bundle = (
                Mesh3d(art.meshes[family][frame].clone()),
                MeshMaterial3d(art.material.clone()),
                pose,
                PointLight {
                    color: PALETTES[family].light,
                    intensity: 4700.0 * POWER[frame] * strength,
                    range: 1.18,
                    radius: 0.12,
                    shadow_maps_enabled: false,
                    ..default()
                },
            );
            if let Some(entity) = live.remove(&slot) {
                commands.entity(entity).insert(bundle);
            } else {
                commands.spawn((Accent(slot), NotShadowCaster, bundle));
            }
        }
    }
    for (_, entity) in live {
        commands.entity(entity).despawn();
    }
}

// Each cel is one transparent mesh. Vertex colors are linear HDR and the
// triangle order puts the ink under the luminous facets in a single draw.
#[derive(Default)]
struct Brush {
    positions: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}

impl Brush {
    fn triangle(&mut self, points: [Vec2; 3], colors: [Vec4; 3]) {
        self.positions.extend(points.map(|p| [p.x, p.y, 0.0]));
        self.colors.extend(colors.map(|c| c.to_array()));
    }

    fn shard(&mut self, tail: Vec2, tip: Vec2, width: f32, base: Vec4, hot: Vec4) {
        let axis = tip - tail;
        let shoulder = tail + axis * 0.32;
        let normal = axis.normalize_or_zero().perp() * width;
        for offset in [normal, -normal * 0.65] {
            self.triangle([tail, shoulder + offset, tip], [base, hot, base]);
        }
    }

    // A broken, tapered pressure wave leaves space around the fighters.
    fn arc(&mut self, from: f32, sweep: f32, radius: f32, width: f32, color: Vec4) {
        let edge = |i: usize| {
            let t = i as f32 / 16.0;
            let axis = Vec2::from_angle(from + sweep * t);
            let outer = axis * (radius * (0.92 + 0.08 * t));
            let inner = outer - axis * (width * 4.0 * t * (1.0 - t));
            (inner, outer)
        };
        for i in 0..16 {
            let (a, b) = edge(i);
            let (c, d) = edge(i + 1);
            self.triangle([a, b, c], [color; 3]);
            self.triangle([b, c, d], [color; 3]);
        }
    }

    fn finish(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_NORMAL,
            vec![[0., 0., 1.]; self.positions.len()],
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh
    }
}

fn paint(palette: Palette, frame: usize) -> Mesh {
    let mut brush = Brush::default();
    let flash = POWER[frame];
    let t = frame as f32 / 6.0;
    let reach = 1.0 - (1.0 - t).powi(2);
    let fade = 1.0 - t * t * 0.89;
    let ink = Vec3::new(0.004, 0.002, 0.019);
    if flash > 0.0 {
        // Soft corona behind a hard-edged, asymmetrical ignition star.
        let rim = |i: usize| Vec2::from_angle(i as f32 * std::f32::consts::TAU / 24.0) * 0.56;
        for i in 0..24 {
            brush.triangle(
                [Vec2::ZERO, rim(i), rim(i + 1)],
                [
                    palette.flame.extend(0.58 * flash),
                    palette.edge.extend(0.),
                    palette.edge.extend(0.),
                ],
            );
        }
        let span = [0.64, 1.0, 0.91, 0.67, 0.33, 0., 0.][frame];
        for (angle, length, width) in [
            (0.16, 0.93, 0.106),
            (0.86, 0.39, 0.08),
            (1.91, 0.72, 0.108),
            (2.71, 0.37, 0.11),
            (3.35, 0.61, 0.12),
            (4.08, 0.29, 0.087),
            (5.02, 0.55, 0.082),
            (5.71, 0.33, 0.12),
        ] {
            let tip = Vec2::from_angle(angle) * length * span;
            let half = width * span;
            let dark = ink.extend(flash * 0.90);
            brush.shard(-tip * 0.14, tip * 1.1, half * 1.28, dark, dark);
            brush.shard(
                -tip * 0.16,
                tip,
                half,
                palette.edge.extend(flash),
                palette.flame.extend(flash),
            );
            brush.shard(
                -tip * 0.21,
                tip * 0.76,
                half * 0.56,
                palette.flame.extend(flash),
                palette.core.extend(flash),
            );
        }
        let radius = 0.25 + reach * 0.43;
        brush.arc(-1.16, 1.91, radius, 0.051, palette.flame.extend(flash));
        brush.arc(1.88, 1.71, radius * 0.88, 0.026, palette.core.extend(flash));
    }

    // Airborne flecks peel off unevenly, then fall as the core collapses.
    for (angle, distance, size) in [
        (0.38, 1.04, 0.036),
        (0.57, 0.77, 0.027),
        (1.32, 0.91, 0.039),
        (2.18, 1.03, 0.03),
        (2.82, 0.95, 0.043),
        (3.6, 0.82, 0.046),
        (4.66, 0.67, 0.029),
        (5.51, 0.91, 0.037),
        (6.11, 0.79, 0.026),
    ] {
        let axis = Vec2::from_angle(angle);
        let tip = axis * distance * (0.3 + reach * 0.7) - Vec2::Y * (t * t * 0.18);
        let tail = tip - axis * size * (2.4 + 5.5 * flash);
        let width = size * (0.42 + 0.58 * fade);
        let dark = ink.extend(fade * 0.92);
        brush.shard(tail, tip + axis * size, width * 1.42, dark, dark);
        brush.shard(
            tail,
            tip,
            width,
            palette.edge.extend(fade),
            palette.core.extend(fade),
        );
    }
    brush.finish()
}


