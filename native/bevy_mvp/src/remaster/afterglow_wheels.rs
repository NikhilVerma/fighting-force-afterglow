//! Afterglow detail for CAR1WHLS.MOD and VAN1WHLS.MOD. The source row
//! (0040FBE0) owns the parked wheel switch. The moving vehicle and its
//! parked successor own the van axles and their transforms.
use crate::{
    game::parked_wheels::visual::ParkedWheelVisual, remaster_rendering::RemasterRenderingSettings,
    stage_render_binding::ordinary_projection_active, stage_visual::item_visual::ItemMeshHandles,
};
use bevy::{
    asset::AssetId,
    camera::visibility::RenderLayers,
    image::ImageSampler,
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
    render::render_resource::{Extent3d, Face, TextureDimension, TextureFormat},
};
use std::{collections::HashMap, f32::consts::TAU};

pub(super) struct WheelArtPlugin;

impl Plugin for WheelArtPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            ordinary_projection_active
                .pipe(project)
                .before(TransformSystems::Propagate),
        );
    }
}

struct WheelArt {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

#[derive(Component)]
pub(super) struct VanAxles;

#[derive(Component)]
struct WheelDetail {
    source: AssetId<Mesh>,
    child: Entity,
    layers: Option<RenderLayers>,
}

// parked_wheel_visual::sync selects the current source mesh in Update.
// Mask that mesh only. The detailed assembly inherits the exact pose and
// visibility and despawns with its parent, including during stage changes.
fn project(
    In(ordinary): In<bool>,
    mut commands: Commands,
    settings: Res<RemasterRenderingSettings>,
    handles: Option<Res<ItemMeshHandles>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut cache: Local<HashMap<AssetId<Mesh>, WheelArt>>,
    views: Query<
        (
            Entity,
            &Mesh3d,
            &Visibility,
            Option<&RenderLayers>,
            Option<&WheelDetail>,
            Has<VanAxles>,
        ),
        Or<(With<ParkedWheelVisual>, With<VanAxles>)>,
    >,
) {
    let parked = handles
        .as_ref()
        .and_then(|h| h.0.get(&0x5d))
        .map(|p| p.0.id());
    let enabled = ordinary && settings.stylized();
    cache.retain(|source, _| enabled && meshes.contains(*source));
    for (owner, mesh, visibility, layers, previous, van) in &views {
        let active =
            enabled && *visibility != Visibility::Hidden && (van || parked == Some(mesh.0.id()));
        if active && previous.is_some_and(|art| art.source == mesh.0.id()) {
            continue;
        }
        let mut original = layers.cloned();
        if let Some(old) = previous {
            commands.entity(old.child).try_despawn();
            original = old.layers.clone();
            let mut parent = commands.entity(owner);
            parent.remove::<(WheelDetail, RenderLayers)>();
            if let Some(layers) = &original {
                parent.insert(layers.clone());
            }
        }
        if !active {
            continue;
        }
        let art = match cache.entry(mesh.0.id()) {
            std::collections::hash_map::Entry::Occupied(known) => known.into_mut(),
            std::collections::hash_map::Entry::Vacant(new) => {
                let Some(draw) = meshes.get(&mesh.0).and_then(|source| assembly(source, van))
                else {
                    continue;
                };
                new.insert(WheelArt {
                    mesh: meshes.add(draw),
                    material: materials.add(finish(&mut images)),
                })
            }
        };
        let child = commands
            .spawn((
                ChildOf(owner),
                Mesh3d(art.mesh.clone()),
                MeshMaterial3d(art.material.clone()),
                Transform::IDENTITY,
                Visibility::Inherited,
                original.clone().unwrap_or_default(),
            ))
            .id();
        commands.entity(owner).insert((
            RenderLayers::none(),
            WheelDetail {
                source: mesh.0.id(),
                child,
                layers: original,
            },
        ));
    }
}

// One draw per assembly. Each row interpolates between a recess and a
// highlight. Cool skylight in the shade keeps the spokes legible even when
// the body blocks the sun. The bevels still catch the real moving lights.
#[derive(Clone, Copy)]
enum Surface {
    Rubber,
    Steel,
    Alloy,
    Chrome,
}

fn finish(images: &mut Assets<Image>) -> StandardMaterial {
    let mut strip = |pixels: [[u8; 4]; 8]| {
        let mut image = Image::new(
            Extent3d {
                width: 2,
                height: 4,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            pixels.into_iter().flatten().collect(),
            TextureFormat::Rgba8Unorm,
            default(),
        );
        image.sampler = ImageSampler::linear();
        images.add(image)
    };
    let palette = strip([
        [2, 2, 4, 255],
        [26, 29, 35, 255],
        [3, 4, 7, 255],
        [81, 84, 94, 255],
        [21, 27, 39, 255],
        [207, 219, 236, 255],
        [55, 63, 82, 255],
        [255, 247, 219, 255],
    ]);
    let bevel = strip([
        [124,131,255,255], [131,125,255,255],
        [125,125,255,255], [130,130,255,255],
        [126,128,255,255], [129,128,255,255],
        [127,128,255,255], [128,128,255,255],
    ]);
    let response = strip([
        [0, 231, 0, 255],
        [0, 175, 0, 255],
        [0, 191, 95, 255],
        [0, 131, 130, 255],
        [0, 115, 148, 255],
        [0, 84, 171, 255],
        [0, 73, 200, 255],
        [0, 52, 218, 255],
    ]);
    StandardMaterial {
        base_color_texture: Some(palette.clone()),
        emissive_texture: Some(palette),
        emissive: LinearRgba::rgb(0.04, 0.04, 0.045),
        normal_map_texture: Some(bevel),
        metallic_roughness_texture: Some(response),
        metallic: 1.,
        perceptual_roughness: 1.,
        // The PC camera mirrors screen winding.
        cull_mode: Some(Face::Front),
        ..default()
    }
}

#[derive(Default)]
struct Geometry {
    points: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl Geometry {
    fn vertex(&mut self, p: Vec3, n: Vec3, surface: Surface, brightness: f32) {
        self.points.push(p.to_array());
        self.normals.push(n.to_array());
        self.uv.push([
            0.25 + 0.5 * brightness.clamp(0., 1.),
            (surface as u8 as f32 + 0.5) / 4.,
        ]);
    }

    fn mesh(self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.points);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        mesh.insert_indices(Indices::U32(self.indices));
        mesh
    }
}

// Both scenery loaders already express the MOD in Bevy metres, with Z
// reflected. Each corner of the assembly contains one disjoint wheel.
fn assembly(source: &Mesh, closed_arch: bool) -> Option<Mesh> {
    let VertexAttributeValues::Float32x3(points) = source.attribute(Mesh::ATTRIBUTE_POSITION)?
    else {
        return None;
    };
    let mut bounds = [(Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)); 4];
    for &xyz in points {
        let p = Vec3::from_array(xyz);
        if !p.is_finite() || p.x == 0. || p.z == 0. {
            return None;
        }
        let corner = usize::from(p.x > 0.) + 2 * usize::from(p.z > 0.);
        let (min, max) = &mut bounds[corner];
        *min = min.min(p);
        *max = max.max(p);
    }
    let mut out = Geometry::default();
    for (min, max) in bounds {
        let half = (max - min) * 0.5;
        if !half.is_finite()
            || half.min_element() <= 0.
            || half.x >= half.y
            || !(0.9..=1.1).contains(&(half.z / half.y))
        {
            return None;
        }
        // A half turn on the opposite side preserves winding and directs
        // each hub outwards, with the original tread and contact patch.
        let sign = min.x.signum();
        let wheel = Wheel {
            center: (min + max) * 0.5,
            scale: half * Vec3::new(sign, 1., sign),
        };
        wheel.draw(&mut out, closed_arch);
    }
    Some(out.mesh())
}

struct Wheel {
    center: Vec3,
    scale: Vec3,
}

impl Wheel {
    fn radial(angle: f32) -> Vec3 {
        Vec3::new(0., angle.cos(), angle.sin())
    }

    // Revolve a section about local X. Each point gives the depth across
    // the tire, distance from the axle and finish brightness. Separate strip
    // normals keep the edges crisp and the circumference smooth.
    fn turn(&self, out: &mut Geometry, surface: Surface, steps: u32, profile: &[[f32; 3]]) {
        for pair in profile.windows(2) {
            let [x0, r0, b0] = pair[0];
            let [x1, r1, b1] = pair[1];
            let start = out.points.len() as u32;
            for i in 0..steps {
                let radial = Self::radial(TAU * i as f32 / steps as f32);
                let normal = ((radial * (x1 - x0) - Vec3::X * (r1 - r0)) / self.scale).normalize();
                let glint = (radial.y * 0.8 + radial.z * 0.6).abs().powi(16);
                let shade = match surface {
                    Surface::Rubber => 0.74 + radial.y * 0.26,
                    Surface::Steel => 0.58 + glint * 0.31,
                    Surface::Alloy => 0.78 + radial.y * 0.14 + glint * 0.15,
                    Surface::Chrome => 0.55 + radial.y * 0.18 + glint * 0.53,
                };
                for (x, r, b) in [(x0, r0, b0), (x1, r1, b1)] {
                    let p = self.center + self.scale * (Vec3::X * x + radial * r);
                    out.vertex(p, normal, surface, b * shade);
                }
                let a = start + 2 * i;
                let b = start + 2 * ((i + 1) % steps);
                if r0 > 0. {
                    out.indices.extend([a, b, a + 1]);
                }
                if r1 > 0. {
                    out.indices.extend([a + 1, b, b + 1]);
                }
            }
        }
    }

    fn spoke(&self, out: &mut Geometry, radial: Vec3) {
        let tangent = Vec3::X.cross(radial);
        // Cross the casting from the dark edge to the machined peak.
        let profile = [
            (0.34, -1., 0.02),
            (0.76, -1., 0.16),
            (0.89, -0.68, 0.87),
            (0.94, -0.28, 1.),
            (0.88, 0.73, 0.48),
            (0.74, 1., 0.15),
            (0.34, 1., 0.02),
        ];
        let point = |(x, t, _): (f32, f32, f32), outer| {
            let (r, w, sweep, inset) = if outer {
                (0.59, 0.074, 0.034, 0.04)
            } else {
                (0.16, 0.098, 0., 0.12)
            };
            self.center
                + self.scale * (Vec3::X * (x - inset) + radial * r + tangent * (t * w + sweep))
        };
        for band in profile.windows(2) {
            let [a, b, c, d] = [
                point(band[0], false),
                point(band[0], true),
                point(band[1], true),
                point(band[1], false),
            ];
            let n = (b - a).cross(d - a).normalize();
            let start = out.points.len() as u32;
            for (p, value) in [
                (a, band[0].2 * 0.60),
                (b, band[0].2),
                (c, band[1].2),
                (d, band[1].2 * 0.60),
            ] {
                out.vertex(p, n, Surface::Alloy, value);
            }
            out.indices
                .extend([start, start + 1, start + 2, start, start + 2, start + 3]);
        }
    }

    fn draw(&self, out: &mut Geometry, closed_arch: bool) {
        use Surface::*;
        // VAN2BOD has a continuous side across the upper half of each
        // wheel. Its outer panel reaches 90% of the rear tire half-width.
        // A shallower casting sits proud of the panel. Leave the axle and
        // the road contact patch where VAN1WHLS puts them.
        let (offset, depth) = if closed_arch { (0.91, 0.35) } else { (0., 1.) };
        let mut section = [
            [-0.85, 0., 0.],
            [-1., 0.79, 0.14],
            [-0.85, 0.93, 0.28],
            [-0.70, 0.99, 0.41],
            [-0.45, 1., 0.21],
            [-0.41, 0.963, 0.],
            [-0.34, 1., 0.14],
            [-0.04, 1., 0.24],
            [0., 0.959, 0.],
            [0.05, 1., 0.13],
            [0.37, 1., 0.23],
            [0.42, 0.963, 0.],
            [0.48, 1., 0.16],
            [0.68, 0.995, 0.29],
            [0.87, 0.963, 0.53],
            [0.974, 0.902, 0.76],
            [0.994, 0.877, 0.26],
            [1., 0.826, 0.17],
            [0.99, 0.785, 0.28],
            [0.96, 0.767, 0.1],
            [0.965, 0.749, 0.39],
            [0.91, 0.705, 0.08],
            [0.84, 0.68, 0.],
        ];
        for [x, _, _] in &mut section {
            if *x > 0.7 {
                *x = offset + *x * depth;
            }
        }
        self.turn(out, Rubber, 64, &section);
        let face = Wheel {
            center: self.center + Vec3::X * (offset * self.scale.x),
            scale: self.scale * Vec3::new(depth, 1., 1.),
        };
        face.rim(out);
    }

    fn rim(&self, out: &mut Geometry) {
        use Surface::*;
        self.turn(
            out,
            Chrome,
            64,
            &[
                [0.84, 0.68, 0.2],
                [0.975, 0.652, 1.],
                [0.98, 0.62, 0.74],
                [0.87, 0.593, 0.11],
            ],
        );
        self.turn(
            out,
            Steel,
            64,
            &[
                [0.87, 0.593, 0.66],
                [0.34, 0.551, 0.04],
                [0.32, 0.5, 0.23],
                [0.365, 0.48, 0.65],
                [0.365, 0.33, 0.27],
                [0.39, 0.30, 0.08],
                [0.39, 0., 0.],
            ],
        );
        for i in 0..5 {
            let radial = Self::radial(TAU * i as f32 / 5.);
            self.spoke(out, radial);
            let lug = Wheel {
                center: self.center + self.scale * radial * 0.157,
                scale: self.scale,
            };
            lug.turn(
                out,
                Steel,
                12,
                &[[0.90, 0.045, 0.2], [0.94, 0.043, 0.], [0.94, 0., 0.]],
            );
            lug.turn(
                out,
                Chrome,
                6,
                &[
                    [0.94, 0.034, 0.24],
                    [0.988, 0.032, 1.],
                    [1., 0.025, 0.67],
                    [1., 0., 0.56],
                ],
            );
        }
        self.turn(
            out,
            Alloy,
            40,
            &[
                [0.47, 0.245, 0.07],
                [0.81, 0.236, 0.26],
                [0.915, 0.211, 0.91],
                [0.915, 0.115, 0.46],
                [0.94, 0.098, 0.08],
            ],
        );
        self.turn(
            out,
            Chrome,
            32,
            &[[0.94, 0.098, 0.42], [0.99, 0.083, 1.], [0.99, 0.069, 0.35]],
        );
        self.turn(out, Steel, 32, &[[0.99, 0.069, 0.24], [1., 0., 0.70]]);
    }
}


