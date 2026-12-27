//! PC FUN_00437480 point probe used by enemy obstacle decisions.

use crate::pc_collision::{RuntimeGeometry, RuntimeShape};
use crate::pc_collision_math::{angle_and_distance, approximate_distance, cos, sin};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PointProbeResult {
    pub hit_index: Option<usize>,
    /// FUN_00437480 writes this only for a kind-one oriented rectangle hit.
    pub oriented_face: Option<u8>,
}

/// The forward ground-attack point used by 0044E970.
pub fn ground_attack_point(exe: &[u8], heading: u16, x: i32, z: i32) -> Result<[i32; 2], String> {
    let angle = usize::from(heading & 0x7ff);
    Ok([
        x.wrapping_add(sin(exe, angle)?.wrapping_mul(0x200)),
        z.wrapping_sub(cos(exe, angle)?.wrapping_mul(0x200)),
    ])
}

pub fn probe_point(
    exe: &[u8],
    x_fixed_16_16: i32,
    z_fixed_16_16: i32,
    shapes: &[RuntimeShape],
) -> Result<PointProbeResult, String> {
    let x = x_fixed_16_16 >> 16;
    let z = z_fixed_16_16 >> 16;
    for (index, shape) in shapes.iter().enumerate() {
        if shape.collision_gate <= 1 {
            continue;
        }
        let mut face = None;
        let hit = match shape.geometry {
            RuntimeGeometry::Rectangle {
                min_x,
                max_x,
                min_z,
                max_z,
            } => min_x < x && x < max_x && min_z < z && z < max_z,
            RuntimeGeometry::Circle {
                center_x,
                center_z,
                radius,
            } => approximate_distance(x, z, center_x, center_z) < radius,
            RuntimeGeometry::OrientedRectangle {
                center_x,
                center_z,
                half_width_x,
                half_length_z,
                heading_u16,
            } => {
                let angle = ((heading_u16 >> 5) & 0x7ff) as usize;
                let sine = sin(exe, angle)?;
                let cosine = cos(exe, angle)?;
                let dx = x.wrapping_sub(center_x);
                let dz = z.wrapping_sub(center_z);
                let local_x = sine.wrapping_mul(dz).wrapping_add(cosine.wrapping_mul(dx)) >> 15;
                let local_z = cosine.wrapping_mul(dz).wrapping_sub(sine.wrapping_mul(dx)) >> 15;
                let inside = -half_width_x < local_x
                    && local_x < half_width_x
                    && -half_length_z < local_z
                    && local_z < half_length_z;
                if inside {
                    let direction = angle_and_distance(exe, local_x, local_z, 0, 0)?.angle_index;
                    let corner =
                        angle_and_distance(exe, 0, 0, half_width_x, -half_length_z)?.angle_index;
                    face = Some(if direction < corner || 0x800 - corner < direction {
                        0
                    } else if direction < 0x400 - corner {
                        1
                    } else if direction < corner + 0x400 {
                        2
                    } else {
                        3
                    });
                }
                inside
            }
        };
        if hit {
            return Ok(PointProbeResult {
                hit_index: Some(index),
                oriented_face: face,
            });
        }
    }
    Ok(PointProbeResult {
        hit_index: None,
        oriented_face: None,
    })
}
