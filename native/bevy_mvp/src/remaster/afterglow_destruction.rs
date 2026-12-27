//! Flecks, hot metal and a flash of light around the original PC effects.
//! A frame depends only on the live source record, so pause, a restored
//! checkpoint and an interrupted explosion don't need a second clock.
use super::{FollowCamera, Plumes, RemasterRenderingSettings};
use crate::{
    game::world_effects::{ExplosionSpriteView, WorldEffects},
    stage_render_binding::ordinary_projection_active,
    world_collision::FixedPoint,
};
use bevy::{asset::RenderAssetUsages, light::NotShadowCaster, mesh::PrimitiveTopology, prelude::*};
use fighting_force_pc_core::pc_effect_registry::{self, EffectUpdate};
use std::collections::HashMap;

#[path = "afterglow_strikes.rs"]
mod strikes;
pub(super) struct DestructionPlugin;
impl Plugin for DestructionPlugin {
    fn build(&self, app: &mut App) {
        strikes::install(app);
        app.add_systems(
            PostUpdate,
            ordinary_projection_active
                .pipe(draw)
                .before(TransformSystems::Propagate),
        );
    }
}

#[derive(Component, Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Accent {
    Chip(usize),
    Splinters(usize),
    Blast(usize),
    Billow(usize, u8),
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Cel {
    Chip,
    Splinters(u8),
    Fire(u8),
}

#[derive(Default)]
struct Cache {
    meshes: HashMap<Cel, Handle<Mesh>>,
    material: Option<Handle<StandardMaterial>>,
}

impl Cache {
    fn mesh(&mut self, cel: Cel, meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
        self.meshes
            .entry(cel)
            .or_insert_with(|| meshes.add(paint(cel)))
            .clone()
    }
}

fn point([x, y, z]: [i32; 3]) -> Vec3 {
    let p = FixedPoint { x, z }.world();
    Vec3::new(p.x, FixedPoint::height_world(y), p.y)
}

struct Blast {
    center: Vec3,
    phase: f32,
    size: f32,
}

impl Blast {
    fn from_sprite(source: ExplosionSpriteView) -> Option<Self> {
        let EffectUpdate::Timed { last_visible_age } =
            pc_effect_registry::update(source.model_id).ok()??
        else {
            return None;
        };
        let style = pc_effect_registry::explosion_style(source.model_id, source.age).ok()?;
        // In 004459e0 the 37F wall callback deliberately draws a zero-area
        // quad. It must never acquire light or debris here.
        if style.size == 0 || !(0..=last_visible_age).contains(&source.age) {
            return None;
        }
        Some(Self {
            center: point(source.position),
            phase: f32::from(source.age) / f32::from(last_visible_age),
            size: (f32::from(style.size) / 2048.).powf(0.75),
        })
    }

    fn light(&self) -> Option<PointLight> {
        // 0040d960 can produce many tiny ground pops together. They get
        // sparks but do not each install a light on the neighbouring faces.
        if self.size < 0.5 {
            return None;
        }
        let pulse = (0.45 + 7. * self.phase).min(1.) * (1. - self.phase).powi(3);
        Some(PointLight {
            color: Color::srgb(1., 0.53 + 0.27 * pulse, 0.15 + 0.24 * pulse),
            intensity: 58_000. * self.size.powi(2) * pulse,
            range: 3.6 * self.size,
            radius: 0.42 * self.size,
            shadow_maps_enabled: false,
            ..default()
        })
    }
}

// Stable slot-based spin, independent of both the camera and the game's RNG.
fn spin(slot: usize) -> f32 {
    slot as f32 * 2.399963
}

fn draw(
    In(ordinary): In<bool>,
    mut commands: Commands,
    settings: Res<RemasterRenderingSettings>,
    effects: Option<Res<WorldEffects>>,
    plumes: Option<Res<Plumes>>,
    camera: Query<&Transform, With<FollowCamera>>,
    accents: Query<(Entity, &Accent, Has<PointLight>)>,
    mut cache: Local<Cache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut live = accents
        .iter()
        .map(|(id, key, lit)| (*key, (id, lit)))
        .collect::<HashMap<_, _>>();
    if ordinary
        && settings.stylized()
        && let Some(effects) = effects
        && let Ok(camera) = camera.single()
    {
        let mut show = |key: Accent,
                        mesh: Handle<Mesh>,
                        material: Handle<StandardMaterial>,
                        pose: Transform,
                        light: Option<PointLight>| {
            let bundle = (Mesh3d(mesh), MeshMaterial3d(material), pose);
            let mut entity = if let Some((id, lit)) = live.remove(&key) {
                let mut entity = commands.entity(id);
                if lit && light.is_none() {
                    entity.remove::<PointLight>();
                }
                entity.insert(bundle);
                entity
            } else {
                commands.spawn((key, NotShadowCaster, bundle))
            };
            if let Some(light) = light {
                entity.insert(light);
            }
        };
        let material = cache
            .material
            .get_or_insert_with(|| {
                materials.add(StandardMaterial {
                    unlit: true,
                    alpha_mode: AlphaMode::Blend,
                    cull_mode: None,
                    ..default()
                })
            })
            .clone();

        // 0040eeb0 / 0040ae60 provide the actual trajectories on impact.
        // Keep the tiny chip centred on its moving source point.
        for scrap in effects.impact_points().into_iter().filter(|s| s.kind == 6) {
            let age = f32::from(scrap.age);
            let size = (1. - age / 21.).clamp(0., 1.);
            if size > 0. {
                let pose = Transform::from_translation(point(scrap.position))
                    .with_rotation(Quat::from_euler(
                        EulerRot::YXZ,
                        spin(scrap.slot),
                        age * 0.64,
                        age * 0.33,
                    ))
                    .with_scale(Vec3::splat(size));
                show(
                    Accent::Chip(scrap.slot),
                    cache.mesh(Cel::Chip, &mut meshes),
                    material.clone(),
                    pose,
                    None,
                );
            }
        }

        // 0043ceb0 scatters forty 366s on the first body transition.
        // 0040be60 uses the same family where a falling gate strikes.
        for cloud in effects
            .debris_sprites()
            .into_iter()
            .filter(|s| s.model_id == 0x366 && (0..14).contains(&s.age))
        {
            let pose = Transform::from_translation(point(cloud.position))
                .with_rotation(Quat::from_rotation_y(spin(cloud.slot)));
            let cel = Cel::Splinters(cloud.age as u8);
            show(
                Accent::Splinters(cloud.slot),
                cache.mesh(cel, &mut meshes),
                material.clone(),
                pose,
                None,
            );
        }

        for source in effects.explosion_sprites() {
            let Some(blast) = Blast::from_sprite(source) else {
                continue;
            };
            let phase = blast.phase;
            let pose = Transform::from_translation(blast.center)
                .with_rotation(Quat::from_rotation_y(spin(source.slot)))
                .with_scale(Vec3::splat(blast.size));
            let cel = Cel::Fire((phase * 35.).round() as u8);
            show(
                Accent::Blast(source.slot),
                cache.mesh(cel, &mut meshes),
                material.clone(),
                pose,
                blast.light(),
            );
            if blast.size < 0.5 {
                continue;
            }
            let Some(bank) = &plumes else { continue };
            for n in 0..4 {
                let turn = spin(source.slot + n);
                let radius = 0.18 + 0.65 * (1. - (1. - phase).powi(2));
                let height = 0.12 + phase * (0.68 + 0.44 * turn.cos());
                let offset = Vec3::new(turn.cos() * radius, height, turn.sin() * radius);
                let puff = bank.blast(phase);
                let pose = Transform::from_translation(blast.center + offset * blast.size)
                    .with_rotation(camera.rotation * Quat::from_rotation_z(turn + phase * 0.51))
                    .with_scale(Vec3::splat(blast.size * (0.43 + phase * 1.18)));
                show(
                    Accent::Billow(source.slot, n as u8),
                    puff.mesh.clone(),
                    puff.material.clone(),
                    pose,
                    None,
                );
            }
        }
    }
    for (_, (id, _)) in live {
        commands.entity(id).despawn();
    }
}

#[derive(Default)]
struct Shards {
    vertices: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}

impl Shards {
    fn face(&mut self, points: [Vec3; 3], colors: [Vec4; 3]) {
        self.vertices.extend(points.map(|p| p.to_array()));
        self.colors.extend(colors.map(|c| c.to_array()));
    }

    // Asymmetric facets stay visible from either side of the debris fan.
    fn splinter(&mut self, center: Vec3, tilt: Quat, radius: f32, shade: Vec4, glint: Vec4) {
        let tip = center + tilt * Vec3::Y * radius;
        let tail = center - tilt * Vec3::Y * radius * 0.74;
        let a = center + tilt * Vec3::X * radius * 0.56;
        let b = center + tilt * Vec3::Z * radius * 0.38;
        let c = center - tilt * Vec3::X * radius * 0.31;
        self.face([tail, tip, a], [shade, glint, shade]);
        self.face([tip, tail, b], [glint, shade, glint]);
        self.face([c, tip, tail], [shade, glint, shade]);
    }

    fn blaze(&mut self, phase: f32) {
        let sky = Vec3::Y;
        let alpha = (1. - phase.powi(2)).max(0.);
        let hot = Vec4::new(4.8, 2.13, 0.39, alpha);
        let flame = Vec4::new(2.6, 0.32, 0.048, alpha * 0.77);
        let soot = Vec4::new(0.08, 0.024, 0.014, alpha * 0.64);
        for i in 0..28 {
            let angle = spin(i);
            let axis = Vec3::new(angle.cos(), 0., angle.sin());
            let side = sky.cross(axis);
            let scatter = (angle * 5.7).cos() * 0.5 + 0.5;
            let speed = 0.49 + scatter * 1.28;
            let loft = 0.31 + 0.28 * (angle * 1.7).sin();
            let path = |t: f32| {
                axis * speed * (0.14 + 1. - (1. - t).powi(3))
                    + sky * (0.09 + 4. * loft * t * (1. - t))
            };
            let tip = path(phase);
            let tail = path((phase - 0.078).max(0.));
            let width = (0.008 + 0.019 * scatter) * alpha;
            let shoulder = tail.lerp(tip, 0.72);
            let fade = Vec4::new(1.8, 0.10, 0.02, 0.);
            for normal in [side, sky] {
                self.face([tail, shoulder + normal * width, tip], [fade, flame, hot]);
                self.face([tail, shoulder - normal * width, tip], [fade, hot, hot]);
            }
            if i % 3 == 0 {
                let tilt = Quat::from_rotation_y(angle) * Quat::from_rotation_x(phase * 10.);
                self.splinter(tip, tilt, (0.024 + 0.024 * scatter) * alpha, soot, flame);
            }
        }
    }

    fn finish(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_NORMAL,
            vec![[0., 0., 1.]; self.vertices.len()],
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.vertices);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh
    }
}

fn paint(cel: Cel) -> Mesh {
    let mut art = Shards::default();
    match cel {
        Cel::Chip => art.splinter(
            Vec3::ZERO,
            Quat::IDENTITY,
            0.046,
            Vec4::new(0.50, 0.056, 0.013, 0.72),
            Vec4::new(5.8, 2.8, 0.48, 1.),
        ),
        Cel::Splinters(age) => {
            let t = f32::from(age) / 14.;
            let alpha = 1. - t * t;
            let rise = 0.015 + t * (1. - t) * 0.56 - 0.14 * t * t;
            let tilt = Quat::from_rotation_x(9. * t) * Quat::from_rotation_z(4. * t);
            let center = Vec3::new(0.22 * t, rise, 0.41 * t);
            art.splinter(
                center,
                tilt,
                0.043 * alpha,
                Vec4::new(0.02, 0.055, 0.10, alpha),
                Vec4::new(0.75, 1.34, 1.98, alpha),
            );
            art.splinter(
                Vec3::new(-0.27 * t, rise * 0.7, 0.22 * t),
                tilt.conjugate(),
                0.028 * alpha,
                Vec4::new(0.39, 0.12, 0.04, alpha),
                Vec4::new(2.31, 1.56, 0.51, alpha),
            );
        }
        Cel::Fire(age) => art.blaze(f32::from(age) / 35.),
    }
    art.finish()
}


