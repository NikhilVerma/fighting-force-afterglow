//! Single-point PC projection from FFORCE.EXE 00443840.
//!
//! The viewport values are explicit inputs because the PC changes them at
//! startup and during rendering. Polygon clipping and rasterization live in
//! other executable functions.

#[derive(Clone, Copy, Debug)]
pub struct ProjectionViewport {
    /// `004ad214` and `004ad234`.
    pub scale_x: f32,
    pub scale_y: f32,
    /// `0060c50c` and `0060c508`.
    pub center_x: f32,
    pub center_y: f32,
    /// `0049d170` and `0049d174`, exclusive bounds.
    pub right: f32,
    pub bottom: f32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProjectedPoint {
    pub x: i32,
    pub y: i32,
    pub depth: i32,
    /// PC output word 3: zero when the projected point lies inside bounds.
    pub outside: bool,
}

/// `matrix` is the PC's three rows of four f32 values at `PTR_DAT_00460040`
/// in the normal software-renderer mode. Inputs are signed integer model
/// coordinates. Results use the original x87 truncation toward zero.
pub fn project_point(
    matrix: [[f32; 4]; 3],
    point: [i32; 3],
    viewport: ProjectionViewport,
) -> ProjectedPoint {
    let component = |row: [f32; 4]| {
        row[0] as f64 * point[0] as f64
            + row[1] as f64 * point[1] as f64
            + row[2] as f64 * point[2] as f64
            + row[3] as f64
    };
    let camera_x = component(matrix[0]);
    let camera_y = component(matrix[1]);
    let camera_z = component(matrix[2]);
    if camera_z <= 0.0 {
        return ProjectedPoint {
            x: camera_x as i32,
            y: camera_y as i32,
            depth: camera_z as i32,
            outside: true,
        };
    }
    // The executable stores the transformed depth to a f32 stack local before
    // dividing. x87 arithmetic around that store keeps 53-bit intermediates.
    let depth_f32 = camera_z as f32;
    let inverse = 1.0_f64 / depth_f32 as f64;
    let x = camera_x * inverse * viewport.scale_x as f64 + viewport.center_x as f64;
    let y = camera_y * inverse * viewport.scale_y as f64 + viewport.center_y as f64;
    ProjectedPoint {
        x: x as i32,
        y: y as i32,
        depth: depth_f32 as i32,
        outside: !(x >= 0.0 && x < viewport.right as f64
            && y >= 0.0 && y < viewport.bottom as f64),
    }
}
