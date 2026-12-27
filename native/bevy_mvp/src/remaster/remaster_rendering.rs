//! Optional raster remaster presentation. The source PC materials remain the
//! default. Launch without `--modern-raster` for source asset/UV comparison.
use std::collections::HashMap;

#[path = "material_maps.rs"]
mod material_maps;
#[path = "surface_audit.rs"]
pub(crate) mod surface_audit;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
enum Surface {
    #[default]
    Scenery,
    Wardrobe,
    Ground,
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum SurfacePass {
    Albedo,
    Response,
    Project,
}

use bevy::{
    anti_alias::smaa::Smaa,
    asset::AssetId,
    core_pipeline::prepass::{DepthPrepass, NormalPrepass},
    light::{GlobalAmbientLight, ShadowFilteringMethod},
    pbr::{ContactShadows, ScreenSpaceAmbientOcclusion},
    prelude::*,
    render::{RenderApp, renderer::RenderDevice},
};

#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RemasterRenderingSettings {
    pub(crate) modern_raster: bool,
    pub(crate) afterglow: bool,
    /// Signed hundredths of a photographic stop, before bloom and UI.
    pub(crate) exposure_centi_ev: i16,
    pub(crate) hd_textures: bool,
    pub(crate) ground_relief: bool,
    pub(crate) temporal_aa: bool,
    pub(crate) motion_blur: bool,
    pub(crate) scene: crate::user_settings::SceneOptions,
    pub(crate) per_pixel_lighting: bool,
    pub(crate) shadows: bool,
    pub(crate) ambient_occlusion: bool,
    pub(crate) ambient_brightness: u16,
    pub(crate) anisotropic_atlases: bool,
}

impl RemasterRenderingSettings {
    /// A Classic frame always uses the PC material set. Keep the player's
    /// preferences for the next switch separate from the active renderer.
    pub(crate) fn from_preferences(s: &crate::user_settings::Settings) -> Self {
        let modern = s.modern_raster;
        Self {
            modern_raster: modern,
            afterglow: modern && s.afterglow,
            exposure_centi_ev: (s.afterglow_ev * 100.).round() as i16,
            hd_textures: modern && s.hd_textures,
            ground_relief: modern && s.ground_relief,
            temporal_aa: s.temporal_aa,
            motion_blur: s.motion_blur,
            scene: s.scene,
            per_pixel_lighting: s.lighting,
            shadows: s.shadows,
            ambient_occlusion: s.ambient_occlusion,
            ambient_brightness: s.ambient_brightness,
            anisotropic_atlases: modern && s.anisotropic_filtering,
        }
    }

    pub(crate) fn dynamic_shadows(&self) -> bool {
        self.modern_raster && self.per_pixel_lighting && self.shadows
    }

    pub(crate) fn stylized(&self) -> bool {
        self.afterglow && self.modern_raster && self.per_pixel_lighting
    }

    pub(crate) fn displaced_ground(&self) -> bool {
        self.ground_relief && self.modern_raster && self.hd_textures && self.per_pixel_lighting
    }
}

impl Default for RemasterRenderingSettings {
    fn default() -> Self {
        Self {
            modern_raster: false,
            afterglow: false,
            exposure_centi_ev: -25,
            hd_textures: false,
            ground_relief: false,
            temporal_aa: true,
            motion_blur: true,
            scene: default(),
            per_pixel_lighting: true,
            shadows: true,
            ambient_occlusion: true,
            ambient_brightness: 300,
            anisotropic_atlases: false,
        }
    }
}

/// Explicit ownership keeps the original sky, HUD and translucent effects
/// outside the PBR conversion. Asset IDs are stable across cloned handles.
#[derive(Resource, Default)]
pub(crate) struct RemasterSurfaceRegistry {
    lit: Vec<Handle<StandardMaterial>>,
    kinds: HashMap<AssetId<StandardMaterial>, Surface>,
}

impl RemasterSurfaceRegistry {
    pub(crate) fn register(&mut self, material: &Handle<StandardMaterial>) {
        self.lit.push(material.clone());
    }
    pub(crate) fn register_fighter(&mut self, material: &Handle<StandardMaterial>) {
        self.register(material);
        self.kinds.insert(material.id(), Surface::Wardrobe);
    }

    pub(crate) fn register_ground(&mut self, material: &Handle<StandardMaterial>) {
        self.register(material);
        self.kinds.insert(material.id(), Surface::Ground);
    }

    ///Release only a replaced owner's surfaces; stage/prop handles remain.
    pub(crate) fn unregister(&mut self, material: &Handle<StandardMaterial>) {
        self.kinds.remove(&material.id());
        self.lit.retain(|handle| handle.id() != material.id());
    }
    
}

#[derive(Resource, Default)]
struct OriginalRasterState {
    applied: Option<RemasterRenderingSettings>,
    materials: HashMap<AssetId<StandardMaterial>, StandardMaterial>,
    sun: HashMap<Entity, (DirectionalLight, Quat)>,
    camera_msaa: HashMap<Entity, Option<Msaa>>,
    ambient: Option<GlobalAmbientLight>,
}

pub(crate) fn response_changed(current: &StandardMaterial, next: &StandardMaterial) -> bool {
    current.unlit != next.unlit
        || current.double_sided != next.double_sided
        || current.perceptual_roughness != next.perceptual_roughness
        || current.base_color_texture != next.base_color_texture
        || current.normal_map_texture != next.normal_map_texture
        || current.metallic_roughness_texture != next.metallic_roughness_texture
        || current.occlusion_texture != next.occlusion_texture
}

pub(crate) struct RemasterRenderingPlugin;

impl Plugin for RemasterRenderingPlugin {
    fn build(&self, app: &mut App) {
        if app.get_sub_app(RenderApp).is_some() {
            app.add_plugins(crate::afterglow::AfterglowPlugin);
            material_maps::install(app);
            surface_audit::watch::<StandardMaterial>(app, "world", |m| m);
        }
        app.init_resource::<RemasterRenderingSettings>()
            .init_resource::<RemasterSurfaceRegistry>()
            .init_resource::<OriginalRasterState>()
            .add_systems(PostStartup, apply_remaster_rendering)
            .add_systems(Update, apply_remaster_rendering);
    }

    fn finish(&self, app: &mut App) {
        let Some(render_app) = app.get_sub_app(RenderApp) else {
            return;
        };
        let Some(device) = render_app.world().get_resource::<RenderDevice>() else {
            return;
        };
        let storage = device.limits().max_storage_textures_per_shader_stage;
        info!(
            "modern raster GPU storage textures per shader stage: {storage} (Bevy VBAO requires >=5)"
        );
    }
}

fn apply_remaster_rendering(
    mut commands: Commands,
    settings: Res<RemasterRenderingSettings>,
    registry: Res<RemasterSurfaceRegistry>,
    sky: Option<Res<crate::sky_visual::SkyArt>>,
    mut original: ResMut<OriginalRasterState>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut lights: Query<(Entity, &mut DirectionalLight, &mut Transform)>,
    mut ambient: ResMut<GlobalAmbientLight>,
    cameras: Query<
        (
            Entity,
            Option<&Msaa>,
            Has<crate::presentation::FollowCamera>,
        ),
        With<Camera3d>,
    >,
) {
    if original.applied == Some(*settings)
        && !registry.is_changed()
        && !sky.as_ref().is_some_and(|s| s.is_changed())
    {
        return;
    }
    let lit = settings.modern_raster && settings.per_pixel_lighting;
    let contacts = settings.dynamic_shadows();
    let ao = lit && settings.ambient_occlusion;
    // Source material snapshots retain texture handles too. A released
    // generation must leave this disposable cache as well as the registry.
    original
        .materials
        .retain(|id, _| registry.lit.iter().any(|handle| handle.id() == *id));
    for handle in &registry.lit {
        let Some(mut material) = materials.get_mut(handle) else {
            continue;
        };
        let source = original
            .materials
            .entry(handle.id())
            .or_insert_with(|| material.clone());
        if lit {
            material.unlit = false;
            // The source camera has a negative X scale. It reverses screen
            // winding, so a GPU back face here is the source world front.
            // Keep the mesh's outward normal: two-sided lighting would flip
            // it away from the light/view on the visible side.
            material.double_sided = false;
            if !settings.stylized() {
                material.normal_map_texture = source.normal_map_texture.clone();
                material.metallic_roughness_texture = source.metallic_roughness_texture.clone();
                material.occlusion_texture = source.occlusion_texture.clone();
                material.perceptual_roughness = 0.85;
            } else {
                // Material maps carry absolute perceptual roughness.
                material.perceptual_roughness = 1.0;
            }
        } else {
            *material = source.clone();
        }
    }

    for (entity, mut light, mut pose) in &mut lights {
        let (source, rotation) = *original
            .sun
            .entry(entity)
            .or_insert((*light, pose.rotation));
        light.shadow_maps_enabled = if settings.modern_raster {
            settings.shadows
        } else {
            source.shadow_maps_enabled
        };
        light.contact_shadows_enabled = if settings.modern_raster {
            contacts
        } else {
            source.contact_shadows_enabled
        };
        (light.color, light.illuminance, pose.rotation) = if settings.stylized() {
            if sky
                .as_ref()
                .is_some_and(|sky| sky.outdoors() && sky.sunset_weight() == 0.)
            {
                (
                    Color::srgb(1.0, 0.95, 0.86),
                    9100.0,
                    crate::afterglow::sun_rotation(),
                )
            } else if sky.as_ref().is_some_and(|sky| sky.outdoors()) {
                (
                    Color::srgb(1.0, 0.73, 0.50),
                    10100.0,
                    crate::afterglow::sun_rotation(),
                )
            } else {
                // A broad warm skylight, broken up by the existing roof mesh.
                (
                    Color::srgb(1.0, 0.82, 0.64),
                    5600.0,
                    crate::afterglow::sun_rotation(),
                )
            }
        } else {
            (source.color, source.illuminance, rotation)
        };
    }
    let source_ambient = original.ambient.get_or_insert_with(|| ambient.clone());
    if lit {
        // The source textures include baked illumination. Bevy's default
        // ambient of 80 leaves their indirect side near black under PBR.
        ambient.brightness =
            f32::from(settings.ambient_brightness) * if settings.stylized() { 0.12 } else { 1.0 };
        ambient.color = if settings.stylized() {
            Color::srgb(0.73, 0.80, 1.0)
        } else {
            source_ambient.color
        };
    } else {
        *ambient = source_ambient.clone();
    }
    for (entity, msaa, main_view) in &cameras {
        let source = original
            .camera_msaa
            .entry(entity)
            .or_insert_with(|| msaa.copied());
        let mut camera = commands.entity(entity);
        if main_view {
            // Only bridge the last few centimetres at a contact. Long
            // screen-space rays also darken unrelated silhouettes.
            if contacts {
                camera.insert(ContactShadows {
                    length: if settings.stylized() { 0.12 } else { 0.04 },
                    thickness: if settings.stylized() { 0.028 } else { 0.02 },
                    ..default()
                });
            } else {
                camera.remove::<ContactShadows>();
            }
            // Afterglow and AO need normals and depth. Contact shadows
            // alone still need depth, even when both others are switched off.
            if settings.stylized() || ao {
                camera.insert((DepthPrepass, NormalPrepass));
            } else {
                camera.remove::<NormalPrepass>();
                if !contacts {
                    camera.remove::<DepthPrepass>();
                }
            }
        }
        if settings.modern_raster {
            let shadow_filter = if main_view && settings.stylized() && settings.temporal_aa {
                ShadowFilteringMethod::Temporal
            } else {
                ShadowFilteringMethod::Gaussian
            };
            camera.insert((Msaa::Off, shadow_filter));
            if main_view && settings.stylized() && settings.temporal_aa {
                camera.remove::<Smaa>();
            } else {
                camera.insert(Smaa::default());
            }
            if ao {
                // Bevy 0.20's VBAO shader is heavily based on Intel XeGTAO
                // v1.30. This is Bevy's adaptation, not an exact XeGTAO port.
                // A typical prop base is only 0.20 to 0.45 world units.
                // Keep the near-field horizon inside an arm's length.
                let occlusion = if main_view && settings.stylized() {
                    ScreenSpaceAmbientOcclusion {
                        radius: 0.37,
                        constant_object_thickness: 0.16,
                        ..default()
                    }
                } else {
                    ScreenSpaceAmbientOcclusion::default()
                };
                camera.insert(occlusion);
            } else {
                camera.remove::<ScreenSpaceAmbientOcclusion>();
            }
        } else {
            camera.remove::<(Smaa, ScreenSpaceAmbientOcclusion, ShadowFilteringMethod)>();
            if let Some(source) = *source {
                camera.insert(source);
            } else {
                camera.remove::<Msaa>();
            }
        }
    }
    if original.applied != Some(*settings) {
        info!(
            "raster presentation: modern={} per_pixel={} shadows={} contact_shadows={} Bevy-VBAO={} (XeGTAO-derived) ambient={} repacked_anisotropic_atlases={}",
            settings.modern_raster,
            lit,
            settings.modern_raster && settings.shadows,
            contacts,
            ao,
            if settings.modern_raster {
                settings.ambient_brightness
            } else {
                80
            },
            settings.modern_raster && settings.anisotropic_atlases,
        );
    }
    original.applied = Some(*settings);
}


