//! Trees and hedges for the source MOD placements. The 00443990 model
//! transform and the 00409600 HQ visibility decision stay on the parent.
use crate::{
    remaster_rendering::RemasterRenderingSettings, stage_render_binding::ordinary_projection_active,
};
use bevy::{
    asset::AssetId,
    camera::visibility::{RenderLayers, VisibilitySystems},
    mesh::{PrimitiveTopology, VertexAttributeValues},
    prelude::*,
};
use std::f32::consts::TAU;

pub(super) struct FoliageArtPlugin;

#[derive(Component)]
struct Wind {
    pivot: Vec3,
    phase: f32,
    tree: bool,
}

fn wind(
    time: Res<Time>,
    settings: Res<RemasterRenderingSettings>,
    mut plants: Query<(&Wind, &mut Transform)>,
) {
    for (plant, mut pose) in &mut plants {
        let t = time.elapsed_secs();
        let gust = (1.26 * t + plant.phase).sin() + 0.31 * (3.2 * t + plant.phase * 0.8).cos();
        let amplitude = if plant.tree { 0.022 } else { 0.011 };
        // The HQ hedge is one long mesh. Pitch along its length instead
        // of rotating an entire row of bushes up out of the planter.
        let rotation = if settings.scene.ambience {
            let roll = if plant.tree {
                0.013 * (1.82 * t + plant.phase).sin()
            } else {
                0.
            };
            Quat::from_rotation_x(gust * amplitude) * Quat::from_rotation_z(roll)
        } else {
            Quat::IDENTITY
        };
        pose.rotation = rotation;
        pose.translation = plant.pivot - rotation * plant.pivot;
    }
}

#[derive(Component)]
pub(crate) struct Planting(pub &'static str);

#[derive(Component)]
struct Canopy {
    source: AssetId<Mesh>,
    child: Entity,
    layers: Option<RenderLayers>,
}

impl Plugin for FoliageArtPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            ordinary_projection_active
                .pipe(plant)
                .before(wind)
                .before(crate::remaster_rendering::SurfacePass::Project)
                .before(TransformSystems::Propagate)
                .before(VisibilitySystems::VisibilityPropagate),
        )
        .add_systems(PostUpdate, wind.before(TransformSystems::Propagate));
    }
}

fn foliage_material(images: Option<&mut Assets<Image>>) -> StandardMaterial {
    let mut material = StandardMaterial {
        cull_mode: None,
        reflectance: 0.34,
        perceptual_roughness: 0.76,
        ..default()
    };
    let Some(images) = images else {
        return material;
    };
    // A small shared folded leaf mask. Geometry and vertex pigment vary by
    // plant, while highlights and shadows respond to the room's actual light.
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let mut make = |normal: bool| {
        let mut bytes = Vec::new();
        for y in 0..16 {
            for x in 0..16 {
                let s = (x as f32 - 7.5) / 7.5;
                let rib = (s * 4.5 - y as f32 * 1.6).sin();
                let pixel = if normal {
                    [(128. + s * 18.) as u8, (128. + rib * 4.) as u8]
                } else {
                    [255, (201. + s.abs() * 32. + rib * 10.) as u8]
                };
                bytes.extend_from_slice(&pixel);
            }
        }
        let mut map = Image::new(
            Extent3d {
                width: 16,
                height: 16,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            bytes,
            TextureFormat::Rg8Unorm,
            default(),
        );
        map.sampler = bevy::image::ImageSampler::linear();
        images.add(map)
    };
    material.normal_map_texture = Some(make(true));
    material.metallic_roughness_texture = Some(make(false));
    material
}

fn plant(
    In(ordinary): In<bool>,
    mut commands: Commands,
    settings: Res<RemasterRenderingSettings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut paint: Local<Option<Handle<StandardMaterial>>>,
    mut images: Option<ResMut<Assets<Image>>>,
    rows: Query<(
        Entity,
        &Planting,
        &Mesh3d,
        &Transform,
        Option<&RenderLayers>,
        Option<&Canopy>,
    )>,
) {
    let active = ordinary && settings.stylized();
    if !active {
        *paint = None;
    }
    for (entity, record, mesh, pose, layers, installed) in &rows {
        if active && installed.is_some_and(|old| old.source == mesh.0.id()) {
            continue;
        }
        let mut original = layers.cloned();
        if let Some(old) = installed {
            commands.entity(old.child).try_despawn();
            original = old.layers.clone();
            let mut owner = commands.entity(entity);
            owner.remove::<(Canopy, RenderLayers)>();
            if let Some(mask) = &original {
                owner.insert(mask.clone());
            }
        }
        if !active {
            continue;
        }
        let Some(source) = meshes.get(&mesh.0) else {
            continue;
        };
        let Some(grove) = grow(source, record.0, pose) else {
            continue;
        };
        let paint =
            paint.get_or_insert_with(|| materials.add(foliage_material(images.as_deref_mut())));
        let child = commands
            .spawn((
                ChildOf(entity),
                Transform::IDENTITY,
                Visibility::Inherited,
                original.clone().unwrap_or_default(),
                super::SetPiece::scenery(),
                Wind {
                    pivot: placements(source, record.0)
                        .and_then(|g| g.first().map(|v| v.foot))
                        .unwrap_or(Vec3::ZERO),
                    phase: pose.translation.dot(Vec3::new(0.37, 0.03, 1.8)),
                    tree: record.0.starts_with("TREE"),
                },
                Mesh3d(meshes.add(grove)),
                MeshMaterial3d(paint.clone()),
            ))
            .id();
        commands.entity(entity).insert((
            RenderLayers::none(),
            Canopy {
                source: mesh.0.id(),
                child,
                layers: original,
            },
        ));
    }
}

#[derive(Clone, Copy)]
struct Plant {
    foot: Vec3,
    radius: Vec2,
    height: f32,
}

// The HQ hedge shares vertices between neighboring cards. Only the centers
// have stems extending in all four directions. A tiered TREE shares its
// center at several heights, while TREE2 is a single upright rectangle.
fn placements(source: &Mesh, record: &str) -> Option<Vec<Plant>> {
    if source.indices().is_some() || source.primitive_topology() != PrimitiveTopology::TriangleList
    {
        return None;
    }
    let VertexAttributeValues::Float32x3(points) = source.attribute(Mesh::ATTRIBUTE_POSITION)?
    else {
        return None;
    };
    let mut columns = Vec::<(Vec2, f32, f32)>::new();
    for tri in points.chunks_exact(3) {
        // Leave a replacement 3D model alone.
        if !tri.iter().all(|p| p[0] == tri[0][0]) && !tri.iter().all(|p| p[2] == tri[0][2]) {
            return None;
        }
        for &[x, y, z] in tri {
            let p = Vec2::new(x, z);
            if !p.is_finite() || !y.is_finite() {
                return None;
            }
            if let Some((_, bottom, top)) = columns.iter_mut().find(|c| c.0 == p) {
                *bottom = bottom.min(y);
                *top = top.max(y);
            } else {
                columns.push((p, y, y));
            }
        }
    }
    if let [(a, lo, hi), (b, _, _)] = columns.as_slice()
        && matches!(record, "TREE2.MOD" | "TREE.MOD")
        && hi > lo
    {
        let center = (*a + *b) * 0.5;
        return Some(vec![Plant {
            foot: Vec3::new(center.x, *lo, center.y),
            radius: Vec2::splat(a.distance(*b) * 0.5),
            height: hi - lo,
        }]);
    }
    let mut result = Vec::new();
    for &(center, bottom, top) in &columns {
        let mut reach = [f32::INFINITY; 4];
        for &(other, _, _) in &columns {
            let d = other - center;
            let side = match (d.x, d.y) {
                (x, 0.) if x < 0. => 0,
                (x, 0.) if x > 0. => 1,
                (0., z) if z < 0. => 2,
                (0., z) if z > 0. => 3,
                _ => continue,
            };
            reach[side] = reach[side].min(d.length());
        }
        if reach.iter().all(|r| r.is_finite()) && top > bottom {
            result.push(Plant {
                foot: Vec3::new(center.x, bottom, center.y),
                radius: Vec2::new(reach[0] + reach[1], reach[2] + reach[3]) * 0.5,
                height: top - bottom,
            });
        }
    }
    (!result.is_empty()).then_some(result)
}

// Stable variation at each original planting, independent of game RNG.
struct Seed(u32);
impl Seed {
    fn at(p: Vec3) -> Self {
        Self(p.x.to_bits().rotate_left(13) ^ p.z.to_bits().rotate_right(9) ^ 0xe5ad760b)
    }
    fn between(&mut self, low: f32, high: f32) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        low + (high - low) * ((self.0 >> 8) as f32 / 16777216.)
    }
}

#[derive(Default)]
struct Geometry {
    positions: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}

impl Geometry {
    fn triangle(&mut self, points: [Vec3; 3], rgb: Vec3, light: [f32; 3]) {
        self.positions.extend(points.map(|p| p.to_array()));
        self.colors
            .extend(light.map(|k| (rgb * k).extend(1.).to_array()));
    }

    fn finish(self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, default());
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_UV_0,
            [[0.03, 0.03], [0.97, 0.03], [0.5, 0.97]].repeat(self.positions.len() / 3),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.compute_flat_normals();
        mesh
    }
}

fn radial(a: f32) -> Vec3 {
    Vec3::new(a.cos(), 0., a.sin())
}

fn grow(mesh: &Mesh, record: &str, transform: &Transform) -> Option<Mesh> {
    let tree = match record {
        "TREE.MOD" | "TREE2.MOD" => true,
        "BUSH.MOD" | "STG1BUSH.MOD" => false,
        _ => return None,
    };
    let sun = transform.rotation.inverse() * (super::sun_rotation() * Vec3::Z);
    let mut out = Geometry::default();
    for plant in placements(mesh, record)? {
        let mut seed = Seed::at(transform.transform_point(plant.foot));
        let trunk = if tree { seed.between(0.29, 0.37) } else { 0. };
        let foot = plant.foot + Vec3::Y * plant.height * trunk;
        let size = Vec3::new(plant.radius.x, plant.height * (1. - trunk), plant.radius.y);
        let tilt = radial(seed.between(0., TAU)) * size * seed.between(0.035, 0.10);
        let crown = Crown {
            foot: foot + tilt,
            size,
            sun,
        };
        if tree {
            let fork = plant.foot.lerp(foot, 0.78) + tilt * 0.4;
            let r = plant.height * 0.033;
            stem(&mut out, plant.foot, fork, r * 1.4, r, sun);
            for i in 0..3 {
                let direction = radial(i as f32 * TAU / 3. + seed.between(-0.4, 0.4));
                let tip = crown.foot + size * (direction * 0.42 + Vec3::Y * 0.40);
                stem(&mut out, fork, tip, r * 0.84, r * 0.36, sun);
            }
        }
        crown.draw(&mut out, &mut seed, tree);
        if !tree {
            // The upper branches lean. Keep the lower hedge centered on
            // the crossing of the two source cards, under the crown.
            Crown { foot, ..crown }.undergrowth(&mut out, &mut seed);
        }
    }
    Some(out.finish())
}

fn stem(out: &mut Geometry, a: Vec3, b: Vec3, base: f32, tip: f32, sun: Vec3) {
    let dir = (b - a).normalize();
    let x = dir.any_orthonormal_vector();
    let z = dir.cross(x);
    let normal = |i| {
        let t = i as f32 * TAU / 6.;
        x * t.cos() + z * t.sin()
    };
    for i in 0..6 {
        let u = normal(i);
        let v = normal(i + 1);
        let shade = (u + v).normalize().dot(sun).max(0.);
        let bark = Vec3::new(0.013, 0.010, 0.034) + shade * Vec3::new(0.14, 0.043, 0.019);
        let [p, q, r, s] = [a + u * base, a + v * base, b + v * tip, b + u * tip];
        out.triangle([p, q, r], bark, [0.64, 0.64, 1.]);
        out.triangle([p, r, s], bark, [0.64, 1., 1.]);
    }
}

struct Crown {
    foot: Vec3,
    // Horizontal radii and the height of the leafy part of this plant.
    size: Vec3,
    sun: Vec3,
}

impl Crown {
    fn draw(&self, out: &mut Geometry, seed: &mut Seed, tree: bool) {
        // A dark inner volume fills the spaces between asymmetrical sprays.
        self.cluster(
            out,
            seed,
            Vec3::Y * 0.42,
            Vec3::new(0.74, 0.42, 0.74),
            -0.085,
            0,
        );
        let start = seed.between(0., TAU);
        for tier in 0..2 {
            let upper = tier == 1;
            let count = if upper { 4 } else { 7 } + if tree { 2 } else { 0 };
            let width = if upper { 0.42 } else { 0.38 };
            for i in 0..count {
                let angle =
                    start + i as f32 * TAU / count as f32 + seed.between(-0.16, 0.16) + tier as f32;
                let reach = if upper {
                    seed.between(0.24, 0.37)
                } else {
                    seed.between(0.49, 0.61)
                };
                let height = if upper {
                    seed.between(0.58, 0.74)
                } else {
                    seed.between(0.30, 0.49)
                };
                let p = radial(angle) * reach + Vec3::Y * height;
                let extent = Vec3::new(
                    width * seed.between(0.79, 1.13),
                    seed.between(0.22, 0.31),
                    width * seed.between(0.81, 1.17),
                );
                let tint = seed.between(-0.07, 0.055);
                self.cluster(out, seed, p, extent, tint, if tree { 4 } else { 3 });
            }
        }
    }

    fn undergrowth(&self, out: &mut Geometry, seed: &mut Seed) {
        // The card centers sit behind the raised planter rim. Extend a
        // dark core below the rim and just beyond the shared card edges.
        // Keeping the two X extrema aligned closes the seams along a row
        // without bridging the authored opening between distant plants.
        const SIDES: usize = 12;
        let point = |p| self.foot + self.size * p;
        let base = point(-Vec3::Y * 0.43);
        let top = point(Vec3::Y * 0.44);
        let root = std::array::from_fn::<_, SIDES, _>(|i| {
            let dir = radial(i as f32 * TAU / SIDES as f32);
            let low = base + self.size * dir * Vec3::new(1.075, 0., 0.48);
            let high = point(dir * Vec3::new(1.11, 0., 0.74) + Vec3::Y * seed.between(0.11, 0.26));
            (low, high)
        });
        let ink = self.pigment(base, -Vec3::Y, 0.);
        for i in 0..SIDES {
            let (a, b) = root[i];
            let (c, d) = root[(i + 1) % SIDES];
            out.triangle([base, a, c], ink, [0.6; 3]);
            out.triangle([a, b, c], ink, [0.6, 1.1, 0.6]);
            out.triangle([c, b, d], ink, [0.6, 1.1, 1.1]);
            out.triangle([b, top, d], ink, [1.1, 1.5, 1.1]);
        }

        // Short, overlapping shoots break up the dark base of the hedge.
        for i in 0..SIDES {
            let angle = (i as f32 + seed.between(-0.26, 0.26)) * TAU / SIDES as f32;
            let offset =
                radial(angle) * Vec3::new(0.84, 0., 0.73) + Vec3::Y * seed.between(0.10, 0.27);
            let extent = Vec3::new(
                seed.between(0.29, 0.43),
                seed.between(0.17, 0.28),
                seed.between(0.23, 0.34),
            );
            let tint = seed.between(0.02, 0.13);
            self.cluster(out, seed, offset, extent, tint, 2);
        }
    }

    fn cluster(
        &self,
        out: &mut Geometry,
        seed: &mut Seed,
        offset: Vec3,
        extent: Vec3,
        tint: f32,
        sprays: usize,
    ) {
        const SIDES: usize = 7;
        let center = self.foot + self.size * offset;
        let radius = self.size * extent;
        let start = seed.between(0., TAU);
        let bottom = center - radius * Vec3::Y * 0.79;
        let peak = center + radius * (Vec3::Y + radial(start) * 0.36);
        let mut skirt = [Vec3::ZERO; SIDES];
        let mut shoulder = skirt;
        for i in 0..SIDES {
            let direction = radial(start + TAU * i as f32 / SIDES as f32);
            skirt[i] = center
                + radius
                    * (direction * seed.between(0.85, 1.1) + Vec3::Y * seed.between(-0.51, 0.02));
            shoulder[i] = center
                + radius
                    * (direction * seed.between(0.54, 0.84) + Vec3::Y * seed.between(0.34, 0.72));
        }
        for i in 0..SIDES {
            let j = (i + 1) % SIDES;
            for [a, b, c] in [
                [bottom, skirt[i], skirt[j]],
                [skirt[i], shoulder[i], skirt[j]],
                [shoulder[i], shoulder[j], skirt[j]],
                [shoulder[i], peak, shoulder[j]],
            ] {
                let n = (b - a).cross(c - a).normalize_or_zero();
                let color = self.pigment((a + b + c) / 3., n, tint);
                let shade = [a, b, c].map(|p| 0.87 + 0.19 * (p.y - center.y) / radius.y);
                out.triangle([a, b, c], color, shade);
            }
        }
        for i in 0..sprays {
            let index = i * SIDES / sprays;
            let angle = start + TAU * index as f32 / SIDES as f32;
            let p = skirt[index].lerp(shoulder[index], seed.between(0.46, 0.92));
            let r = radius * seed.between(0.72, 1.14);
            let color = self.pigment(p, (radial(angle) + Vec3::Y).normalize(), tint + 0.08);
            // Two pointed, folded blades. The lighter edge follows the
            // same sun as the scene, even on rotated source instances.
            for side in [-1., 1.] {
                let dir = radial(angle + side * 0.47);
                let tip =
                    p + r * (dir * seed.between(0.38, 0.61) + Vec3::Y * seed.between(0.32, 0.83));
                let middle = p.lerp(tip, 0.45);
                let ridge = middle + Vec3::Y * r.y * 0.16;
                let wing = dir.cross(Vec3::Y) * r * 0.165;
                let left = middle + wing;
                let right = middle - wing;
                let glint = 0.5 + 0.5 * self.sun.dot(dir.cross(Vec3::Y));
                let lit = color * (0.74 + glint * 0.62);
                let dim = color * (1.36 - glint * 0.62);
                out.triangle([p, left, ridge], lit, [0.46, 0.93, 1.21]);
                out.triangle([ridge, left, tip], lit, [1.21, 0.93, 1.46]);
                out.triangle([p, ridge, right], dim, [0.46, 1.21, 0.93]);
                out.triangle([ridge, tip, right], dim, [1.21, 1.46, 0.93]);
            }
        }
    }

    fn pigment(&self, point: Vec3, n: Vec3, bias: f32) -> Vec3 {
        // Broad bands of ink, teal and jade. Only the topmost leaves see
        // the warm key. All coordinates are relative to this plant.
        let q = (point - self.foot) / self.size;
        let side = q.xz().dot(self.sun.xz());
        let key = n.dot(self.sun).max(0.);
        let level = 0.11 + 0.51 * q.y + 0.28 * key + 0.09 * n.y + 0.06 * side + bias;
        if level < 0.19 {
            Vec3::new(0.005, 0.016, 0.040)
        } else if level < 0.35 {
            Vec3::new(0.007, 0.072, 0.074)
        } else if level < 0.54 {
            Vec3::new(0.014, 0.149, 0.087)
        } else if level < 0.72 {
            Vec3::new(0.048, 0.237, 0.090)
        } else if level < 0.86 {
            Vec3::new(0.157, 0.319, 0.082)
        } else {
            Vec3::new(0.49, 0.37, 0.094)
        }
    }
}


