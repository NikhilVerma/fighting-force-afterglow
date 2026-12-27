//! Original screen-space sky packets drawn in a separate Bevy background pass.
use super::{camera_heading::CameraHeading, presentation::FollowCamera};
use crate::stage_catalog::StageId;
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
};
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository,
    pc_assets,
    pc_background_packet::{sky_horizon, stage_zero_sky},
};

const VIEW_WIDTH: f32 = 960.0;
const VIEW_HEIGHT: f32 = 600.0;

#[derive(Resource,Clone,PartialEq,Eq)]
pub struct SkyArt {
    pixels: Vec<u8>,
    warm_pixels: u32,
    open_sunset: bool,
    fill_color: u32,
    projection: SkyProjection,
    recipe: fighting_force_pc_core::pc_sky_recipe::Recipe,
    flat_color: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SkyProjection {
    CameraPitch,
    LiftOffset,
}

impl SkyArt {
    /// PC 447A10 also submits art for interior walls and the scrolling
    /// lift shaft. A flat PC fill can be either a room or open air.
    pub(crate) fn outdoors(&self) -> bool {
        use fighting_force_pc_core::pc_sky_recipe::Recipe;
        self.open_sunset || matches!(self.recipe, Recipe::Panorama | Recipe::Park { .. } | Recipe::Aircraft)
    }

    /// Palette statistic shared by the sun, sky and image-based lighting.
    /// A few warm pixels in the daylight terrain should not add drizzly
    /// pavement, a city skyline or sunset reflections to the whole scene.
    pub(crate) fn sunset_weight(&self) -> f32 {
        if self.open_sunset {
            return 1.;
        }
        if !self.outdoors() {
            return 0.;
        }
        let weight = self.warm_pixels as f32 * 8. / (self.pixels.len() / 4).max(1) as f32;
        if weight <= 0.02 { 0. } else { weight.min(1.) }
    }

    pub(super) fn rgba_pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn from_pc(repository: &AssetRepository) -> Result<Self, String> {
        Self::from_stage(repository, &StageId::parse("11")?)
    }

    pub fn from_stage(repository: &AssetRepository, stage: &StageId) -> Result<Self, String> {
        let index = stage
            .campaign_index()
            .ok_or("sky requires campaign identity")? as u8;
        // Native presentation deliberately has no distance-fog owner. This
        // chooses only optional sky branches; forced source fills remain.
        let recipe = fighting_force_pc_core::pc_sky_recipe::Recipe::for_campaign(index, false)?;
        let flat_color = if index == 19 { 0x001000 } else { 0 };
        if !recipe.textured() {
            return Ok(Self {
                pixels: Vec::new(),
                warm_pixels: 0,
                // Keep 00447a10's packet and clear colour. Only Afterglow
                // uses this authored sky when the PC supplies a flat fill.
                open_sunset: recipe == fighting_force_pc_core::pc_sky_recipe::Recipe::Flat
                    && include_str!("../../art/afterglow/flat-sunset.txt")
                        .lines()
                        .any(|line| line.trim() == stage.as_str()),
                fill_color: 0,
                projection: SkyProjection::CameraPitch,
                recipe,
                flat_color,
            });
        }
        let record = repository.read_record(
            &stage.stage_wad(),
            match stage.as_str() {
                // PC 00447fc0 explicitly reuses STG14.PDT as Stage 15 sky.
                "15" => "STG14.PDT".to_string(),
                // Stage 22 loader 00448020 binds the preceding sky palette.
                "22" => "STG21.PDT".to_string(),
                // PC 00448080/004480b0 share the park backdrop.
                "32A" | "32B" => "STG32.PDT".to_owned(),
                // PC 00448140 binds the inherited subway backdrop.
                "41" | "42" => "STG33A.PDT".to_owned(),
                // PC 004481a0 selects STG11's backdrop from STAGE51.WAD.
                "51" => "STG11.PDT".to_owned(),
                // PC 00448260 selects the preceding aircraft backdrop.
                "64" => "STG63.PDT".to_owned(),
                // PC 00448290 reuses the Stage62 backdrop.
                "65" | "67" => "STG62.PDT".to_owned(),
                // PC 004482c0 selects the Stage61 backdrop.
                "66" => "STG61.PDT".to_owned(),
                _ => stage.terrain_record("PDT"),
            }
            .as_str(),
        )?;
        let source = &record.region[..record.declared_len];
        let mut pixels = Vec::with_capacity(256 * 256 * 4);
        for start in [0x20, 0x10040] {
            let half = source
                .get(start..start + 0x10000)
                .ok_or_else(|| format!("short stage {} sky texture", stage.as_str()))?;
            for word in half.chunks_exact(2) {
                let mut rgba = pc_assets::pc_rgb555_rgba(u16::from_le_bytes([word[0], word[1]]));
                rgba[3] = 255;
                pixels.extend_from_slice(&rgba);
            }
        }
        let first = u16::from_le_bytes([source[0x20], source[0x21]]) as u32;
        let fill_color = ((first & 0x3e0 | (first & 0x1f) << 13) << 6) | ((first >> 7) & 0xf8);
        let warm_pixels = pixels
            .chunks_exact(4)
            .filter(|p| p[0] > 106 && p[0] as i32 - p[2] as i32 > 51)
            .count() as u32;
        Ok(Self {
            pixels,
            warm_pixels,
            open_sunset: false,
            fill_color,
            recipe,
            flat_color,
            projection: if stage.as_str() == "72" {
                SkyProjection::LiftOffset
            } else {
                SkyProjection::CameraPitch
            },
        })
    }

    ///Keep the existing enclosed-stage policy explicit.448320/448370
    ///also load71/73 terrain without429B10; availableSTG11 is not selected.
    pub fn optional_from_stage(
        repository: &AssetRepository,
        stage: &StageId,
    ) -> Result<Option<Self>, String> {
        Self::from_stage(repository, stage).map(Some)
    }
}

#[derive(Component)]
struct SkyBackdrop {
    heading: i16,
    pitch: i16,
    offset: Option<i32>,
}
#[derive(Component)]
struct LiftSkyLayer(fighting_force_pc_core::pc_stage72_sky::Layer);

#[derive(Component)]
struct SkyAttached;

/// A background pass has no world-camera projection or impact displacement.
#[derive(Component)]
pub(super) struct ScreenSpaceSkyCamera;

const SKY_LAYER: usize = 31;

pub struct SkyVisualPlugin;

impl Plugin for SkyVisualPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SkyPresentationState>()
            .add_systems(Update, (attach_sky, update_sky).chain().run_if(crate::stage_render_binding::ordinary_projection_active));
    }
}

fn sky_mesh(heading: i16, pitch: i16, fill_color: u32) -> Mesh {
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    let draws = stage_zero_sky(
        sky_horizon(pitch),
        heading,
        fill_color,
        [VIEW_WIDTH / 320.0, VIEW_HEIGHT / 240.0],
        [VIEW_WIDTH - 1.0, VIEW_HEIGHT - 1.0],
    );
    for draw in draws
        .into_iter()
        .filter(|draw| draw.texture_page == Some(17))
    {
        for triangle in [[0, 1, 2], [0, 2, 3]] {
            for corner in triangle {
                let vertex = draw.vertices[corner];
                // PC00446c60 submits screen pixels, not world positions.
                positions.push([
                    vertex.x - VIEW_WIDTH * 0.5,
                    VIEW_HEIGHT * 0.5 - vertex.y,
                    0.0,
                ]);
                uvs.push([vertex.u, vertex.v]);
            }
        }
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh
}

///Raw447840 packets are clipped by this native screen-space viewport. Keep
///the upper gradient before texture strips and the lower black mask after.
fn lift_sky_mesh(
    heading: i16,
    pitch: i16,
    offset: i32,
    fill_color: u32,
    layer: fighting_force_pc_core::pc_stage72_sky::Layer,
) -> Mesh {
    let packets = fighting_force_pc_core::pc_stage72_sky::packets(
        offset,
        sky_horizon(pitch),
        heading,
        fill_color,
        [VIEW_WIDTH / 320., VIEW_HEIGHT / 240.],
    );
    lift_packet_mesh(&packets, layer)
}
pub(crate) fn lift_packet_mesh(
    packets: &[fighting_force_pc_core::pc_stage72_sky::Packet],
    layer: fighting_force_pc_core::pc_stage72_sky::Layer,
) -> Mesh {
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    let mut colors = Vec::new();
    for packet in packets.iter().filter(|packet| packet.layer == layer) {
        for triangle in [[0, 1, 2], [0, 2, 3]] {
            for corner in triangle {
                let vertex = packet.vertices[corner];
                let color = vertex.diffuse;
                positions.push([
                    vertex.x - VIEW_WIDTH * 0.5,
                    VIEW_HEIGHT * 0.5 - vertex.y,
                    0.,
                ]);
                uvs.push([vertex.u, vertex.v]);
                colors.push(
                    Color::srgba_u8(
                        (color >> 16) as u8,
                        (color >> 8) as u8,
                        color as u8,
                        (color >> 24) as u8,
                    )
                    .to_linear()
                    .to_f32_array(),
                );
            }
        }
    }
    // A PC recipe may have no visible polygons above or below the horizon.
    // Keep the layer handle for later camera changes without submitting
    // an empty vertex buffer to the render world on every update.
    let usage = if positions.is_empty() {
        RenderAssetUsages::MAIN_WORLD
    } else {
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD
    };
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, usage);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh
}
/// One presentation accumulator, no animation/root or gameplay timer.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkyPresentationState {
    pub aircraft_scroll: i32,
}
pub fn reset_presentation(
    run: Res<crate::stage_flow::StageRun>,
    mut state: ResMut<SkyPresentationState>,
) {
    if !run.started {
        *state = SkyPresentationState::default();
    }
}
/// Scheduled once after the source camera tick in the existing fixed gameplay
/// chain. Pausing therefore holds scroll; unlocked Update only rebuilds meshes.
pub fn advance_presentation(
    art: Option<Res<SkyArt>>,
    heading: Res<CameraHeading>,
    mut state: ResMut<SkyPresentationState>,
) {
    if art
        .as_ref()
        .is_some_and(|a| a.recipe == fighting_force_pc_core::pc_sky_recipe::Recipe::Aircraft)
    {
        match heading.advance_aircraft_sky_scroll(state.aircraft_scroll) {
            Ok(value) => state.aircraft_scroll = value,
            Err(error) => error!("{error}"),
        }
    }
}
fn lift_offset(
    art: &SkyArt,
    motion: Option<&crate::stage72_motion::Stage72MotionHost>,
    scroll: Option<&SkyPresentationState>,
) -> Result<Option<i32>, String> {
    use fighting_force_pc_core::pc_sky_recipe::Recipe;
    match art.recipe {
        Recipe::Lift => motion
            .map(|h| Some(h.motion.environment_offset))
            .ok_or("Stage72 sky requires actual shared motion owner".into()),
        Recipe::Aircraft => scroll
            .map(|h| Some(h.aircraft_scroll))
            .ok_or("aircraft sky requires presentation scroll owner".into()),
        _ => Ok(None),
    }
}
fn recipe_packets(
    art: &SkyArt,
    heading: i16,
    pitch: i16,
    offset: Option<i32>,
) -> Vec<fighting_force_pc_core::pc_stage72_sky::Packet> {
    fighting_force_pc_core::pc_sky_recipe::packets(
        art.recipe,
        sky_horizon(pitch),
        heading,
        art.fill_color,
        art.flat_color,
        offset.unwrap_or(0),
        offset.unwrap_or(0),
        [VIEW_WIDTH / 320., VIEW_HEIGHT / 240.],
    )
}
fn layer_depth(art: &SkyArt, layer: fighting_force_pc_core::pc_stage72_sky::Layer) -> f32 {
    use fighting_force_pc_core::{pc_sky_recipe::Recipe, pc_stage72_sky::Layer};
    match (art.recipe, layer) {
        (_, Layer::Upper) => 0.,
        (Recipe::Aircraft, Layer::Lower) => 1.,
        (Recipe::Aircraft, Layer::Texture) => 2.,
        (_, Layer::Texture) => 1.,
        (_, Layer::Lower) => 2.,
    }
}

#[path="sky_binding.rs"]
mod binding;
pub(crate) use binding::{PreparedSkyRender,AdmittedSkyRender};
fn attach_sky(world:&mut World){binding::attach(world);}

fn update_sky(
    heading: Res<CameraHeading>,
    art: Option<Res<SkyArt>>,
    motion: Option<Res<crate::stage72_motion::Stage72MotionHost>>,
    scroll: Option<Res<SkyPresentationState>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut skies: Query<(&Mesh2d, &mut SkyBackdrop, Option<&LiftSkyLayer>, &mut Visibility)>,
) {
    let Some(art) = art else { return };
    let pose = heading.pose();
    let offset = match lift_offset(&art, motion.as_deref(), scroll.as_deref()) {
        Ok(value) => value,
        Err(error) => {
            error!("{error}");
            return;
        }
    };
    let mut packets = None;
    for (mesh, mut sky, layer, mut visibility) in &mut skies {
        if sky.heading == pose.yaw && sky.pitch == pose.pitch && sky.offset == offset {
            continue;
        }
        let Some(layer) = layer else {
            error!("sky surface has no source layer");
            continue;
        };
        let list = packets.get_or_insert_with(|| recipe_packets(&art, pose.yaw, pose.pitch, offset));
        let present = list.iter().any(|packet| packet.layer == layer.0);
        if present {
            let Some(mut asset) = meshes.get_mut(&mesh.0) else {continue};
            *asset = lift_packet_mesh(list, layer.0);
            visibility.set_if_neq(Visibility::Inherited);
        } else {
            // Hiding also covers transitions from a previously non-empty
            // packet list. The last geometry may stay cached on the GPU.
            visibility.set_if_neq(Visibility::Hidden);
        }
        sky.heading = pose.yaw;
        sky.pitch = pose.pitch;
        sky.offset = offset;
    }
}






