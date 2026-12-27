//! PC 00423ea0's 33x33 Stage 11 terrain grid projection.
use crate::pc_model_vertices::{ModelVertexRecord, ModelVertexView};
use crate::pc_scene_matrix::SceneMatrix;
use crate::pc_terrain_faces::window_offset;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerrainColorMode {
    DepthShaded,
    StageZeroWhite,
}

pub fn terrain_matrix(
    exe: &[u8],
    camera_angles: [i16; 2],
    camera_fixed: [i32; 3],
) -> Result<SceneMatrix, &'static str> {
    let [dx, dz] = window_offset(camera_angles[0], camera_angles[1]);
    let x = (camera_fixed[0] & 0x00ff_ffff) + (dx << 24);
    let z = (camera_fixed[2] & 0x00ff_ffff) + (dz << 24);
    let mut matrix = SceneMatrix::identity();
    matrix.rotate_x(exe, camera_angles[1] as i32)?;
    matrix.rotate_y(exe, camera_angles[0] as i32)?;
    matrix.translate([-x, camera_fixed[1].wrapping_neg(), -z]);
    Ok(matrix)
}

pub fn project_terrain(
    view: ModelVertexView,
    shade_start: f32,
    shade_shift: u8,
) -> Vec<ModelVertexRecord> {
    project_terrain_with_mode(
        view,
        shade_start,
        shade_shift,
        TerrainColorMode::DepthShaded,
    )
}

/// `00423ea0` writes white when both Stage 0 render-mode globals are zero.
/// Other stages keep its depth fade path.
pub fn project_terrain_with_mode(
    view: ModelVertexView,
    shade_start: f32,
    shade_shift: u8,
    color_mode: TerrainColorMode,
) -> Vec<ModelVertexRecord> {
    let m = view.matrix;
    let mut result = Vec::with_capacity(33 * 33);
    for row in 0..33 {
        let z = -4096.0_f64 + (row as f64) * 256.0;
        let depth_base = z * f64::from(m[2][2]) + f64::from(m[2][3]);
        let camera_x_base = z * f64::from(m[0][2]) + f64::from(m[0][3]);
        //423FD3 stores the row Y base to f32 before the inner loop.
        let camera_y_base = (z * f64::from(m[1][2]) + f64::from(m[1][3])) as f32 as f64;
        for col in 0..33 {
            let x = -4096.0_f64 + (col as f64) * 256.0;
            let depth = (x * f64::from(m[2][0]) + depth_base) as f32;
            let mut words = [0i32; 8];
            if depth <= view.near || depth >= view.far {
                words[7] = 0x10;
            } else {
                let fade = if color_mode == TerrainColorMode::DepthShaded && depth > shade_start {
                    ((depth - shade_start) as i32 >> (shade_shift & 31)).clamp(0, 255)
                } else {
                    0
                };
                let grey = (255 - fade) as u32;
                // PC 00423ea0 writes RGB alone in its depth branch; its
                // zero-mode white branch writes 0xffffffff.
                let alpha = if color_mode == TerrainColorMode::StageZeroWhite {
                    0xff00_0000
                } else {
                    0
                };
                words[5] = (alpha | (grey << 16) | (grey << 8) | grey) as i32;
                words[2] = 0x3f7f_ff58;
                let inverse = f64::from(view.reciprocal_scale) / f64::from(depth);
                words[4] = (inverse as f32).to_bits() as i32;
                let sx =
                    (x * f64::from(m[0][0]) + camera_x_base) * f64::from(view.scale[0]) * inverse
                        + f64::from(view.center[0]);
                let sy =
                    (x * f64::from(m[1][0]) + camera_y_base) * f64::from(view.scale[1]) * inverse
                        + f64::from(view.center[1]);
                words[0] = (sx as f32).to_bits() as i32;
                words[1] = (sy as f32).to_bits() as i32;
                if sx as f32 >= view.bounds[0] {
                    words[7] |= 1;
                } else if (sx as f32) < 0.0 {
                    words[7] |= 2;
                }
                if sy as f32 >= view.bounds[1] {
                    words[7] |= 4;
                } else if (sy as f32) < 0.0 {
                    words[7] |= 8;
                }
            }
            result.push(ModelVertexRecord { words });
        }
    }
    result
}

///423EA0 424067..4240C5 hardware-fog branch. Terrain has its own projector,
///constant depth and opaque white diffuse; fog visibility is specular alpha.
pub fn project_terrain_hardware_fog(
    view: ModelVertexView,
    shade_start: f32,
    shade_shift: u8,
) -> Vec<ModelVertexRecord> {
    let mut records = project_terrain_with_mode(
        view,
        shade_start,
        shade_shift,
        TerrainColorMode::StageZeroWhite,
    );
    for (index, record) in records.iter_mut().enumerate() {
        if record.words[7] & 0x10 != 0 {
            continue;
        }
        let row = index / 33;
        let col = index % 33;
        let x = -4096.0_f64 + col as f64 * 256.;
        let z = -4096.0_f64 + row as f64 * 256.;
        let depth = (x * f64::from(view.matrix[2][0])
            + (z * f64::from(view.matrix[2][2]) + f64::from(view.matrix[2][3])))
            as f32;
        let steps = if depth > shade_start {
            let n = ((f64::from(depth) - f64::from(shade_start)).trunc() as i64 as u32)
                >> (shade_shift & 31);
            //424097 uses unsigned JC after CMP255 (terrain differs from the
            //model projector's signed compare for abnormal shifted words).
            if n >= 255 { 254 } else { n }
        } else {
            0
        };
        record.words[5] = -1;
        record.words[6] = (255u32.wrapping_sub(steps) << 24) as i32;
    }
    records
}


