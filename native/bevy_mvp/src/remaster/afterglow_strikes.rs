//! Kinetic ink for the existing 0040ae60 trajectories, 0044b740 floor
//! impacts and timed blast sprites. Every ribbon can be rebuilt from one
//! presented tick. No game events are synthesized or consumed here.
use super::{Blast, FollowCamera, RemasterRenderingSettings, WorldEffects, point, spin};
use crate::{
    action_trails::{ActionTrail, ActionTrails, TrailStyle},
    stage_render_binding::ordinary_projection_active,
    user_settings::ImpactComfort,
};
use bevy::{
    camera::visibility::NoFrustumCulling, light::NotShadowCaster, mesh::PrimitiveTopology,
    prelude::*,
};
use std::f32::consts::TAU;

pub(super) fn install(app: &mut App) {
    app.add_systems(
        PostUpdate,
        ordinary_projection_active
            .pipe(project)
            .before(TransformSystems::Propagate),
    );
}

#[derive(Component)]
struct ImpactDrawing;

#[derive(Default)]
struct Paint {
    strokes: Option<Handle<StandardMaterial>>,
}

fn project(
    In(ordinary): In<bool>,
    mut commands: Commands,
    settings: Res<RemasterRenderingSettings>,
    effects: Option<Res<WorldEffects>>,
    actions: Option<Res<ActionTrails>>,
    comfort: Option<Res<ImpactComfort>>,
    camera: Query<&Transform, With<FollowCamera>>,
    drawing: Query<(Entity, &Mesh3d), With<ImpactDrawing>>,
    mut brushes: Local<Paint>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let opacity = comfort
        .as_deref()
        .copied()
        .unwrap_or_default()
        .flash_strength();
    let mut pen = Pen::default();
    if ordinary
        && settings.stylized()
        && settings.scene.impacts
        && opacity > 0.
        && let Some(effects) = effects
        && let Ok(camera) = camera.single()
    {
        pen.eye = camera.translation;
        pen.strength = opacity;
        if let Some(actions) = actions {
            for ribbon in actions.actors.values() {
                pen.sweep(ribbon);
            }
        }
        for (hit, displacement) in effects.impact_streaks() {
            pen.trail(
                point(hit.position),
                point(displacement),
                hit.kind,
                hit.slot,
                hit.age,
            );
        }
        for fall in effects.reaction_blasts() {
            pen.landing(point(fall.position), fall.slot, f32::from(fall.age) / 8.);
        }
        for sprite in effects.explosion_sprites() {
            if let Some(blast) = Blast::from_sprite(sprite).filter(|b| b.size >= 0.45) {
                pen.burst(blast, sprite.slot);
            }
        }
        for chip in effects.debris_sprites() {
            if chip.model_id == 0x366 && (0..14).contains(&chip.age) {
                pen.shrapnel(point(chip.position), chip.slot, f32::from(chip.age) / 14.);
            }
        }
    }
    let existing = drawing.single().ok();
    let Some(mesh) = pen.finish() else {
        if let Some((id, _)) = existing {
            commands.entity(id).despawn();
        }
        return;
    };
    if let Some((_, handle)) = existing
        && let Some(mut current) = meshes.get_mut(&handle.0)
    {
        *current = mesh;
        return;
    }
    let ink = brushes.strokes.get_or_insert_with(|| {
        materials.add(StandardMaterial {
            unlit: true,
            cull_mode: None,
            alpha_mode: AlphaMode::Blend,
            ..default()
        })
    });
    commands.spawn((
        ImpactDrawing,
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(ink.clone()),
        NoFrustumCulling,
        NotShadowCaster,
        Transform::IDENTITY,
    ));
}

#[derive(Default)]
struct Pen {
    eye: Vec3,
    strength: f32,
    points: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}

impl Pen {
    fn face(&mut self, vertices: [Vec3; 3], colors: [Vec4; 3]) {
        self.points.extend(vertices.map(|p| p.to_array()));
        self.colors.extend(colors.map(|mut c| {
            c.w *= self.strength;
            c.to_array()
        }));
    }

    fn streak(&mut self, tail: Vec3, tip: Vec3, width: f32, base: Vec4, bright: Vec4) {
        let axis = tip - tail;
        let Some(side) = axis.cross(self.eye - tip).try_normalize() else {
            return;
        };
        let peak = tip - 0.27 * axis;
        let flare = width * side;
        let clear = base.with_w(0.);
        for edge in [peak + flare, peak - flare] {
            self.face([tail, peak, edge], [clear, bright, base]);
            self.face([peak, tip, edge], [bright, bright, base]);
        }
    }

    fn sweep(&mut self, ribbon: &ActionTrail) {
        if !ribbon.active {
            return;
        }
        let edge = ribbon.world_edges();
        // Reserve amber for a held weapon. Body trails catch the cool
        // light along the outside edge of the original white ribbon.
        let (core, edge_tint) = match ribbon.style {
            TrailStyle::HeldWeapon => (Vec3::new(4., 2.48, 0.82), Vec3::new(2., 0.28, 0.02)),
            _ => (Vec3::new(1.8, 3.4, 4.7), Vec3::new(0.06, 0.48, 1.2)),
        };
        for (index, pair) in edge.windows(2).enumerate() {
            let [[a, inner_a], [b, inner_b]] = [pair[0], pair[1]];
            // The first source tick fills all nine samples with one pair.
            // Do not invent motion when a sample hasn't moved.
            if a.distance_squared(b) < 1e-8 {
                continue;
            }
            let ink = |outer: Vec3, inner: Vec3, t: f32| {
                let width = 0.04 + 0.19 * t;
                let fade = (t * (1.3 - 0.61 * t)).max(0.);
                let rim = outer.lerp(inner, width);
                let soft = edge_tint.extend(0.);
                let hot = core.extend(0.87 * fade);
                let tint = edge_tint.extend(0.64 * fade);
                [
                    (outer.lerp(inner, -width), soft),
                    (outer, hot),
                    (rim, tint),
                    (inner, soft),
                ]
            };
            let near = ink(a, inner_a, index as f32 / 8.);
            let far = ink(b, inner_b, (index + 1) as f32 / 8.);
            for (tail, head) in near.windows(2).zip(far.windows(2)) {
                let (p, c) = tail[0];
                let (q, d) = tail[1];
                let (r, e) = head[0];
                let (s, f) = head[1];
                self.face([p, q, r], [c, d, e]);
                self.face([q, s, r], [d, f, e]);
            }
        }
    }

    fn trail(&mut self, end: Vec3, step: Vec3, kind: i32, slot: usize, ticks: i16) {
        if !(1..=19).contains(&ticks) {
            return;
        }
        let age = f32::from(ticks);
        let direction = step.normalize_or_zero();
        let weight = (1. - age / 20.).powi(2);
        let edge = (spin(slot).cos() * 0.27 + 0.87) * weight;
        let early = (1. - age / 8.).max(0.);
        let metal = matches!(kind, 6 | 7);
        let (shade, hot) = if metal {
            (Vec3::new(2.8, 0.36, 0.015), Vec3::new(6.1, 3.34, 0.64))
        } else {
            (Vec3::new(0.19, 0.005, 0.016), Vec3::new(1.62, 0.023, 0.012))
        };
        let width = if metal { 0.014 } else { 0.018 };
        // Follow the actual tangent of each moving point. Never use the
        // impact sprite heading, which is the camera yaw on several paths.
        let length = (step.length() * age.min(3.4)).min(0.19) * weight;
        self.streak(
            end - direction * length,
            end,
            width * edge,
            shade.extend(0.43 * weight),
            hot.extend(0.96 * weight),
        );
        if early > 0. && (metal || slot % 3 == 0) {
            // The moving point provides the tangent. Back the leading
            // glint with a shorter dark wedge so it reads against the sky.
            let head = end + direction * (0.17 + 0.24 * edge) * early;
            let ink = Vec3::new(0.039, 0.004, 0.053);
            self.streak(
                end - 0.07 * direction,
                head + 0.028 * direction,
                0.030 * edge,
                ink.extend(0.07 * early),
                ink.extend(0.83 * early),
            );
            let color = if metal {
                Vec3::new(8., 5.6, 2.8)
            } else {
                Vec3::new(6.2, 2.35, 0.81)
            };
            self.streak(
                end - 0.03 * direction,
                head,
                0.020 * edge,
                hot.extend(0.08 * early),
                color.extend(0.98 * early),
            );
        }
    }

    fn landing(&mut self, at: Vec3, seed: usize, t: f32) {
        if !(0.0..1.).contains(&t) {
            return;
        }
        let center = at + Vec3::Y * 0.025;
        let radius = 0.21 + 0.85 * t.sqrt();
        for i in 0..36 {
            if i % 6 == 0 {
                continue;
            }
            let angle = spin(seed) + (i as f32) * TAU / 36.;
            let dir = |angle: f32| Vec3::new(angle.cos(), 0., angle.sin());
            let a = dir(angle);
            let b = dir(angle + TAU / 36.);
            let start = center + radius * a;
            let end = center + radius * b;
            let w = 0.07 * (1. - t);
            let bright = Vec4::new(1.52, 1.34, 1.11, 0.57 * (1. - t));
            let dark = Vec4::new(0.23, 0.15, 0.11, 0.);
            self.face([start, end, start - a * w], [bright, bright, dark]);
            self.face([end, end - b * w, start - a * w], [bright, dark, dark]);
            let height = 0.19 * (1. - t) * (1. + angle.sin() * 0.59);
            self.face(
                [start, end, end + height * Vec3::Y],
                [bright * 0.5, bright * 0.6, dark],
            );
        }
    }

    fn shrapnel(&mut self, center: Vec3, slot: usize, age: f32) {
        let angle = spin(slot);
        let launch = Vec3::new(angle.cos(), 1.2 + angle.sin() * 0.52, angle.sin());
        let phase = age + 0.027;
        let at = center + launch * phase * 0.52 - Vec3::Y * 0.86 * phase * phase;
        if at.y < 0. {
            return;
        }
        let tip = (launch - Vec3::Y * (3.31 * phase)).normalize_or_zero();
        let w = 0.025 * (1. - age);
        let turn = Quat::from_euler(EulerRot::XYZ, angle + phase * 6., angle * 0.62, phase * 10.);
        let x = turn * Vec3::X * w * 1.6;
        let y = turn * Vec3::Y * w;
        let rim = if slot % 3 == 0 {
            Vec4::new(3.2, 1.5, 0.34, 0.91)
        } else {
            Vec4::new(0.88, 1.46, 2.09, 0.92)
        };
        let ink = Vec4::new(0.045, 0.073, 0.14, 0.87);
        self.face([at + x, at + y, at - x], [rim, ink, ink]);
        self.face([at + x, at - y, at - x], [ink, rim * 0.75, rim]);
        self.streak(
            at - tip * 0.115,
            at,
            w * 0.35,
            ink.with_w(0.),
            rim.with_w(0.7 * (1. - age)),
        );
    }

    fn burst(&mut self, blast: Blast, seed: usize) {
        let t = blast.phase;
        if !(0.0..0.91).contains(&t) {
            return;
        }
        let drift = 0.09 + t;
        for i in 0..19 {
            let a = spin(seed + i);
            let b = (a * 6.18).sin();
            let velocity = Vec3::new(a.cos(), 0.6 + 0.96 * b, a.sin()) * (1.8 + 0.64 * b);
            let offset =
                |s: f32| blast.center + blast.size * (s * velocity - Vec3::Y * (2.24 * s * s));
            let tip = offset(drift);
            if tip.y <= 0. {
                continue;
            }
            let tail = offset(drift - 0.095);
            let alpha = (1. - t).powi(2);
            self.streak(
                tail,
                tip,
                0.021 * blast.size * alpha,
                Vec4::new(3.52, 0.25, 0.018, 0.37 * alpha),
                Vec4::new(8., 5.74, 1.46, alpha),
            );
        }
    }

    fn finish(self) -> Option<Mesh> {
        if self.points.is_empty() {
            return None;
        }
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, default());
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_NORMAL,
            vec![[0., 1., 0.]; self.points.len()],
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.points);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        Some(mesh)
    }
}


