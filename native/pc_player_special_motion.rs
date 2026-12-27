//! PC `0044e970` digital ADT-event `0x2000` motion through `00437ce0`.
//!
//! The caller checks the pre-input ADT event and supplies the resulting
//! controller direction and current stage shapes. Solo `00437b90` returns
//! zero for this commit; its
//! two-player distance gate is a separate subsystem.

use crate::pc_collision::{resolve_runtime_shapes_observed, RuntimeGeometry, RuntimeShape};
use crate::pc_movement::propose_special;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DigitalSpecialMotion {
    pub speed: i32,
    pub x_fixed_16_16: i32,
    pub z_fixed_16_16: i32,
}

pub fn commit_solo_digital(
    exe: &[u8], direction: u8, camera_heading: i16,
    speed: i32, x_fixed_16_16: i32, z_fixed_16_16: i32,
    shapes: &[RuntimeShape],
    mut on_contact: impl FnMut(usize, Option<i32>) -> Result<(), String>,
) -> Result<Option<DigitalSpecialMotion>, String> {
    let Some(proposal) = propose_special(
        exe, direction, i32::from(camera_heading), speed,
        x_fixed_16_16, z_fixed_16_16,
    )? else { return Ok(None) };
    let resolved = resolve_runtime_shapes_observed(
        exe, x_fixed_16_16, z_fixed_16_16,
        proposal.x_fixed_16_16, proposal.z_fixed_16_16,
        shapes, |record| {
            // PC 00437d79 leaves this word immediately after the three
            // callback point coordinates for an oriented object.
            let oriented_point_tail = shapes.get(record).and_then(|shape| {
                matches!(shape.geometry, RuntimeGeometry::OrientedRectangle { .. })
                    .then_some(proposal.z_fixed_16_16.wrapping_sub(x_fixed_16_16 >> 16))
            });
            on_contact(record, oriented_point_tail)
        },
    )?;
    Ok(Some(DigitalSpecialMotion {
        speed: proposal.speed,
        x_fixed_16_16: resolved.x_fixed_16_16,
        z_fixed_16_16: resolved.z_fixed_16_16,
    }))
}
