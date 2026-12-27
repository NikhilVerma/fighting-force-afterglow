//! A thin band of sunlit air behind the fight. Bevy integrates it up to
//! scene depth, testing the same cascades used by the stage and fighters.
use super::{FollowCamera, RemasterRenderingSettings, SkyArt, sun_rotation};
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    light::{FogVolume, VolumetricFog, VolumetricLight},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

pub(super) struct LightShaftsPlugin;

impl Plugin for LightShaftsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            exterior_view.pipe(sync).before(TransformSystems::Propagate),
        );
    }
}

#[derive(Component)]
struct SunlitAir;

fn exterior_view(world: &World) -> bool {
    world.get_resource::<SkyArt>().is_some_and(SkyArt::outdoors)
        && crate::stage_render_binding::ordinary_projection_active(world)
}

const EXTENT: Vec3 = Vec3::new(48., 48., 18.);

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// Local Z points at the sun. Thin the air near the camera and fade it
// before the far face. A ray crossing the side of the box still sees the
// same sunlit streaks as we turn, including through the back half.
fn envelope(z: f32) -> f32 {
    ease((z.abs() - 2.75) / 1.6) * ease((8.25 - z.abs()) / 3.25)
}

// Broken cloud cover, projected along the actual shadow direction. Bands
// vary across the sun's tangent plane. The integer frequencies repeat at
// the edges so the camera can travel through the field without a seam.
fn cover(uv: Vec2) -> f32 {
    let [x, y] = (uv * std::f32::consts::TAU).to_array();
    let a = 4. * x + y;
    let wisps = 0.39 * (3. * a + 0.39 * (2. * y).sin()).sin()
        + 0.32 * (5. * a + 2.1).sin()
        + 0.24 * (9. * a + 0.41).sin()
        + 0.24 * (12. * a + y + 2.4).sin()
        + 0.09 * (15. * a + 3.).sin();
    0.041 + 0.58 * ease((wisps - 0.11) / 0.52) + 0.379 * ease((wisps - 0.47) / 0.43)
}

// The volume follows the eye. Undo that translation in U,V only, so
// daylight stays fixed on the street but the clear zone follows us.
fn scroll(eye: Vec3) -> Vec3 {
    let local = (sun_rotation().inverse() * eye) / EXTENT;
    local.xy().extend(0.)
}

fn volume() -> Image {
    const WIDTH: u32 = 320;
    const HEIGHT: u32 = 80;
    const PLANES: u32 = 32;
    let coord = |i: u32, n: u32| (i as f32 + 0.5) / n as f32 - 0.5;
    let plane = (0..WIDTH * HEIGHT)
        .map(|i| cover(Vec2::new(coord(i % WIDTH, WIDTH), coord(i / WIDTH, HEIGHT))))
        .collect::<Vec<_>>();
    let mut bytes = Vec::with_capacity(plane.len() * PLANES as usize);
    for z in 0..PLANES {
        let strength = 255. * envelope(coord(z, PLANES) * EXTENT.z);
        bytes.extend(
            plane
                .iter()
                .map(|density| (density * strength).round() as u8),
        );
    }
    let mut image = Image::new(
        Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: PLANES,
        },
        TextureDimension::D3,
        bytes,
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

fn sync(
    In(exterior): In<bool>,
    mut commands: Commands,
    settings: Res<RemasterRenderingSettings>,
    camera: Query<(Entity, &Transform, Has<VolumetricFog>), With<FollowCamera>>,
    suns: Query<(Entity, &DirectionalLight, Has<VolumetricLight>)>,
    mut volumes: Query<
        (Entity, &mut Transform, &mut FogVolume),
        (With<SunlitAir>, Without<FollowCamera>),
    >,
    mut images: ResMut<Assets<Image>>,
) {
    let view = camera
        .single()
        .ok()
        .filter(|_| exterior && settings.stylized() && settings.shadows);
    let mut lit = false;
    for (sun, light, active) in &suns {
        let enabled = view.is_some() && light.shadow_maps_enabled;
        if enabled && !active {
            commands.entity(sun).insert(VolumetricLight);
        } else if !enabled && active {
            commands.entity(sun).remove::<VolumetricLight>();
        }
        lit |= enabled;
    }
    let Some((id, eye, active)) = view.filter(|_| lit) else {
        // In Bevy 0.20.1 extract_volumetric_fog retires the render pipeline
        // when it sees the camera without any volumetric lights. Leave the
        // component in place for that extract before dropping it too.
        if volumes.is_empty() {
            for (id, _, active) in &camera {
                if active {
                    commands.entity(id).remove::<VolumetricFog>();
                }
            }
        }
        for (id, ..) in &mut volumes {
            commands.entity(id).despawn();
        }
        return;
    };
    if !active || settings.is_changed() {
        // Shadow-map lookups dominate the cost of this pass. Spread the
        // samples across adjacent frames only when we can reconstruct them.
        // Bevy's jitter is a world-space offset, not a fraction of a step.
        let (step_count, jitter) = if settings.temporal_aa {
            (16, 0.32)
        } else {
            (40, 0.)
        };
        commands.entity(id).insert(VolumetricFog {
            step_count,
            jitter,
            ambient_intensity: 0.,
            ..default()
        });
    }
    if let Ok((_, mut pose, mut air)) = volumes.single_mut() {
        pose.translation = eye.translation;
        air.density_texture_offset = scroll(eye.translation);
    } else {
        commands.spawn((
            SunlitAir,
            Transform::from_translation(eye.translation)
                .with_rotation(sun_rotation())
                .with_scale(EXTENT),
            FogVolume {
                density_texture: Some(images.add(volume())),
                density_texture_offset: scroll(eye.translation),
                density_factor: 0.026,
                absorption: 0.08,
                scattering: 0.65,
                scattering_asymmetry: 0.41,
                light_intensity: 3.70,
                ..default()
            },
        ));
    }
}


