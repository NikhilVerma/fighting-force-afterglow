//! Per-view lighting and display transform. History belongs to one continuous
//! shot of the 3D world. UI, the PC background pass and menus never own it.
use super::{AfterglowView, FollowCamera, RemasterRenderingSettings};
use crate::stage_render_binding::StageRenderBinding;
use bevy::{
    anti_alias::{
        contrast_adaptive_sharpening::ContrastAdaptiveSharpening, taa::TemporalAntiAliasing,
    },
    asset::RenderAssetUsages,
    core_pipeline::{
        prepass::MotionVectorPrepass,
        tonemapping::{DebandDither, Tonemapping},
    },
    image::ImageSampler,
    light::EnvironmentMapLight,
    post_process::motion_blur::MotionBlur,
    prelude::*,
    render::{
        camera::{MipBias, TemporalJitter},
        render_resource::{
            Extent3d, TextureDataOrder, TextureDimension, TextureFormat, TextureViewDescriptor,
            TextureViewDimension,
        },
    },
};

#[path = "afterglow_tonemap.rs"]
mod tonemap;

pub(super) struct LensPlugin;
impl Plugin for LensPlugin {
    fn build(&self, app: &mut App) {
        tonemap::install(app);
        app.add_systems(PostUpdate, configure.after(super::update_views));
    }
}

// tools/afterglow_ibl creates these split-sum lighting maps. No HDR decode,
// importance sampling or cubemap filtering is needed when entering a level.
const DIFFUSE_LEN: usize = 32 * 32 * 6 * 4;
const SPECULAR_LEN: usize = ((128 * 128 * 4 - 1) / 3) * 6 * 4;
const SUNSET: (&[u8; DIFFUSE_LEN], &[u8; SPECULAR_LEN]) = (
    include_bytes!("../../art/afterglow/probes/venice_sunset/diffuse.rgb9e5"),
    include_bytes!("../../art/afterglow/probes/venice_sunset/specular.rgb9e5"),
);
const DAYLIGHT: (&[u8; DIFFUSE_LEN], &[u8; SPECULAR_LEN]) = (
    include_bytes!("../../art/afterglow/probes/kloofendal_48d_partly_cloudy/diffuse.rgb9e5"),
    include_bytes!("../../art/afterglow/probes/kloofendal_48d_partly_cloudy/specular.rgb9e5"),
);
const INTERIOR: (&[u8; DIFFUSE_LEN], &[u8; SPECULAR_LEN]) = (
    include_bytes!("../../art/afterglow/probes/empty_warehouse_01/diffuse.rgb9e5"),
    include_bytes!("../../art/afterglow/probes/empty_warehouse_01/specular.rgb9e5"),
);

fn cube(bytes: &[u8], width: u32, levels: u32) -> Image {
    let mut image = Image::new_uninit(
        Extent3d {
            width,
            height: width,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        TextureFormat::Rgb9e5Ufloat,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = levels;
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    image.sampler = ImageSampler::linear();
    image.data_order = TextureDataOrder::LayerMajor;
    image.data = Some(bytes.to_vec());
    image
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Probe {
    Interior,
    Sunset,
    Daylight,
}

impl Probe {
    pub(super) fn from_weather(weather: Vec2) -> Self {
        if weather.x < 0.5 {
            Self::Interior
        } else if weather.y > 0. {
            Self::Sunset
        } else {
            Self::Daylight
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Interior => "warehouse",
            Self::Sunset => "sunset",
            Self::Daylight => "daylight",
        }
    }

    fn yaw(self) -> f32 {
        // Brightest longitude printed by the HDRI baker. The daylight
        // and sunset panoramas share the same recorded azimuth.
        let longitude = match self {
            Self::Interior => 30.2_f32,
            Self::Sunset | Self::Daylight => 35.9_f32,
        };
        let sun = super::sun_rotation() * Vec3::Z;
        longitude.to_radians() - sun.z.atan2(sun.x)
    }

    fn intensity(self, ambient: u16) -> f32 {
        let scale = match self {
            Self::Interior => 1.53,
            Self::Sunset => 1.08,
            Self::Daylight => 1.34,
        };
        f32::from(ambient) * scale
    }

    /// Match Bevy's inverse environment rotation and camera exposure.
    pub(super) fn radiance(self, ambient: u16, exposure: f32) -> Vec4 {
        let (sin, cos) = (-self.yaw()).sin_cos();
        Vec4::new(
            cos,
            sin,
            self.intensity(ambient) * exposure,
            if self == Self::Daylight { 1. } else { 0. },
        )
    }
}

#[derive(Default)]
struct Probes {
    interior: Option<EnvironmentMapLight>,
    street: Option<EnvironmentMapLight>,
    daylight: Option<EnvironmentMapLight>,
}

impl Probes {
    fn for_view(
        &mut self,
        source: Probe,
        ambient: u16,
        images: &mut Assets<Image>,
    ) -> EnvironmentMapLight {
        let (slot, (diffuse, specular)) = match source {
            Probe::Interior => (&mut self.interior, INTERIOR),
            Probe::Sunset => (&mut self.street, SUNSET),
            Probe::Daylight => (&mut self.daylight, DAYLIGHT),
        };
        let mut probe = slot
            .get_or_insert_with(|| EnvironmentMapLight {
                diffuse_map: images.add(cube(diffuse, 32, 1)),
                specular_map: images.add(cube(specular, 128, 8)),
                rotation: Quat::from_rotation_y(source.yaw()),
                ..default()
            })
            .clone();
        probe.intensity = source.intensity(ambient);
        probe
    }
}

#[derive(Component, Clone, Copy)]
struct Shot {
    eye: Vec3,
    forward: Vec3,
    size: Option<UVec2>,
    stage: Option<[u8; 32]>,
    probe: Probe,
    settings: RemasterRenderingSettings,
}

impl Shot {
    // Disocclusions across a cut must never drag the old level into the new one.
    fn cut_from(self, old: Self) -> bool {
        self.stage != old.stage
            || self.size != old.size
            || self.probe != old.probe
            || self.settings != old.settings
            || self.eye.distance_squared(old.eye) > 1.5 * 1.5
            || self.forward.dot(old.forward) < 0.91
    }
}

fn configure(
    mut commands: Commands,
    settings: Res<RemasterRenderingSettings>,
    stage: Option<Res<StageRenderBinding>>,
    mut images: ResMut<Assets<Image>>,
    mut probes: Local<Probes>,
    cameras: Query<
        (
            Entity,
            &Camera,
            &GlobalTransform,
            Option<&AfterglowView>,
            Option<&Shot>,
            Has<MotionBlur>,
        ),
        With<FollowCamera>,
    >,
) {
    for (id, camera, pose, art, old, blurring) in &cameras {
        let mut view = commands.entity(id);
        let Some(art) = art.filter(|_| camera.is_active && settings.stylized()) else {
            if old.is_some() {
                view.remove::<(
                    Shot,
                    EnvironmentMapLight,
                    super::ReflectedSky,
                    TemporalAntiAliasing,
                    TemporalJitter,
                    MipBias,
                    MotionVectorPrepass,
                    MotionBlur,
                    ContrastAdaptiveSharpening,
                )>()
                .insert((Tonemapping::None, DebandDither::Disabled));
            }
            continue;
        };
        let shot = Shot {
            eye: pose.translation(),
            forward: *pose.forward(),
            size: camera.physical_viewport_size(),
            stage: stage.as_ref().map(|s| s.revision),
            probe: Probe::from_weather(art.scene.yz()),
            settings: *settings,
        };
        // Re-entering the same stage can reuse its content revision and
        // camera position. The binding itself is republished on entry.
        let cut = stage.as_ref().is_some_and(|s| s.is_changed())
            || old.is_none_or(|old| shot.cut_from(*old));
        if old.is_none_or(|old| old.settings != *settings || old.probe != shot.probe) {
            let probe = probes.for_view(shot.probe, settings.ambient_brightness, &mut images);
            info!(
                "Afterglow lighting: probe={} intensity={} AgX taa={} blur={}",
                shot.probe.name(),
                probe.intensity,
                settings.temporal_aa,
                settings.motion_blur
            );
            view.insert((
                super::ReflectedSky(probe.specular_map.id()),
                probe,
                Tonemapping::None,
                DebandDither::Disabled,
                ContrastAdaptiveSharpening {
                    sharpening_strength: if settings.temporal_aa { 0.72 } else { 0.33 },
                    ..default()
                },
            ));
            if !settings.temporal_aa {
                view.remove::<(TemporalAntiAliasing, TemporalJitter, MipBias)>();
            }
            if settings.motion_blur || settings.temporal_aa {
                view.insert(MotionVectorPrepass);
            } else {
                view.remove::<MotionVectorPrepass>();
            }
        }
        if settings.temporal_aa && cut {
            view.insert(TemporalAntiAliasing { reset: true });
        }
        let blur = settings.motion_blur && !cut;
        if blur != blurring {
            if blur {
                view.insert(MotionBlur {
                    // Leave a readable silhouette during a 30 Hz kick.
                    shutter_angle: 0.16,
                    samples: 2,
                });
            } else {
                view.remove::<MotionBlur>();
            }
        }
        view.insert(shot);
    }
}


