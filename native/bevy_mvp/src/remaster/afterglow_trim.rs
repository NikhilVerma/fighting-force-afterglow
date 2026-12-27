//! Fitted parts on the real PC scene meshes. The parent retains its original
//! collider and draw switch. Each assembly is one indexed draw using a shared
//! small atlas for the metal, glass, rubber and lit inserts.
use super::{CityExtension, CityMaterial, Finish, SetPiece, Styled, sight::StreetView};
use crate::remaster_rendering::RemasterRenderingSettings;
use bevy::{
    asset::AssetId,
    image::ImageSampler,
    mesh::{Indices, MeshTag, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
    render::render_resource::{Extent3d, Face, TextureDimension, TextureFormat},
};
use std::{collections::HashMap, f32::consts::TAU};

#[path = "afterglow_fittings.rs"]
mod fittings;
#[path = "afterglow_interiors.rs"]
mod interiors;
#[path = "afterglow_street.rs"]
pub(super) mod street;

#[derive(Component)]
pub(super) struct Trim;

#[derive(Default)]
pub(super) struct Library {
    parts: HashMap<(AssetId<Mesh>, u32), Option<Handle<Mesh>>>,
    finish: Option<Handle<CityMaterial>>,
}

pub(super) fn attach(
    mut commands: Commands,
    settings: Res<RemasterRenderingSettings>,
    view: Res<StreetView>,
    rows: Query<(&SetPiece, Ref<Styled>)>,
    attachments: Query<Entity, With<Trim>>,
    mut cache: Local<Library>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<CityMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let on = settings.stylized() && settings.scene.details;
    if !on {
        for entity in &attachments {
            commands.entity(entity).try_despawn();
        }
        *cache = Library::default();
        return;
    }
    cache
        .parts
        .retain(|(source, _), _| meshes.contains(*source));
    // Styled is replaced (with all its children) on model or damage change.
    let rebuild = cache.finish.is_none();
    let finish = cache
        .finish
        .get_or_insert_with(|| {
            materials.add(CityMaterial {
                base: palette(&mut images),
                extension: CityExtension {
                    street: view.0.clone(),
                    cutaway: false,
                },
            })
        })
        .clone();
    for (piece, state) in &rows {
        if !rebuild && !state.is_changed() {
            continue;
        }
        let Some(source) = meshes.get(state.mesh) else {
            continue;
        };
        let key = (state.mesh, state.tag);
        if !cache.parts.contains_key(&key) {
            let packed = fittings::fit(
                piece.kind,
                source,
                state.tag & 256 != 0,
                state.tag & 512 != 0,
            );
            cache.parts.insert(key, packed.map(|part| meshes.add(part)));
        }
        if let Some(Some(mesh)) = cache.parts.get(&key) {
            commands.spawn((
                Trim,
                ChildOf(state.draw),
                Transform::IDENTITY,
                Visibility::Inherited,
                state.layers.clone().unwrap_or_default(),
                Mesh3d(mesh.clone()),
                MeshMaterial3d(finish.clone()),
                MeshTag::with_type::<Trim>(1 << 27),
            ));
        }
    }
}

// Albedo (sRGB), roughness, metallic and linear emission. A row per finish.
// The two axes encode the bevel and the direction of the fine machining.
#[derive(Clone, Copy)]
#[repr(usize)]
enum Metal {
    Gasket,
    Gunmetal,
    Steel,
    Nickel,
    Chrome,
    Mirror,
    Brass,
    Paint,
    Stone,
    Amber,
    Cold,
    Mint,
    Red,
    Enamel,
    Newsprint,
    Flier,
    Crimson,
    Ivory,
}

const PAINT: [([u8; 3], u8, u8, [u8; 3]); 18] = [
    ([25, 30, 42], 189, 0, [0; 3]),
    ([55, 65, 82], 118, 151, [2, 3, 5]),
    ([105, 125, 149], 92, 157, [3, 6, 9]),
    ([167, 187, 202], 81, 167, [8, 10, 13]),
    ([223, 230, 234], 52, 185, [12, 15, 21]),
    ([88, 134, 172], 35, 102, [9, 20, 36]),
    ([213, 155, 81], 85, 151, [19, 8, 1]),
    ([19, 44, 83], 70, 66, [2, 3, 8]),
    ([147, 147, 154], 205, 0, [2, 2, 4]),
    ([251, 157, 45], 73, 40, [246, 69, 6]),
    ([205, 231, 255], 48, 10, [95, 165, 241]),
    ([95, 248, 203], 49, 25, [11, 225, 173]),
    ([190, 28, 40], 51, 25, [237, 8, 3]),
    ([238, 187, 76], 107, 36, [27, 10, 2]),
    ([183, 178, 156], 201, 0, [14, 12, 10]),
    ([161, 65, 53], 180, 0, [12, 3, 2]),
    ([196, 32, 28], 115, 57, [18, 3, 1]),
    ([244, 224, 187], 142, 0, [29, 22, 16]),
];

fn palette(images: &mut Assets<Image>) -> StandardMaterial {
    let mut map = |target: u8| {
        let mut texels = Vec::new();
        for (color, rough, metal, light) in PAINT {
            for y in 0i16..8 {
                for x in 0i16..16 {
                    let grain = (x * 7 + y * 13) % 9 - 4;
                    let [r, g, b] = match target {
                        0 => color.map(|v| (v as i16 + grain).clamp(0, 255) as u8),
                        1 => [0, (rough as i16 + 2 * grain) as u8, metal],
                        2 => [(128 + (x - 8) / 2) as u8, (128 + grain) as u8, 255],
                        _ => light,
                    };
                    texels.extend([r, g, b, 255]);
                }
            }
        }
        let mut image = Image::new(
            Extent3d {
                width: 16,
                height: 8 * PAINT.len() as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            texels,
            if target == 0 {
                TextureFormat::Rgba8UnormSrgb
            } else {
                TextureFormat::Rgba8Unorm
            },
            default(),
        );
        image.sampler = ImageSampler::linear();
        images.add(image)
    };
    StandardMaterial {
        base_color_texture: Some(map(0)),
        metallic_roughness_texture: Some(map(1)),
        normal_map_texture: Some(map(2)),
        emissive_texture: Some(map(3)),
        emissive: LinearRgba::rgb(1.38, 1.38, 1.38),
        perceptual_roughness: 1.,
        metallic: 1.,
        cull_mode: Some(Face::Front), // mirrored PC projection
        ..default()
    }
}

#[derive(Default)]
struct TrimMesh {
    points: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    tangents: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl TrimMesh {
    fn finish(self) -> Option<Mesh> {
        if self.indices.is_empty() {
            return None;
        }
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.points);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, self.tangents);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        mesh.insert_indices(Indices::U32(self.indices));
        Some(mesh)
    }

    fn surface<const N: usize>(&mut self, mut points: [Vec3; N], outward: Vec3, material: Metal) {
        let n = (points[1] - points[0])
            .cross(points[2] - points[0])
            .normalize_or_zero();
        if n == Vec3::ZERO {
            return;
        }
        let n = if n.dot(outward) < 0. {
            points[1..].reverse();
            -n
        } else {
            n
        };
        let t = (points[1] - points[0]).normalize();
        let index = self.points.len() as u32;
        let coords = [[0.05, 0.14], [0.95, 0.14], [0.95, 0.86], [0.05, 0.86]];
        for (p, [u, v]) in points.into_iter().zip(coords) {
            // Author in units of the vertex records with the same local Z
            // reflection as the parent. Convert to Bevy units exactly once.
            self.points.push((p / 256.).to_array());
            self.normals.push(n.to_array());
            self.tangents.push(t.extend(1.).to_array());
            self.uv
                .push([u, (material as usize as f32 + v) / PAINT.len() as f32]);
        }
        self.indices.extend([index, index + 1, index + 2]);
        if N == 4 {
            self.indices.extend([index, index + 2, index + 3]);
        }
    }

    fn plate(&mut self, center: Vec3, size: Vec3, edge: f32, finish: Metal) {
        self.oriented(center, size, Quat::IDENTITY, edge, finish);
    }

    fn oriented(&mut self, center: Vec3, size: Vec3, rotation: Quat, edge: f32, finish: Metal) {
        let half = size * 0.5;
        let cut = edge.min(half.min_element() * 0.87);
        let inner = half - Vec3::splat(cut);
        let axes = [Vec3::X, Vec3::Y, Vec3::Z];
        for i in 0..3 {
            let a = axes[i];
            let b = axes[(i + 1) % 3];
            let w = rotation * (axes[(i + 2) % 3] * inner);
            for sign in [-1., 1.] {
                let x = a * sign;
                let plane = center + rotation * (x * half);
                let across = rotation * (b * inner);
                self.surface(
                    [
                        plane - across - w,
                        plane + across - w,
                        plane + across + w,
                        plane - across + w,
                    ],
                    rotation * x,
                    finish,
                );
                if cut == 0. {
                    continue;
                }
                for side in [-1., 1.] {
                    let y = b * side;
                    let p = plane + side * across;
                    let q = p + rotation * ((y - x) * cut);
                    self.surface([p - w, q - w, q + w, p + w], rotation * (x + y), finish);
                }
            }
        }
        if cut > 0. {
            for i in 0..8 {
                let s = |bit| if i & bit == 0 { -1. } else { 1. };
                let corner = Vec3::new(s(1), s(2), s(4));
                let tip = axes.map(|a| center + rotation * (corner * (inner + cut * a)));
                self.surface(tip, rotation * corner, finish);
            }
        }
    }

    fn strip(&mut self, a: Vec3, b: Vec3, width: f32, depth: f32, finish: Metal) {
        if let Some(axis) = (b - a).try_normalize() {
            self.oriented(
                (a + b) * 0.5,
                Vec3::new(width, depth, a.distance(b)),
                Quat::from_rotation_arc(Vec3::Z, axis),
                0.,
                finish,
            );
        }
    }

    fn rod(&mut self, a: Vec3, b: Vec3, radius: f32, finish: Metal) {
        let Some(axis) = (b - a).try_normalize() else {
            return;
        };
        let u = axis.any_orthonormal_vector();
        let v = axis.cross(u);
        let along = |i: usize| {
            let (s, c) = (TAU * i as f32 / 10.).sin_cos();
            radius * (s * v + c * u)
        };
        for i in 0..10 {
            let x = along(i);
            let y = along(i + 1);
            self.surface([a + x, a + y, b + y, b + x], x + y, finish);
            self.surface([a, a + y, a + x], -axis, finish);
            self.surface([b, b + x, b + y], axis, finish);
        }
    }
}


