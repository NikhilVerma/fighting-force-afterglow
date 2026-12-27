//! Source-generated Stage FE character-selection draw path. The inputs are
//! live scheduler rows and original PC assets, never captured D3D packets.

use crate::pc_actor_packets::{emit_actor_polygons, ActorPolygon, LoadedActorFace};
use crate::pc_asset_repository::AssetRepository;
use crate::pc_character_projection::project_character;
use crate::pc_frontend_actor_draw::MenuActorDrawKind;
use crate::pc_frontend_character_catalog::{load_menu_fighters, MenuFighterModel};
use crate::pc_frontend_draw_queue::{
    flush_ordered_front_queue, FrontQueueInput, FrontSpriteSource,
};
use crate::pc_frontend_line_draw::{menu_line_packet, MenuLinePacket};
use crate::pc_frontend_mesh_tables::build_frontend_mesh_tables;
use crate::pc_front_options_draw::normal_english_ordered_packets;
use crate::pc_frontend_runtime::{FrontCallback, FrontRuntimeFrame};
use crate::pc_frontend_scene_catalog::load_frontend_models;
use crate::pc_frontend_scene_object_submissions::{
    helicopter_parts, police_car_parts, FrontendScenePart,
};
use crate::pc_frontend_selection_frame::{
    compose_selection_frame, compose_selection_frame_with_upper_fill_from_capabilities,
    compose_selection_frame_without_strip, FrontSelectionFrame,
};
use crate::pc_frontend_sky_fill::{default_menu_sky_strip, default_menu_upper_fill};
use crate::pc_frontend_text::FrontendTextCatalog;
use crate::pc_hud_font::{text_packets, FontDescriptor, GlyphPacket};
use crate::pc_hud_font_widths::original_font_widths;
use crate::pc_live_mod_projector::project_live_mod;
use crate::pc_menu_font::text_width;
use crate::pc_model_vertices::{convert_model, ModelVertexView};
use crate::pc_player_character::PcPlayerCharacter;
use crate::pc_scene_draw_list::StageObject;
use crate::pc_scene_frame::StageSceneFrame;
use crate::pc_scene_matrix::SceneMatrix;
use crate::pc_scene_model_callbacks::{MatrixCommand, ModelSubmission};
use crate::pc_screen_clip::{ClipViewport, ProjectedVertex};
use crate::pc_stage_mesh_tables::StageMeshTables;
use crate::pc_stage_scene_resources::SceneModelCatalog;
use crate::pc_terrain_descriptors::terrain_descriptors;
use crate::pc_terrain_draws::{terrain_draw_phases, NORMAL_TERRAIN_FLUSH_VERTICES};
use crate::pc_terrain_faces::{faces, map_tiles, TerrainCamera};
use crate::pc_terrain_packets::TerrainDescriptor;
use crate::pc_terrain_projection::{project_terrain_with_mode, terrain_matrix, TerrainColorMode};

fn i32_at(row: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(row[at..at + 4].try_into().unwrap())
}
fn i16_at(row: &[u8], at: usize) -> i16 {
    i16::from_le_bytes(row[at..at + 2].try_into().unwrap())
}

pub struct FrontSelectionSource {
    exe: Vec<u8>,
    tables: StageMeshTables,
    fighters: [MenuFighterModel; 4],
    scene_models: SceneModelCatalog,
    map_count: usize,
    tiles: [i16; 4096],
    text: FrontendTextCatalog,
    font_base: usize,
    descriptors: Vec<FontDescriptor>,
    sky_word: u16,
}

impl FrontSelectionSource {
    pub fn load(repository: &AssetRepository, exe: &[u8]) -> Result<Self, String> {
        let tables = build_frontend_mesh_tables(repository)?;
        let fighters = load_menu_fighters(repository, &tables.group_bases)?;
        let scene_models = load_frontend_models(repository, &tables.group_bases)?;
        let map_count = crate::pc_frontend_scene::load_map_objects(repository, exe)?.len();
        let mpd = repository.read_record("STAGEFE.WAD", "STGFE.MPD")?;
        let tiles =
            map_tiles(&mpd.region[..mpd.declared_len]).ok_or("short Stage FE terrain map")?;
        let (language, _) = repository.read_wad("ENGLISH.WAD")?;
        let text = FrontendTextCatalog::from_language_wad(&language)?;
        let font_base = tables
            .group_bases
            .iter()
            .find(|(id, _)| *id == 72)
            .ok_or("missing Stage FE GAMEFONT group")?
            .1;
        let descriptors = tables
            .descriptors
            .iter()
            .zip(&tables.descriptor_sizes)
            .map(|(base, size)| FontDescriptor {
                uv: base.uv_bounds,
                width: size[0] as i16,
                height: size[1] as i16,
                flags: base.flags as i16,
                page: base.page,
            })
            .collect();
        let sky = repository.read_record("STAGEFE.WAD", "STGFE.PDT")?;
        let sky_word = u16::from_le_bytes(
            sky.region
                .get(0x20..0x22)
                .ok_or("short Stage FE sky PDT")?
                .try_into()
                .unwrap(),
        );
        Ok(Self {
            exe: exe.to_vec(),
            tables,
            fighters,
            scene_models,
            map_count,
            tiles,
            text,
            font_base,
            descriptors,
            sky_word,
        })
    }

    fn glyphs(
        &self,
        frame: &FrontRuntimeFrame,
        player_count: usize,
    ) -> Result<Vec<GlyphPacket>, String> {
        if frame.callback_suppressed {
            return Ok(Vec::new());
        }
        if player_count != 1 {
            return Err("two-player selection text is not source-joined".into());
        }
        let title = self.text.selection_title(player_count)?;
        let chosen_slot = usize::try_from(frame.drawn_characters[0])
            .map_err(|_| "negative selected Stage FE actor slot")?;
        let actor = frame
            .render_actors
            .get(chosen_slot)
            .ok_or("selected Stage FE actor slot is outside render copy")?;
        let kind = usize::try_from(i16_at(actor, 0x34))
            .map_err(|_| "negative selected Stage FE fighter kind")?;
        let name = PcPlayerCharacter::from_index(kind)?
            .resources()
            .hud_name
            .as_bytes();
        let widths = original_font_widths(&self.exe)?;
        let mut packets = Vec::new();
        for (content, y) in [(title, 0x1c), (name, 0x32)] {
            let x = 0xa0 - (text_width(&self.exe, content)? >> 1);
            packets.extend(text_packets(
                content,
                x,
                y,
                self.font_base,
                false,
                &self.descriptors,
                &widths,
            )?);
        }
        Ok(packets)
    }

    fn actor_body(
        &self,
        frame: &FrontRuntimeFrame,
        slot: usize,
        viewport: ModelVertexView,
        clip: ClipViewport,
    ) -> Result<Vec<ActorPolygon>, String> {
        let actor = &frame.render_actors[slot];
        let pose = &frame.render_poses[slot];
        let kind = usize::try_from(i16_at(actor, 0x34)).map_err(|_| "negative fighter kind")?;
        let fighter = self
            .fighters
            .get(kind)
            .ok_or("invalid Stage FE fighter kind")?;
        let bones = i32_at(&fighter.ach, 24) as usize;
        let angles = (0..bones)
            .map(|bone| [0, 1, 2].map(|axis| i16_at(pose, 0x118 + bone * 6 + axis * 2)))
            .collect::<Vec<[i16; 3]>>();
        let fixed = [
            i32_at(actor, 0x28),
            i32_at(actor, 0x2c),
            i32_at(actor, 0x30),
        ];
        let camera = frame.camera.position;
        let mut matrix = SceneMatrix::identity();
        matrix.rotate_x(&self.exe, i32::from(frame.camera.pitch))?;
        matrix.rotate_y(&self.exe, i32::from(frame.camera.yaw))?;
        matrix.translate([
            fixed[0].wrapping_sub(camera[0]),
            fixed[1]
                .wrapping_add(PcPlayerCharacter::from_index(kind)?.render_height_fixed())
                .wrapping_sub(camera[1]),
            fixed[2].wrapping_sub(camera[2]),
        ]);
        matrix.rotate_y(
            &self.exe,
            i32::from(i16_at(actor, 0x38))
                .wrapping_mul(-32)
                .wrapping_add(0x8000),
        )?;
        matrix.translate([0, i32_at(actor, 0x10), i32_at(actor, 0x20)]);
        let view = ModelVertexView {
            matrix: matrix.0,
            light: 0,
            ..viewport
        };
        let rgb = [actor[0x9d], actor[0x9e], actor[0x9f]].map(|value| i32::from(value as i8));
        let body = project_character(&self.exe, &fighter.ach, 0, &angles, view, 1200.0, 3, rgb)?;
        let faces = fighter
            .faces
            .iter()
            .map(|face| LoadedActorFace {
                corners: face.vertices.map(|value| value as i16),
                flags: face.flags as i16,
                descriptor: face.descriptor,
            })
            .collect::<Vec<_>>();
        let projected = body
            .vertices
            .iter()
            .map(|v| ProjectedVertex::from_pc_words(v.words))
            .collect::<Vec<_>>();
        Ok(emit_actor_polygons(
            &faces,
            &projected,
            &self.tables.descriptors,
            clip,
        )?)
    }

    fn shadow(
        &self,
        frame: &FrontRuntimeFrame,
        call: &crate::pc_frontend_actor_draw::MenuActorDraw,
        model: u32,
        viewport: ModelVertexView,
        clip: ClipViewport,
    ) -> Result<Vec<ActorPolygon>, String> {
        let camera = frame.camera.position;
        let geometry = self
            .scene_models
            .geometry(model as i32)
            .ok_or("missing Stage FE shadow model")?;
        let position_fixed = [0, 1, 2].map(|i| call.translation[i].wrapping_add(camera[i]));
        let scene = StageSceneFrame {
            objects: vec![StageObject {
                model_id: model as i32,
                position_fixed,
            }],
            camera_fixed: camera,
            snapshot_phase: vec![0],
            snapshot_heading: vec![0],
            snapshot_angle: vec![0],
            snapshot_alternate_angle: vec![0],
        };
        let submission = ModelSubmission {
            model_id: model as i32,
            render_flags: 0,
            matrix: vec![MatrixCommand::RotateY(call.yaw)],
            light: 100,
        };
        let packet = project_live_mod(
            &self.exe,
            &scene,
            0,
            [frame.camera.yaw, frame.camera.pitch],
            &submission,
            geometry,
            viewport,
        )?;
        Ok(emit_actor_polygons(
            &packet.faces,
            &packet.projected,
            &self.tables.descriptors,
            clip,
        )?)
    }

    fn marker(
        &self,
        frame: &FrontRuntimeFrame,
        call: &crate::pc_frontend_actor_draw::MenuActorDraw,
        model: u32,
        viewport: ModelVertexView,
    ) -> Result<Vec<MenuLinePacket>, String> {
        let mesh = self
            .scene_models
            .geometry(model as i32)
            .ok_or("missing Stage FE selection target model")?;
        let mut matrix = SceneMatrix::identity();
        matrix.rotate_x(&self.exe, i32::from(frame.camera.pitch))?;
        matrix.rotate_y(&self.exe, i32::from(frame.camera.yaw))?;
        matrix.translate(call.translation);
        matrix.rotate_x(&self.exe, call.pitch)?;
        matrix.rotate_y(&self.exe, call.yaw)?;
        let view = ModelVertexView {
            matrix: matrix.0,
            ..viewport
        };
        let projected = convert_model(&mesh.vertices, view)
            .vertices
            .into_iter()
            .map(|v| ProjectedVertex::from_pc_words(v.words))
            .collect::<Vec<_>>();
        if projected.iter().all(|v| v.outcode & 0x03 != 0)
            || projected.iter().all(|v| v.outcode & 0x0c != 0)
            || projected.iter().all(|v| v.outcode & 0x10 != 0)
        {
            return Ok(Vec::new());
        }
        let rows = mesh
            .faces
            .iter()
            .map(|face| menu_line_packet(face, &projected, 0, 0x1a))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows.into_iter().flatten().collect())
    }

    pub fn compose(
        &self,
        frame: &FrontRuntimeFrame,
        player_count: usize,
        viewport: ModelVertexView,
        background_scale: [f32; 2],
        capabilities: [u32; 2],
    ) -> Result<FrontSelectionFrame, String> {
        self.compose_inner(frame, Some(player_count), None, viewport, background_scale, capabilities)
    }

    pub fn compose_options(
        &self, frame: &FrontRuntimeFrame, viewport: ModelVertexView,
        background_scale: [f32; 2], capabilities: [u32; 2],
    ) -> Result<FrontSelectionFrame, String> {
        self.compose_inner(frame, None, None, viewport, background_scale, capabilities)
    }

    pub fn compose_returned_menu(
        &self, frame: &FrontRuntimeFrame, opening_glyphs: Vec<GlyphPacket>,
        viewport: ModelVertexView, background_scale: [f32; 2],
        capabilities: [u32; 2],
    ) -> Result<FrontSelectionFrame, String> {
        self.compose_inner(frame, None, Some(opening_glyphs), viewport,
            background_scale, capabilities)
    }

    fn compose_inner(
        &self, frame: &FrontRuntimeFrame, player_count: Option<usize>,
        opening_glyphs: Option<Vec<GlyphPacket>>,
        viewport: ModelVertexView, background_scale: [f32; 2],
        capabilities: [u32; 2],
    ) -> Result<FrontSelectionFrame, String> {
        let returned_menu = opening_glyphs.is_some();
        if (player_count.is_some() && frame.drawn_callback != FrontCallback::CharacterSelection)
            || (player_count.is_none() && !returned_menu && frame.drawn_callback != FrontCallback::Options)
            || (returned_menu && frame.drawn_callback != FrontCallback::MainMenu) {
            return Err("Stage FE source renderer has wrong callback".into());
        }
        if capabilities != [0, 0] {
            return Err("Stage FE alternate render capability path is not joined".into());
        }
        let camera = frame.camera.position;
        let angles = [frame.camera.yaw, frame.camera.pitch];
        // `00447a10` uses the upper fill alone on the main-menu callback.
        let sky = if returned_menu { None } else { default_menu_sky_strip(
            camera[0], angles[0], angles[1], background_scale, viewport.bounds,
        ) };
        let matrix = terrain_matrix(&self.exe, angles, camera)?;
        let terrain_view = ModelVertexView {
            matrix: matrix.0,
            light: 0,
            ..viewport
        };
        let projected =
            project_terrain_with_mode(terrain_view, 0.0, 0, TerrainColorMode::StageZeroWhite)
                .into_iter()
                .map(|v| ProjectedVertex::from_pc_words(v.words))
                .collect::<Vec<_>>();
        let faces = faces(
            &self.tiles,
            TerrainCamera {
                x_fixed: camera[0],
                z_fixed: camera[2],
                heading: angles[0],
                pitch: angles[1],
            },
            0,
        );
        let descriptors = terrain_descriptors()
            .into_iter()
            .map(|d| TerrainDescriptor {
                uv_bounds: d.uv_bounds,
                page: d.page,
            })
            .collect::<Vec<_>>();
        let clip = ClipViewport {
            right: viewport.bounds[0],
            bottom: viewport.bounds[1],
            depth_scale: viewport.depth_scale,
        };
        let terrain = terrain_draw_phases(
            &faces,
            &projected,
            &descriptors,
            clip,
            NORMAL_TERRAIN_FLUSH_VERTICES,
        )?;
        let (glyphs, options_packets) = if let Some(glyphs) = opening_glyphs {
            (glyphs, Vec::new())
        } else if let Some(player_count) = player_count {
            (self.glyphs(frame, player_count)?, Vec::new())
        } else {
            (Vec::new(), normal_english_ordered_packets(&self.exe, &self.text,
                frame.drawn_options.as_ref().ok_or("Options frame lacks drawn state")?,
                frame.options_palette_input_phase.ok_or("Options frame lacks tint phase")?,
                self.font_base, &self.descriptors)?)
        };
        let mut actor = vec![Vec::new(); 4];
        let mut shadow = vec![Vec::new(); 4];
        let mut marker = vec![Vec::new(); 4];
        for slot in 0..4 {
            actor[slot] = self.actor_body(frame, slot, viewport, clip)?;
        }
        for call in &frame.actor_calls {
            let slot = call.actor as usize;
            match call.kind {
                MenuActorDrawKind::Shadow { model } => {
                    shadow[slot].extend(self.shadow(frame, call, model, viewport, clip)?)
                }
                MenuActorDrawKind::Selection { model, .. } => {
                    marker[slot].extend(self.marker(frame, call, model, viewport)?)
                }
                MenuActorDrawKind::Body { .. } => {}
            }
        }
        let mut scene = StageSceneFrame {
            objects: Vec::new(),
            camera_fixed: camera,
            snapshot_phase: vec![0; self.map_count],
            snapshot_heading: Vec::new(),
            snapshot_angle: Vec::new(),
            snapshot_alternate_angle: Vec::new(),
        };
        for row in &frame.render_scene[..self.map_count] {
            scene.objects.push(StageObject {
                model_id: i32_at(row, 0),
                position_fixed: [i32_at(row, 4), i32_at(row, 8), i32_at(row, 12)],
            });
            scene.snapshot_heading.push(i16_at(row, 0x10));
            scene.snapshot_angle.push(i16_at(row, 0x12));
            scene.snapshot_alternate_angle.push(i16_at(row, 0x14));
        }
        let mut scene_polygons = vec![Vec::new(); self.map_count];
        for (slot, object) in scene.objects.iter().enumerate() {
            let heading = scene.snapshot_heading[slot];
            let parts: Vec<FrontendScenePart> = match object.model_id {
                0x341 => helicopter_parts(
                    object.position_fixed[1],
                    heading,
                    scene.snapshot_angle[slot],
                    scene.snapshot_alternate_angle[slot],
                    frame.frame_counter,
                    100,
                ),
                0x343 | 0x344 => police_car_parts(
                    object.model_id,
                    object.position_fixed[1],
                    heading,
                    0,
                    0,
                    frame.frame_counter,
                    100,
                ),
                0x1c6..=0x1c8 => vec![FrontendScenePart {
                    model: ModelSubmission {
                        model_id: object.model_id,
                        render_flags: 0,
                        matrix: Vec::new(),
                        light: 100,
                    },
                    return_site: 0x0040_9737,
                }],
                _ => Vec::new(),
            };
            for part in parts {
                let Some(geometry) = self.scene_models.geometry(part.model.model_id) else {
                    continue;
                };
                let packet = project_live_mod(
                    &self.exe,
                    &scene,
                    slot,
                    angles,
                    &part.model,
                    geometry,
                    viewport,
                )?;
                scene_polygons[slot].extend(emit_actor_polygons(
                    &packet.faces,
                    &packet.projected,
                    &self.tables.descriptors,
                    clip,
                )?);
            }
        }
        let mut inputs = Vec::new();
        inputs.extend(glyphs.iter().enumerate().map(|(index, glyph)|
            FrontQueueInput::Glyph(glyph,
                if returned_menu && index == 0 { FrontSpriteSource::LogoType6 }
                else if returned_menu && index > 0 {
                    FrontSpriteSource::GradientType8
                } else { FrontSpriteSource::OrdinaryType6 })));
        inputs.extend(options_packets.iter().map(|(glyph, source)|
            FrontQueueInput::Glyph(glyph, *source)));
        for slot in 0..4 {
            inputs.extend(actor[slot].iter().map(FrontQueueInput::Polygon));
            inputs.extend(shadow[slot].iter().map(FrontQueueInput::Polygon));
            inputs.extend(marker[slot].iter().map(FrontQueueInput::Line));
        }
        for part in &scene_polygons {
            inputs.extend(part.iter().map(FrontQueueInput::Polygon));
        }
        let queue = flush_ordered_front_queue(
            &inputs,
            &self.tables.depth_bins,
            background_scale,
            viewport.bounds,
        )?;
        let upper =
            default_menu_upper_fill(angles[1], self.sky_word, background_scale, viewport.bounds);
        match (upper, sky) {
            (Some(upper), Some(sky)) => compose_selection_frame_with_upper_fill_from_capabilities(
                upper,
                sky,
                terrain,
                queue,
                capabilities[0],
                capabilities[1],
            )
            .map_err(str::to_string),
            (None, Some(sky)) => {
                compose_selection_frame(sky, terrain, queue).map_err(str::to_string)
            }
            (upper, None) => compose_selection_frame_without_strip(
                upper,
                terrain,
                queue,
                capabilities[0],
                capabilities[1],
            )
            .map_err(str::to_string),
        }
    }
}
