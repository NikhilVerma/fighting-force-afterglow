//! Live source layers for PC Stage FE's `0042f3b0` opening menu.
//!
//! This joins the original sky, font/logo, and ordinary map-model paths.
//! Supplemental scene parts and fighter bodies have separate render paths;
//! callers must use those before treating a later camera pose as a full menu.

use crate::pc_actor_packets::{emit_actor_polygons, ActorPolygon};
use crate::pc_asset_repository::AssetRepository;
use crate::pc_collision_math::sin;
use crate::pc_front_menu_draw::regular_layout_for_text;
use crate::pc_frontend_font_draw::gradient_text_packets;
use crate::pc_frontend_draw_queue::flush_front_queue;
use crate::pc_frontend_opening_frame::compose_opening_frame;
use crate::pc_frontend_render_requests::front_sky_initial_shade;
use crate::pc_frontend_logo_draw::logo_packet;
use crate::pc_frontend_mesh_tables::build_frontend_mesh_tables;
use crate::pc_frontend_runtime::{FrontCallback, FrontRuntimeFrame};
use crate::pc_frontend_scene::load_map_objects;
use crate::pc_frontend_scene_catalog::load_map_models;
use crate::pc_frontend_sky_fill::{default_menu_upper_fill, FrontSkyFill};
use crate::pc_frontend_selection_frame::FrontSelectionFrame;
use crate::pc_frontend_text::FrontendTextCatalog;
use crate::pc_hud_font::{FontDescriptor, GlyphPacket};
use crate::pc_level_data::pe_offset;
use crate::pc_live_mod_projector::project_live_mod;
use crate::pc_model_vertices::ModelVertexView;
use crate::pc_scene_draw_list::StageObject;
use crate::pc_scene_frame::StageSceneFrame;
use crate::pc_scene_model_callbacks::ModelSubmission;
use crate::pc_screen_clip::ClipViewport;
use crate::pc_stage_mesh_tables::StageMeshTables;
use crate::pc_stage_scene_resources::SceneModelCatalog;

pub struct FrontOpeningLayers {
    pub upper_fill: FrontSkyFill,
    /// Submission order before `00424aa0` inserts each item in a depth bin.
    pub glyphs: Vec<GlyphPacket>,
    pub map_polygons: Vec<ActorPolygon>,
}

pub struct FrontOpeningSource {
    exe: Vec<u8>,
    tables: StageMeshTables,
    map_models: SceneModelCatalog,
    map_count: usize,
    text: FrontendTextCatalog,
    sky_word: u16,
    font_base: usize,
    logo_base: usize,
    descriptors: Vec<FontDescriptor>,
}

fn read_i32(row: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(row[at..at + 4].try_into().unwrap())
}

fn read_i16(row: &[u8], at: usize) -> i16 {
    i16::from_le_bytes(row[at..at + 2].try_into().unwrap())
}

impl FrontOpeningSource {
    pub fn load(exe: &[u8], repository: &AssetRepository) -> Result<Self, String> {
        let tables = build_frontend_mesh_tables(repository)?;
        let map_models = load_map_models(repository, &tables.group_bases)?;
        let map_count = load_map_objects(repository, exe)?.len();
        let (language, _) = repository.read_wad("ENGLISH.WAD")?;
        let text = FrontendTextCatalog::from_language_wad(&language)?;
        let sky = repository.read_record("STAGEFE.WAD", "STGFE.PDT")?;
        let sky_word = u16::from_le_bytes(sky.region.get(0x20..0x22)
            .ok_or("short Stage FE sky PDT")?.try_into().unwrap());
        let base = |group: u8| -> Result<usize, String> {
            tables.group_bases.iter().find(|(id, _)| *id == group)
                .map(|(_, at)| *at).ok_or_else(|| format!("missing Stage FE PDT group {group}"))
        };
        let font_base = base(72)?;
        let logo_base = base(78)?;
        let descriptors = tables.descriptors.iter().zip(&tables.descriptor_sizes)
            .map(|(descriptor, size)| FontDescriptor {
                uv: descriptor.uv_bounds,
                width: size[0] as i16,
                height: size[1] as i16,
                flags: descriptor.flags as i16,
                page: descriptor.page,
            }).collect();
        Ok(Self { exe: exe.to_vec(), tables, map_models, map_count,
            text, sky_word, font_base, logo_base, descriptors })
    }

    pub fn depth_bins(&self) -> &[i16] { &self.tables.depth_bins }

    /// Compose the source-proved opening branch into the typed frame consumed
    /// by the native presenter. Bounded PC packet proof covers frames 13–18.
    pub fn compose(
        &self, frame: &FrontRuntimeFrame, view: ModelVertexView,
        background_scale: [f32; 2], capabilities: [u32; 2],
    ) -> Result<FrontSelectionFrame, String> {
        if capabilities != [0, 0] {
            return Err("Stage FE alternate render capability path is not joined".into());
        }
        let layers = self.layers(frame, view, background_scale)?;
        let queue = flush_front_queue(&layers.glyphs, &layers.map_polygons,
            self.depth_bins(), background_scale, view.bounds)?;
        compose_opening_frame(layers.upper_fill, queue,
            front_sky_initial_shade(capabilities[0], capabilities[1]))
            .map_err(str::to_string)
    }

    /// Generate only the paths proved by opening captures 13–18. Source
    /// model callbacks may add fighter/supplemental polygons at later poses;
    /// those are deliberately outside this layer producer.
    pub fn layers(
        &self, frame: &FrontRuntimeFrame, view: ModelVertexView,
        background_scale: [f32; 2],
    ) -> Result<FrontOpeningLayers, String> {
        if frame.drawn_callback != FrontCallback::MainMenu {
            return Err("opening source layers require the main-menu callback".into());
        }
        let upper_fill = default_menu_upper_fill(frame.camera.pitch,
            self.sky_word, background_scale, view.bounds)
            .ok_or("opening camera has no visible upper sky fill")?;
        let glyphs = self.glyphs(frame)?;
        let mut objects = Vec::with_capacity(self.map_count);
        let mut heading = Vec::with_capacity(self.map_count);
        let mut x_angle = Vec::with_capacity(self.map_count);
        let mut z_angle = Vec::with_capacity(self.map_count);
        for row in &frame.render_scene[..self.map_count] {
            objects.push(StageObject { model_id: read_i32(row, 0),
                position_fixed: [read_i32(row, 4), read_i32(row, 8), read_i32(row, 12)] });
            heading.push(read_i16(row, 0x10));
            x_angle.push(read_i16(row, 0x12));
            z_angle.push(read_i16(row, 0x14));
        }
        let scene = StageSceneFrame {
            snapshot_phase: vec![0; self.map_count],
            snapshot_heading: heading,
            snapshot_angle: x_angle,
            snapshot_alternate_angle: z_angle,
            objects,
            camera_fixed: frame.camera.position,
        };
        let clip = ClipViewport { right: view.bounds[0], bottom: view.bounds[1],
            depth_scale: view.depth_scale };
        let mut map_polygons = Vec::new();
        for (slot, object) in scene.objects.iter().enumerate() {
            let Some(geometry) = self.map_models.geometry(object.model_id) else { continue; };
            let submission = ModelSubmission { model_id: object.model_id,
                render_flags: 0, matrix: Vec::new(), light: 100 };
            let packet = project_live_mod(&self.exe, &scene, slot,
                [frame.camera.yaw, frame.camera.pitch], &submission, geometry, view)?;
            let polygons = emit_actor_polygons(&packet.faces, &packet.projected,
                &self.tables.descriptors, clip)?;
            if !matches!(object.model_id, 0x1c6..=0x1c8) && !polygons.is_empty() {
                return Err(format!("Stage FE supplemental scene callback for model {} needs live parts",
                    object.model_id));
            }
            map_polygons.extend(polygons);
        }
        Ok(FrontOpeningLayers { upper_fill, glyphs, map_polygons })
    }

    /// Shared `0042f3b0` logo and gradient text, also used after Options.
    pub fn glyphs(&self, frame: &FrontRuntimeFrame) -> Result<Vec<GlyphPacket>, String> {
        if frame.drawn_callback != FrontCallback::MainMenu {
            return Err("opening glyphs require main-menu callback".into());
        }
        let phase = usize::from(frame.menu_palette_input_phase
            .ok_or("opening frame lacks pre-callback menu tint phase")?);
        let selected = usize::try_from(frame.drawn_cursor)
            .map_err(|_| "negative Stage FE menu cursor")?;
        let options = self.text.two_control_options();
        let layout = regular_layout_for_text(&self.exe, &options, selected)?;
        let mut selected_palette = [0u8; 12];
        let phases = [phase, (phase + 0x200) & 0x7ff,
            phase.wrapping_sub(0x200) & 0x7ff,
            phase.wrapping_sub(0x400) & 0x7ff];
        for (band, index) in phases.into_iter().enumerate() {
            let value = (sin(&self.exe, index)? >> 11) as i8 as u8;
            selected_palette[band * 3..band * 3 + 3].fill(value);
        }
        let palette_at = pe_offset(&self.exe, 0x0046_c4b8)?;
        let ordinary_palette: [u8; 12] = self.exe.get(palette_at..palette_at + 12)
            .ok_or("short PC ordinary menu palette")?.try_into().unwrap();
        let mut glyphs = vec![logo_packet(96, 16,
            self.descriptors[self.logo_base], false)];
        for row in layout {
            let palette = if row.option == selected { selected_palette }
                else { ordinary_palette };
            glyphs.extend(gradient_text_packets(&self.exe, options[row.option],
                row.x, row.y, palette, self.font_base, false, &self.descriptors)?);
        }
        Ok(glyphs)
    }
}
