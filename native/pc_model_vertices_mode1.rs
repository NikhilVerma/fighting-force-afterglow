//! PC 00426de0 projection and its stage-selected vertex color branches.

use crate::pc_model_vertices::{ConvertedModel, ModelVertexRecord, ModelVertexView, PolygonPath};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ModelColorMode {
    /// 0046bc70=0, 0046bc60=0: Stage 0 uses white diffuse RGB and light alpha.
    StageZero,
    /// 0046bc70=1: distance fades diffuse RGB.
    DepthShaded,
}

pub fn convert_model_mode1(
    vertices: &[[i16; 3]], view: ModelVertexView, shade_start: f32, shade_shift: u8,
    depth_bias: i32,
) -> ConvertedModel {
    convert_model_with_color_mode(vertices, view, shade_start, shade_shift,
        depth_bias, ModelColorMode::DepthShaded)
}

pub fn convert_model_with_color_mode(
    vertices: &[[i16; 3]], view: ModelVertexView, shade_start: f32, shade_shift: u8,
    depth_bias: i32, color_mode: ModelColorMode,
) -> ConvertedModel {
    let mut records = Vec::with_capacity(vertices.len());
    let mut horizontal_out = 0;
    let mut vertical_out = 0;
    let mut depth_out = 0;
    for point in vertices {
        let x = f64::from(point[0]);
        let y = f64::from(point[1]);
        let z = f64::from(point[2]);
        let depth = (x * f64::from(view.matrix[2][0])
            + y * f64::from(view.matrix[2][1])
            + z * f64::from(view.matrix[2][2])
            + f64::from(view.matrix[2][3])) as f32;
        let mut words = [0i32; 8];
        if depth <= view.near || depth >= view.far {
            words[7] = 0x10;
            depth_out += 1;
        } else {
            let fade = if color_mode == ModelColorMode::DepthShaded && depth > shade_start {
                // 00426de0 subtracts 0046bc68, converts to int with __ftol,
                // shifts by 0046bc6c, and caps the result at 255.
                ((depth - shade_start) as i32 >> (shade_shift & 31)).clamp(0, 255)
            } else { 0 };
            let grey = 255 - fade;
            words[5] = (view.light << 24) | (grey << 16) | (grey << 8) | grey;
            let inverse = f64::from(view.reciprocal_scale) / f64::from(depth);
            let biased_depth = depth + depth_bias as f32;
            words[2] = ((f64::from(biased_depth) * f64::from(view.depth_scale)) as f32).to_bits() as i32;
            words[4] = ((f64::from(view.reciprocal_scale) / f64::from(biased_depth)) as f32).to_bits() as i32;
            let camera_x = x * f64::from(view.matrix[0][0])
                + y * f64::from(view.matrix[0][1])
                + z * f64::from(view.matrix[0][2])
                + f64::from(view.matrix[0][3]);
            let camera_y = x * f64::from(view.matrix[1][0])
                + y * f64::from(view.matrix[1][1])
                + z * f64::from(view.matrix[1][2])
                + f64::from(view.matrix[1][3]);
            let sx = f64::from(view.scale[0]) * inverse * camera_x + f64::from(view.center[0]);
            let sy = f64::from(view.scale[1]) * inverse * camera_y + f64::from(view.center[1]);
            words[0] = (sx as f32).to_bits() as i32;
            words[1] = (sy as f32).to_bits() as i32;
            if sx as f32 >= view.bounds[0] {
                words[7] |= 1;
                horizontal_out += 1;
            } else if (sx as f32) < 0.0 {
                words[7] |= 2;
                horizontal_out += 1;
            }
            if sy as f32 >= view.bounds[1] {
                words[7] |= 4;
                vertical_out += 1;
            } else if (sy as f32) < 0.0 {
                words[7] |= 8;
                vertical_out += 1;
            }
        }
        records.push(ModelVertexRecord { words });
    }
    let count = vertices.len();
    let polygon_path = if horizontal_out == count || vertical_out == count || depth_out == count {
        PolygonPath::Culled
    } else if horizontal_out + vertical_out == 0 {
        PolygonPath::Unclipped
    } else { PolygonPath::Clipped };
    ConvertedModel { vertices: records, polygon_path }
}

/// 426F3F..426FA7: hardware fog visibility is specular alpha, independently
/// of the diffuse light alpha. Admission and fog use UNBIASED camera distance.
pub fn convert_model_hardware_fog(
    vertices: &[[i16; 3]], view: ModelVertexView, shade_start: f32, shade_shift: u8,
    depth_bias: i32,
) -> ConvertedModel {
    let mut converted = convert_model_with_color_mode(vertices, view, shade_start,
        shade_shift, depth_bias, ModelColorMode::StageZero);
    for (point, record) in vertices.iter().zip(&mut converted.vertices) {
        if record.words[7] & 0x10 != 0 { continue; }
        let depth = (f64::from(point[0]) * f64::from(view.matrix[2][0])
            + f64::from(point[1]) * f64::from(view.matrix[2][1])
            + f64::from(point[2]) * f64::from(view.matrix[2][2])
            + f64::from(view.matrix[2][3])) as f32;
        let steps = if depth > shade_start {
            // x87 subtracts the two stored floats at extended precision before
            // __ftol truncates; SHR uses EAX and the low five shift bits.
            let shifted = ((f64::from(depth) - f64::from(shade_start)).trunc()
                as i64 as u32) >> (shade_shift & 31);
            if (shifted as i32) >= 255 { 254 } else { shifted }
        } else { 0 };
        record.words[6] = (255u32.wrapping_sub(steps) << 24) as i32;
    }
    converted
}
