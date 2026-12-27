//! Live stage MOD projection at the PC 00443990 -> 00426de0 boundary.
//!
//! The caller resolves original or overridden MOD data and callback submissions.
//! This layer only applies the PC matrix commands and projects the loaded mesh.

use crate::pc_actor_packets::LoadedActorFace;
use crate::pc_live_scene_render_adapter::ScenePacketInput;
use crate::pc_mod_faces::ModGeometry;
use crate::pc_model_vertices::{convert_model_with_depth_bias, ModelVertexView, PolygonPath};
use crate::pc_scene_frame::StageSceneFrame;
use crate::pc_scene_matrix::SceneMatrix;
use crate::pc_scene_model_callbacks::{MatrixCommand, ModelSubmission};
use crate::pc_screen_clip::ProjectedVertex;

pub struct LiveModPacket {
    pub slot: usize,
    pub model_id: i32,
    pub render_flags: i32,
    pub matrix: SceneMatrix,
    pub polygon_path: PolygonPath,
    pub faces: Vec<LoadedActorFace>,
    pub projected: Vec<ProjectedVertex>,
}

impl LiveModPacket {
    pub fn as_scene_packet(&self) -> ScenePacketInput<'_> {
        ScenePacketInput {
            slot: self.slot,
            faces: &self.faces,
            projected: &self.projected,
        }
    }
}

/// Apply the same sine table and post-multiply order as PC 00401ce0/004012f0.
fn rotate_z(matrix: &mut SceneMatrix, exe: &[u8], angle: i32) -> Result<(), String> {
    matrix.rotate_z(exe,angle).map_err(str::to_string)
}

pub fn project_live_mod(
    exe: &[u8], frame: &StageSceneFrame, slot: usize,
    camera_angles: [i16; 2], submission: &ModelSubmission,
    geometry: &ModGeometry, mut viewport: ModelVertexView,
) -> Result<LiveModPacket, String> {
    let object = frame.objects.get(slot).ok_or("scene slot outside frame")?;
    if object.model_id < 0x37 { return Err("scene slot is past PC traversal sentinel".into()); }
    if frame.objects[..slot].iter().any(|prior| prior.model_id < 0x37) {
        return Err("scene slot is past PC traversal sentinel".into());
    }
    let mut matrix = SceneMatrix::stage_object(
        exe, camera_angles, frame.camera_fixed, object.position_fixed, None,
    ).map_err(str::to_string)?;
    for command in &submission.matrix {
        match *command {
            MatrixCommand::RotateX(angle) => matrix.rotate_x(exe, angle).map_err(str::to_string)?,
            MatrixCommand::RotateY(angle) => matrix.rotate_y(exe, angle).map_err(str::to_string)?,
            MatrixCommand::RotateZ(angle) => rotate_z(&mut matrix, exe, angle)?,
            MatrixCommand::Translate(xyz) => matrix.translate(xyz),
        }
    }
    let faces = geometry.faces.iter().map(|face| {
        if face.line { return Err("MOD line face needs the separate PC line path".to_string()); }
        Ok(LoadedActorFace {
            corners: face.indices.map(|index| index as i16),
            flags: face.flags as i16,
            descriptor: face.descriptor_index,
        })
    }).collect::<Result<Vec<_>, _>>()?;
    viewport.matrix = matrix.0;
    viewport.light = submission.light as i32;
    let converted = convert_model_with_depth_bias(&geometry.vertices, viewport, submission.render_flags);
    Ok(LiveModPacket {
        slot, model_id: submission.model_id, render_flags: submission.render_flags, matrix,
        polygon_path: converted.polygon_path,
        faces,
        projected: converted.vertices.into_iter()
            .map(|vertex| ProjectedVertex::from_pc_words(vertex.words)).collect(),
    })
}
