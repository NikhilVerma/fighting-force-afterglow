//! Stage FE vehicle submissions from PC `0041f980` and `0041fa60`.
//!
//! The scene traversal supplies the object translation and initial X half-turn.
//! These callbacks add their own rotations, child models, and ground shadows.

use crate::pc_scene_model_callbacks::{MatrixCommand, ModelSubmission};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FrontendScenePart {
    pub model: ModelSubmission,
    /// PC callback-local model return site, for original trace comparison.
    pub return_site: u32,
}

fn part(model_id: i32, render_flags: i32, matrix: Vec<MatrixCommand>,
        light: u32, return_site: u32) -> FrontendScenePart {
    FrontendScenePart {
        model: ModelSubmission { model_id, render_flags, matrix, light },
        return_site,
    }
}

/// `0041c330` initializes these two object headings after `STGFE.MPD` loads.
pub fn initial_heading(model_id: i32) -> i16 {
    match model_id {
        0x343 => 0x2000,
        0x344 => 0xd000u16 as i16,
        _ => 0,
    }
}

/// `0041f980`: helicopter body, animated rotor, then height-offset shadow.
/// The negative-Y guard applies to the live render-copy object record.
pub fn helicopter_parts(y_fixed: i32, heading: i16, x_angle: i16,
                        z_angle: i16, frame: u32, incoming_light: u32)
                        -> Vec<FrontendScenePart> {
    if y_fixed <= -0x2000_0000 { return Vec::new(); }
    let mut matrix = vec![MatrixCommand::RotateY(i32::from(heading))];
    if z_angle != 0 { matrix.push(MatrixCommand::RotateZ(i32::from(z_angle))); }
    matrix.push(MatrixCommand::RotateX(i32::from(x_angle).wrapping_add(0x1000)));
    let body = part(0x341, 0, matrix.clone(), incoming_light, 0x0041_f9ea);
    matrix.push(MatrixCommand::RotateY((frame as i32).wrapping_shl(12)));
    let rotor = part(0x234, 0, matrix, incoming_light, 0x0041_fa0f);
    let shadow = part(0x342, 0,
        vec![MatrixCommand::Translate([0, y_fixed, 0]),
             MatrixCommand::RotateY(i32::from(heading))],
        100, 0x0044_b82e);
    vec![body, rotor, shadow]
}

/// `0041fa60`: one police car body, three frame-phased lights if enabled,
/// then a ground shadow. A light is absent when its phase is 6 or higher.
pub fn police_car_parts(model_id: i32, y_fixed: i32, heading: i16,
                        x_angle: i16, z_angle: i16, frame: u32,
                        incoming_light: u32) -> Vec<FrontendScenePart> {
    if !matches!(model_id, 0x343 | 0x344) { return Vec::new(); }
    let mut matrix = vec![MatrixCommand::RotateY(i32::from(heading))];
    if z_angle != 0 { matrix.push(MatrixCommand::RotateZ(i32::from(z_angle))); }
    if x_angle != 0 { matrix.push(MatrixCommand::RotateX(0x1000)); }
    let mut result = vec![part(model_id, 0, matrix.clone(), incoming_light,
                                0x0041_fab7)];
    let phase = ((frame as i32 - if model_id == 0x344 { 13 } else { 0 }) & 31) as u32;
    let phases = [phase, (phase + 8) & 31, phase.wrapping_sub(16) & 31];
    for (index, phase) in phases.into_iter().enumerate() {
        matrix.push(MatrixCommand::Translate(if index == 0 {
            [-0x400000, 0xf80000, 0]
        } else {
            [0x400000, 0, 0]
        }));
        let model_id = match phase {
            0..=1 => 0x348,
            2..=3 => 0x347,
            4..=5 => 0x346,
            _ => continue,
        };
        let return_site = match index {
            0 => 0x0041_fb34,
            1 => 0x0041_fb89,
            _ => 0x0041_fbde,
        };
        result.push(part(model_id, -256, matrix.clone(), incoming_light, return_site));
    }
    result.push(part(0x345, 0,
        vec![MatrixCommand::Translate([0, y_fixed, 0]),
             MatrixCommand::RotateY(i32::from(heading))],
        100, 0x0044_b82e));
    result
}
