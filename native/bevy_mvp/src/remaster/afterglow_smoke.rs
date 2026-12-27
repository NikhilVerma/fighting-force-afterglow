//! Wind the puffs along a curved plume, keeping the PC smoke pool's
//! position, lifetime, dimensions and light envelope (00449110, 00445c80).
use super::RemasterRenderingSettings;
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use fighting_force_pc_core::{pc_effect_sprite::effect_sprite_style, pc_smoke_style};
use std::collections::HashMap;

const SIDE: usize = 128;
const SLICES: usize = 12;

pub(crate) struct Cloud {
    pub mesh: Handle<Mesh>,
    pub material: Handle<StandardMaterial>,
}

#[derive(Resource)]
pub(crate) struct Plumes {
    families: HashMap<i32, Vec<Cloud>>,
    blast: [Cloud; SLICES],
}
impl Plumes {
    pub(crate) fn at(&self, model: i32, age: i16) -> Option<&Cloud> {
        self.families.get(&model)?.get(usize::try_from(age).ok()?)
    }

    pub(super) fn blast(&self, phase: f32) -> &Cloud {
        &self.blast[(phase.clamp(0., 1.) * (SLICES - 1) as f32).round() as usize]
    }
}

fn hash(x: i32, y: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(19349663) ^ (y as u32).wrapping_mul(73856093);
    n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
    n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
    (n ^ (n >> 16)) as f32 / u32::MAX as f32
}

fn noise(p: Vec2) -> f32 {
    let base = p.floor();
    let q = p - base;
    let t = q * q * (Vec2::splat(3.) - 2. * q);
    let x = base.x as i32;
    let y = base.y as i32;
    let row = |j| hash(x, j) * (1. - t.x) + hash(x + 1, j) * t.x;
    row(y) * (1. - t.y) + row(y + 1) * t.y
}

fn density(point: Vec2, t: f32) -> f32 {
    let a = 0.97 * point.length_squared() - t * 1.46;
    let drift = Vec2::new(t * 0.41, t * 0.29);
    let p = Vec2::from_angle(a).rotate(point) + drift;
    let twist = Vec2::new(noise(p * 3.8 + Vec2::X), noise(p * 3.2 + Vec2::Y)) - Vec2::splat(0.5);
    let q = p + twist * 0.43;
    let billows = noise(q * 3.8) * 0.58 + noise(q * 8.7) * 0.29 + noise(q * 18.0) * 0.13;
    let core = 1. - point.length();
    let fill = ((billows * 0.82 + core * 0.75 - 0.615) * 3.6).clamp(0., 1.);
    // The outermost texel center is half a texel inside the quad. Fade to
    // zero there, so filtering a cloud from any angle never shows the card.
    let fade = ((core - 1. / SIDE as f32) * 5.1).clamp(0., 1.);
    fill * fill * (3. - 2. * fill) * fade
}

fn cloud(slice: usize) -> Image {
    let phase = slice as f32 / (SLICES - 1) as f32;
    let mut pixels = Vec::with_capacity(SIDE * SIDE * 4);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let p =
                (Vec2::new(x as f32, y as f32) + Vec2::splat(0.5)) * (2. / SIDE as f32) - Vec2::ONE;
            let fill = density(p, phase);
            // A thin, warm, sunlit edge and a cool self-shadow in the curl.
            // Keep the texture transparent between wisps so overlapping
            // puffs from both sides of a struck car retain depth.
            let penumbra = density(p + Vec2::new(0.068, -0.083), phase);
            let lit = (0.55 - 0.40 * p.y + 0.28 * p.x + 0.78 * (fill - penumbra)).clamp(0., 1.);
            let color = Vec3::new(62., 73., 116.).lerp(Vec3::new(255., 223., 201.), lit);
            pixels.extend_from_slice(&[
                color.x as u8,
                color.y as u8,
                color.z as u8,
                (255. * fill) as u8,
            ]);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: SIDE as u32,
            height: SIDE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    image
}

// Track the flash in the exhaust and the cooling soot behind flying metal.
// The PC sprite's own envelope still sets opacity on each source frame.
fn tint(model: i32, phase: f32, opacity: f32) -> Color {
    let heat = (1. - phase).powi(3);
    let (shade, glow, weight) = match model {
        0x25d => (
            Vec3::new(0.38, 0.41, 0.57),
            Vec3::new(4.6, 1.26, 0.15),
            1.54,
        ),
        0x23f => (Vec3::splat(1.00), Vec3::new(2.8, 1.15, 0.38), 1.42),
        0x370 => (
            Vec3::new(0.46, 0.49, 0.68),
            Vec3::new(1.08, 0.57, 0.32),
            1.27,
        ),
        _ => (Vec3::new(0.86, 0.95, 1.2), Vec3::new(1.30, 1.16, 1.), 1.22),
    };
    let rgb = shade.lerp(glow, heat);
    Color::linear_rgba(rgb.x, rgb.y, rgb.z, opacity * weight)
}

pub(super) fn prepare(
    mut commands: Commands,
    settings: Res<RemasterRenderingSettings>,
    plumes: Option<Res<Plumes>>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if !settings.stylized() {
        if plumes.is_some() {
            commands.remove_resource::<Plumes>();
        }
        return;
    }
    if plumes.is_some() {
        return;
    }
    let textures: [_; SLICES] = std::array::from_fn(|i| images.add(cloud(i)));
    let quad = meshes.add(Rectangle::new(1.18, 1.18));
    let mut series = |model, last| {
        (0..=last)
            .map(|age| {
                let light = pc_smoke_style::style(model, age)
                    .map(|sprite| sprite.light as f32)
                    .unwrap_or_else(|| {
                        effect_sprite_style(model, age)
                            .expect("known PC debris")
                            .light as f32
                    });
                let index = age as usize * (SLICES - 1) / last as usize;
                let material = materials.add(StandardMaterial {
                    base_color: tint(model, f32::from(age) / f32::from(last), light / 255.),
                    base_color_texture: Some(textures[index].clone()),
                    alpha_mode: AlphaMode::Blend,
                    unlit: true,
                    cull_mode: None,
                    ..default()
                });
                Cloud {
                    mesh: quad.clone(),
                    material,
                }
            })
            .collect()
    };
    // The short car impact clouds originate in the debris pool. They
    // share the 0x21 texture sequence but advance at different rates.
    let debris = crate::effect_visual::point_sprite_lifetimes()
        .filter(|(model, _)| matches!(*model, 0x366..=0x368 | 0x370));
    let families = pc_smoke_style::LIFETIMES
        .into_iter()
        .chain(debris)
        .map(|(model, len)| (model, series(model, (len - 1) as i16)))
        .collect();
    // The blast plume is tied to the live explosion's phase. Its front is
    // incandescent at ignition, then goes dark as the embers separate.
    let blast = std::array::from_fn(|i| {
        let t = i as f32 / (SLICES - 1) as f32;
        let hot = (1. - t).powi(4);
        let rgb = Vec3::new(0.26, 0.29, 0.42).lerp(Vec3::new(4.1, 1.24, 0.20), hot);
        let alpha = 0.42 * (t * 4.).min(1.) * ((1. - t) * 1.85).min(1.);
        Cloud {
            mesh: quad.clone(),
            material: materials.add(StandardMaterial {
                base_color: Color::linear_rgba(rgb.x, rgb.y, rgb.z, alpha),
                base_color_texture: Some(textures[i].clone()),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                cull_mode: None,
                ..default()
            }),
        }
    });
    commands.insert_resource(Plumes { families, blast });
}


