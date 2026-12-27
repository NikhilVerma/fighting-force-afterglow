//! Source-selected first-stage object submissions through PC 00426de0.
//!
//! The visibility result belongs to 004020e0 and is passed in explicitly.
//! Model records and descriptor bases are resolved by SceneModelCatalog.

use crate::pc_live_mod_projector::{project_live_mod, LiveModPacket};
use crate::pc_model_vertices::{ModelVertexView, PolygonPath};
use crate::pc_model_vertices_mode1::{convert_model_with_color_mode, ModelColorMode};
use crate::pc_rng::PcRng;
use crate::pc_scene_callback_inputs::{facing_player_y_angle, final_car_motion};
use crate::pc_scene_frame::StageSceneFrame;
use crate::pc_scene_matrix::SceneMatrix;
use crate::pc_scene_model_callbacks::{
    submit_models, CallbackKind, ObjectAngles, SceneCallbackContext,
};
use crate::pc_stage_scene_resources::SceneModelCatalog;
use crate::pc_screen_clip::ProjectedVertex;

#[derive(Clone, Copy)]
pub struct SceneRenderInput {
    pub callback: CallbackKind,
    pub visible: bool,
}

pub struct SceneRenderResult {
    pub packets: Vec<LiveModPacket>,
    pub rng_after: u32,
    pub light_after: u32,
}

pub fn render_stage_scene(
    exe: &[u8], frame: &mut StageSceneFrame, catalog: &SceneModelCatalog,
    inputs: &[SceneRenderInput], camera_angles: [i16; 2],
    stage_state: i32, global_frame: i32, player_xz_fixed: [i32; 2],
    viewport: ModelVertexView, shade_start: f32, shade_shift: u8,
    rng: &mut PcRng, initial_light: u32, color_mode: ModelColorMode,
) -> Result<SceneRenderResult, String> {
    if inputs.len() < frame.objects.len() { return Err("missing callback inputs".into()); }
    let mut light = initial_light;
    let mut packets = Vec::new();
    for slot in 0..frame.objects.len() {
        let object = frame.objects[slot];
        if object.model_id < 0x37 { break; }
        // PC 00443990 checks the object model pointer before calling a callback.
        if catalog.geometry(object.model_id).is_none() { continue; }
        let callback = inputs[slot].callback;
        let base_matrix = SceneMatrix::stage_object(
            exe, camera_angles, frame.camera_fixed, object.position_fixed, None,
        ).map_err(str::to_string)?;
        let phase_offset = if callback == CallbackKind::Animated {
            let rng_phase = if global_frame < 2 { rng.next_word() as u16 } else { 0 };
            frame.apply_animated_phase(exe, slot, global_frame, rng_phase)?
        } else { 0 };
        let facing = if callback == CallbackKind::PlayerFacing && inputs[slot].visible {
            let heading = facing_player_y_angle(
                exe, object.position_fixed[0], object.position_fixed[2],
                player_xz_fixed[0], player_xz_fixed[1],
            )?;
            frame.apply_player_facing_heading(slot, heading)?;
            heading
        } else { 0 };
        // The first-level source route leaves object +0x1c zero from map
        // initialization through this callback. StageWorld does not yet own
        // that field; keep the verified route value explicit at this boundary.
        let (final_car_vertical_fixed, final_car_turn) = if callback == CallbackKind::FinalCar {
            final_car_motion(exe, 0)?
        } else { (0, 0) };
        let context = SceneCallbackContext {
            stage_state, camera_heading: i32::from(camera_angles[0]),
            visible: inputs[slot].visible,
            camera_depth_fixed: (f64::from(base_matrix.0[2][3]) * 65536.0) as i32,
            initial_light: light,
            animated_z_offset_fixed: phase_offset,
            facing_player_y_angle: facing,
            final_car_vertical_fixed, final_car_turn,
        };
        let angles = ObjectAngles {
            y: frame.snapshot_heading[slot],
            x: frame.snapshot_angle[slot],
            z: frame.snapshot_alternate_angle[slot],
        };
        for (submission_index, mut submission) in submit_models(callback, object.model_id, angles, context)
            .into_iter().enumerate() {
            if submission_index > 0 { submission.light = light; }
            let geometry = catalog.geometry(submission.model_id)
                .ok_or_else(|| format!("unresolved PC model {}", submission.model_id))?;
            let mut packet = project_live_mod(
                exe, frame, slot, camera_angles, &submission, geometry, viewport,
            )?;
            let mut mode1_view = viewport;
            mode1_view.matrix = packet.matrix.0;
            mode1_view.light = submission.light as i32;
            let mode1 = convert_model_with_color_mode(
                &geometry.vertices, mode1_view, shade_start, shade_shift,
                submission.render_flags, color_mode,
            );
            packet.polygon_path = mode1.polygon_path;
            packet.projected = mode1.vertices.into_iter()
                .map(|vertex| ProjectedVertex::from_pc_words(vertex.words)).collect();
            // 00426de0 resets 00c689ec only after a nonculled face path.
            light = if packet.polygon_path == PolygonPath::Culled {
                submission.light
            } else { 100 };
            packets.push(packet);
        }
    }
    Ok(SceneRenderResult { packets, rng_after: rng.state(), light_after: light })
}
