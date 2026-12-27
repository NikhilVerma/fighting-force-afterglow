//! Screen-plane clipping translated from FFORCE.EXE 00405260, 00404bd0,
//! 004058c0 and 00405f20, called by 00425c00.
//!
//! The inputs correspond to the eight dwords of a transformed TL vertex.
//! Screen position and color use screen-linear interpolation. UV and reciprocal
//! depth use the separate projective calculation in the PC callbacks.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipVertex {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub reciprocal_depth: f32,
    pub diffuse: u32,
    pub specular: u32,
    pub u: f32,
    pub v: f32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClipPlane {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug)]
pub struct ClipViewport {
    pub right: f32,
    pub bottom: f32,
    /// PC 0045e070 is 0x37800d56 (1.5264999e-5) in the supplied executable.
    pub depth_scale: f32,
}

/// Separate from projection depth scale: PC 0045e070 is the clipping
/// interpolation factor used for vertices created at screen edges.
pub fn source_clip_depth_scale(exe: &[u8]) -> Result<f32, String> {
    let at = crate::pc_level_data::pe_offset(exe, 0x0045_e070)?;
    let bytes: [u8; 4] = exe
        .get(at..at + 4)
        .ok_or("short PC clip depth constant")?
        .try_into()
        .unwrap();
    Ok(f32::from_le_bytes(bytes))
}

#[derive(Clone, Copy, Debug)]
pub struct ProjectedVertex {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub reciprocal_depth: f32,
    pub diffuse: u32,
    pub specular: u32,
    /// PC 0049d224, with bits 2/1/8/4 for left/right/top/bottom and bit 16
    /// for a depth-rejected transformed point.
    pub outcode: u32,
}

impl ProjectedVertex {
    /// Isolate the eight-dword 00426de0/00427180 scratch vertex layout.
    pub fn from_pc_words(words: [i32; 8]) -> Self {
        Self {
            x: f32::from_bits(words[0] as u32),
            y: f32::from_bits(words[1] as u32),
            z: f32::from_bits(words[2] as u32),
            reciprocal_depth: f32::from_bits(words[4] as u32),
            diffuse: words[5] as u32,
            specular: words[6] as u32,
            outcode: words[7] as u32,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FacePacketInput {
    pub indices: [usize; 4],
    pub two_sided: bool,
    /// The loaded PC PDT descriptor's `(u_left, u_right, v_top, v_bottom)`.
    pub uv_bounds: [f32; 4],
}

pub type PacketTriangle = [ClipVertex; 3];

impl ClipPlane {
    fn coordinate(self, vertex: ClipVertex) -> f32 {
        match self {
            Self::Left | Self::Right => vertex.x,
            Self::Top | Self::Bottom => vertex.y,
        }
    }

    fn boundary(self, viewport: ClipViewport) -> f32 {
        match self {
            Self::Left | Self::Top => 0.0,
            Self::Right => viewport.right,
            Self::Bottom => viewport.bottom,
        }
    }

    fn contains(self, vertex: ClipVertex, viewport: ClipViewport) -> bool {
        let value = self.coordinate(vertex);
        match self {
            Self::Left | Self::Top => value >= 0.0,
            Self::Right | Self::Bottom => value <= self.boundary(viewport),
        }
    }
}

fn interpolate_packed(from: u32, to: u32, factor: f64) -> u32 {
    let mut packed = 0;
    for shift in [0, 8, 16, 24] {
        let first = ((from >> shift) & 0xff) as f64;
        let second = ((to >> shift) & 0xff) as f64;
        let channel = (first + (second - first) * factor).trunc() as u32;
        packed |= channel << shift;
    }
    packed
}

fn intersection(
    previous: ClipVertex,
    current: ClipVertex,
    plane: ClipPlane,
    viewport: ClipViewport,
) -> ClipVertex {
    let bound = f64::from(plane.boundary(viewport));
    let a = f64::from(plane.coordinate(previous));
    let b = f64::from(plane.coordinate(current));
    let screen_fraction = (bound - a) / (b - a);

    // The PC calculates depth from the two projected coordinates and the
    // reciprocals of the incoming reciprocal-depth fields. Its 1e-5 guard
    // leaves the previous depth in place when the depths are nearly equal.
    let depth_a = 1.0 / f64::from(previous.reciprocal_depth);
    let (depth, uv_fraction) =
        if !plane.contains(previous, viewport) && plane.contains(current, viewport) {
            // The entering-edge branch in 00404bd0 spills these x87 values to
            // single precision: current depth (404f72), current weighted screen
            // coordinate (404f96), and their weighted difference (404fa3).
            // The opposite branch has a different spill order. Without these
            // stores, nearly cancelling screen products change frame-zero UVs.
            let depth_b = (1.0 / f64::from(current.reciprocal_depth)) as f32 as f64;
            let weighted_b = (b * depth_b) as f32 as f64;
            let weighted_difference = (a * depth_a - weighted_b) as f32 as f64;
            let depth = if (depth_a - depth_b).abs() >= 0.00001 {
                let vanishing_point = weighted_difference / (depth_a - depth_b);
                ((vanishing_point - b) * depth_b) / (vanishing_point - bound)
            } else {
                depth_a
            };
            let current_to_previous = (bound * depth - weighted_b) / weighted_difference;
            (depth, 1.0 - current_to_previous)
        } else {
            // The leaving-edge path spills current depth (404cc6), the previous
            // weighted coordinate (404ce6), and their difference (404cf3).
            let depth_b = (1.0 / f64::from(current.reciprocal_depth)) as f32 as f64;
            let weighted_a = (a * depth_a) as f32 as f64;
            let weighted_b = b * depth_b;
            let weighted_difference = (weighted_b - weighted_a) as f32 as f64;
            let depth = if (depth_b - depth_a).abs() >= 0.00001 {
                let vanishing_point = weighted_difference / (depth_b - depth_a);
                ((vanishing_point - a) * depth_a) / (vanishing_point - bound)
            } else {
                depth_a
            };
            (depth, (bound * depth - weighted_a) / weighted_difference)
        };
    let x = if matches!(plane, ClipPlane::Left | ClipPlane::Right) {
        bound as f32
    } else {
        (f64::from(previous.x) + (f64::from(current.x) - f64::from(previous.x)) * screen_fraction)
            as f32
    };
    let y = if matches!(plane, ClipPlane::Top | ClipPlane::Bottom) {
        bound as f32
    } else {
        (f64::from(previous.y) + (f64::from(current.y) - f64::from(previous.y)) * screen_fraction)
            as f32
    };
    let z = if current.z.to_bits() == 0x3f7fff58 {
        f32::from_bits(0x3f7fff58)
    } else {
        (depth * f64::from(viewport.depth_scale)).min(f64::from(f32::from_bits(0x3f7fff58))) as f32
    };
    let diffuse = interpolate_packed(previous.diffuse, current.diffuse, screen_fraction);
    let alpha = (f64::from((previous.specular >> 24) as u8)
        + (f64::from((current.specular >> 24) as u8) - f64::from((previous.specular >> 24) as u8))
            * screen_fraction)
        .trunc() as u32;
    ClipVertex {
        x,
        y,
        z,
        reciprocal_depth: (1.0 / depth) as f32,
        diffuse,
        specular: (alpha << 24) | (previous.specular & 0x00ff_ffff),
        u: (f64::from(previous.u) + (f64::from(current.u) - f64::from(previous.u)) * uv_fraction)
            as f32,
        v: (f64::from(previous.v) + (f64::from(current.v) - f64::from(previous.v)) * uv_fraction)
            as f32,
    }
}

/// Clip one triangle or convex packet against one PC screen plane. The PC
/// starts with the final vertex as the previous point and emits vertices in
/// this order, so the result can be passed to the next plane unchanged.
pub fn clip_plane(
    vertices: &[ClipVertex],
    plane: ClipPlane,
    viewport: ClipViewport,
) -> Vec<ClipVertex> {
    let Some(mut previous) = vertices.last().copied() else {
        return Vec::new();
    };
    let mut result = Vec::with_capacity(vertices.len() + 1);
    for &current in vertices {
        let prev_inside = plane.contains(previous, viewport);
        let current_inside = plane.contains(current, viewport);
        if prev_inside != current_inside {
            result.push(intersection(previous, current, plane, viewport));
        }
        if current_inside {
            result.push(current);
        }
        previous = current;
    }
    result
}

/// The call order of the four function pointers installed by 00404690.
pub fn clip_screen(vertices: &[ClipVertex], viewport: ClipViewport) -> Vec<ClipVertex> {
    let mut result = vertices.to_vec();
    for plane in [
        ClipPlane::Left,
        ClipPlane::Right,
        ClipPlane::Top,
        ClipPlane::Bottom,
    ] {
        result = clip_plane(&result, plane, viewport);
        if result.is_empty() {
            break;
        }
    }
    result
}

/// Reproduce the clipped half-face polygons 00425c00 passes to 004265b0.
/// The original splits along 0--2 and clips each half before fanning it.
pub fn face_packet_polygons(
    face: FacePacketInput,
    projected: &[ProjectedVertex],
    viewport: ClipViewport,
) -> Result<Vec<Vec<ClipVertex>>, &'static str> {
    let mut output = Vec::new();
    let [u_left, u_right, v_top, v_bottom] = face.uv_bounds;
    let corners = [
        (face.indices[0], u_left, v_top),
        (face.indices[1], u_right, v_top),
        (face.indices[2], u_right, v_bottom),
        (face.indices[3], u_left, v_bottom),
    ];
    let vertices: Vec<_> = corners
        .into_iter()
        .map(|(index, u, v)| {
            projected.get(index).map(|p| {
                (
                    ClipVertex {
                        x: p.x,
                        y: p.y,
                        z: p.z,
                        reciprocal_depth: p.reciprocal_depth,
                        diffuse: p.diffuse,
                        specular: p.specular,
                        u,
                        v,
                    },
                    p.outcode,
                )
            })
        })
        .collect::<Option<_>>()
        .ok_or("face index exceeds transformed vertex array")?;
    if vertices.iter().any(|v| v.1 & 0x10 != 0) {
        return Ok(output);
    }
    let a = vertices[0].0;
    let b = vertices[1].0;
    let c = vertices[2].0;
    let winding = (c.x - a.x) * (b.y - a.y) - (b.x - a.x) * (c.y - a.y);
    if !face.two_sided && winding > 0.0 {
        return Ok(output);
    }
    for indices in [[0, 1, 2], [0, 2, 3]] {
        let flags = [
            vertices[indices[0]].1,
            vertices[indices[1]].1,
            vertices[indices[2]].1,
        ];
        if flags[0] & flags[1] & flags[2] != 0 {
            continue;
        }
        let mut polygon = indices.map(|i| vertices[i].0).to_vec();
        let combined = flags[0] | flags[1] | flags[2];
        for (bit, plane) in [
            (2, ClipPlane::Left),
            (1, ClipPlane::Right),
            (8, ClipPlane::Top),
            (4, ClipPlane::Bottom),
        ] {
            if combined & bit != 0 {
                polygon = clip_plane(&polygon, plane, viewport);
            }
            if polygon.is_empty() {
                break;
            }
        }
        if polygon.len() >= 3 {
            output.push(polygon);
        }
    }
    Ok(output)
}

pub fn face_packet_triangles(
    face: FacePacketInput,
    projected: &[ProjectedVertex],
    viewport: ClipViewport,
) -> Result<Vec<PacketTriangle>, &'static str> {
    let polygons = face_packet_polygons(face, projected, viewport)?;
    let mut output = Vec::new();
    for polygon in polygons {
        for i in 1..polygon.len() - 1 {
            output.push([polygon[0], polygon[i], polygon[i + 1]]);
        }
    }
    Ok(output)
}
