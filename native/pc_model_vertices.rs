//! PC `FFORCE.EXE` 00426de0 model-vertex conversion boundary.
//!
//! Inputs are already decoded signed MOD vertices and the current render
//! matrix/viewport. The caller owns model loading and matrix composition.
//! Polygon assembly (`00426880`/`00425c00`) is a separate boundary.

#[derive(Clone, Copy, Debug)]
pub struct ModelVertexView {
    pub matrix: [[f32; 4]; 3],
    pub scale: [f32; 2],
    pub center: [f32; 2],
    pub bounds: [f32; 2],
    pub near: f32,
    pub far: f32,
    pub depth_scale: f32,
    pub reciprocal_scale: f32,
    pub light: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModelVertexRecord {
    /// Eight consecutive PC dwords starting at `0049d208 + index * 32`.
    pub words: [i32; 8],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PolygonPath {
    Culled,
    Unclipped,
    Clipped,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConvertedModel {
    pub vertices: Vec<ModelVertexRecord>,
    pub polygon_path: PolygonPath,
}

/// Translate the original model path when `0046bc70 = 0` and
/// `0046bc60 = 0`, with zero depth bias. These are explicit render-mode
/// inputs in the PC comparison, rather than assumed game-wide settings.
pub fn convert_model(vertices: &[[i16; 3]], view: ModelVertexView) -> ConvertedModel {
    convert_model_with_depth_bias(vertices, view, 0)
}

/// `00426de0`'s third argument offsets only the stored Z and reciprocal Z.
/// Screen X/Y retain the reciprocal of the unmodified camera depth.
pub fn convert_model_with_depth_bias(
    vertices: &[[i16; 3]], view: ModelVertexView, depth_bias: i32,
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
            words[5] = (view.light << 24) | 0x00ff_ffff;
            let inverse = f64::from(view.reciprocal_scale) / f64::from(depth);
            let stored_depth = if depth_bias == 0 {
                depth
            } else {
                (f64::from(depth) + f64::from(depth_bias)) as f32
            };
            words[2] = ((f64::from(stored_depth) * f64::from(view.depth_scale)) as f32).to_bits() as i32;
            words[4] = ((f64::from(view.reciprocal_scale) / f64::from(stored_depth)) as f32).to_bits() as i32;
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
    } else {
        PolygonPath::Clipped
    };
    ConvertedModel {
        vertices: records,
        polygon_path,
    }
}
