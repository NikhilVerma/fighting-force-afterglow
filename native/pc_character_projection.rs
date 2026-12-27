//! PC 00427180 ACH vertex projection after its source joint-command traversal.

use crate::pc_model_vertices::{ModelVertexRecord, ModelVertexView, PolygonPath};
use crate::pc_pose_joints::joint_matrices_from_render_matrix;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedCharacter {
    pub vertices: Vec<ModelVertexRecord>,
    pub polygon_path: PolygonPath,
}

fn word(data: &[u8], at: usize) -> Result<usize, String> {
    let bytes: [u8; 4] = data.get(at..at + 4).ok_or("short ACH header")?
        .try_into().map_err(|_| "short ACH header")?;
    Ok(u32::from_le_bytes(bytes) as usize)
}

/// 427180's packed diffuse ARGB and additive RGB from signed lighting arguments.
pub fn draw_color_words(rgb: [i32; 3]) -> (u32, u32) {
    // 00427180 maps nonpositive signed color arguments to a diffuse channel
    // of 0xfe + value*2; positive values enter the specular channel instead.
    let diffuse_component = |value: i32| -> u32 {
        if value <= 0 { ((value.wrapping_mul(2) + 0xfe) & 0xff) as u32 }
        else { 0xff }
    };
    let specular_component = |value: i32| -> u32 {
        if value <= 0 { 0 } else { ((value >> 1) & 0xff) as u32 }
    };
    let diffuse = 0xff00_0000u32 | (diffuse_component(rgb[0]) << 16)
        | (diffuse_component(rgb[1]) << 8) | diffuse_component(rgb[2]);
    let additive = (specular_component(rgb[0]) << 16)
        | (specular_component(rgb[1]) << 8) | specular_component(rgb[2]);
    (diffuse, additive)
}

/// `rgb` contains the signed 32-bit arguments passed to 00427180, before its
/// depth fade conversion. `view.matrix` is the current PC render matrix.
pub fn project_character(
    exe: &[u8], ach: &[u8], root_word: i32, angles: &[[i16; 3]],
    view: ModelVertexView, shade_start: f32, shade_shift: u8, rgb: [i32; 3],
) -> Result<ProjectedCharacter, String> {
    let joint_count = word(ach, 32)?;
    let vertex_count = word(ach, 8)?;
    let vertex_start = 4usize.checked_add(word(ach, 4)?).ok_or("ACH vertex offset overflow")?;
    let matrices = joint_matrices_from_render_matrix(
        exe, ach, root_word, angles, view.matrix)?;
    if joint_count != matrices.len() { return Err("ACH joint count mismatch".into()); }
    let counts: Vec<usize> = (0..joint_count)
        .map(|i| word(ach, 36 + i * 4)).collect::<Result<_, _>>()?;
    if counts.iter().sum::<usize>() != vertex_count {
        return Err("ACH vertex groups do not cover vertex count".into());
    }
    let vertex_end = vertex_count.checked_mul(8)
        .and_then(|bytes| vertex_start.checked_add(bytes))
        .ok_or("ACH vertex array size overflow")?;
    if ach.get(vertex_start..vertex_end).is_none() {
        return Err("short ACH vertex array".into());
    }
    let (diffuse, specular_rgb) = draw_color_words(rgb);
    let mut vertices = Vec::with_capacity(vertex_count);
    let mut horizontal_out = 0usize;
    let mut vertical_out = 0usize;
    let mut depth_out = 0usize;
    for (matrix, count) in matrices.iter().zip(counts) {
        for _ in 0..count {
            let at = vertex_start + vertices.len() * 8;
            let component = |axis: usize| -> f64 {
                i16::from_le_bytes(ach[at + axis * 2..at + axis * 2 + 2]
                    .try_into().unwrap()) as f64
            };
            let point = [component(0), component(1), component(2)];
            let depth = (point[1] * f64::from(matrix[2][1])
                + point[0] * f64::from(matrix[2][0])
                + point[2] * f64::from(matrix[2][2])
                + f64::from(matrix[2][3])) as f32;
            let mut words = [0i32; 8];
            if depth <= view.near || depth >= view.far {
                words[7] = 0x10;
                depth_out += 1;
            } else {
                let fade = if depth <= shade_start { 0 }
                    else { ((depth - shade_start) as i32 >> (shade_shift & 31)).clamp(0, 254) };
                words[5] = diffuse as i32;
                words[6] = (((255 - fade) as u32) << 24 | specular_rgb) as i32;
                let inverse = f64::from(view.reciprocal_scale) / f64::from(depth);
                words[2] = ((f64::from(depth) * f64::from(view.depth_scale)) as f32).to_bits() as i32;
                words[4] = (inverse as f32).to_bits() as i32;
                let camera_x = point[1] * f64::from(matrix[0][1])
                    + point[2] * f64::from(matrix[0][2])
                    + point[0] * f64::from(matrix[0][0])
                    + f64::from(matrix[0][3]);
                let camera_y = point[1] * f64::from(matrix[1][1])
                    + point[2] * f64::from(matrix[1][2])
                    + point[0] * f64::from(matrix[1][0])
                    + f64::from(matrix[1][3]);
                let sx = f64::from(view.scale[0]) * inverse * camera_x + f64::from(view.center[0]);
                let sy = f64::from(view.scale[1]) * inverse * camera_y + f64::from(view.center[1]);
                words[0] = (sx as f32).to_bits() as i32;
                words[1] = (sy as f32).to_bits() as i32;
                if sx as f32 >= view.bounds[0] { words[7] |= 1; horizontal_out += 1; }
                else if (sx as f32) < 0.0 { words[7] |= 2; horizontal_out += 1; }
                if sy as f32 >= view.bounds[1] { words[7] |= 4; vertical_out += 1; }
                else if (sy as f32) < 0.0 { words[7] |= 8; vertical_out += 1; }
            }
            vertices.push(ModelVertexRecord { words });
        }
    }
    let polygon_path = if horizontal_out == vertex_count || vertical_out == vertex_count
        || depth_out == vertex_count { PolygonPath::Culled }
        else if horizontal_out + vertical_out == 0 { PolygonPath::Unclipped }
        else { PolygonPath::Clipped };
    Ok(ProjectedCharacter { vertices, polygon_path })
}
