//! PC FUN_00437ce0 actor collision response for map and object geometry.
//!
//! Covers axis-aligned rectangles, circles, and oriented rectangles in the
//! original runtime order. The observed entry point reports every active
//! record visited after the first collision, matching PC `00437ce0`'s
//! persistent `local_74` flag; the owning actor system filters linked objects.

use crate::{
    pc_collision_math,
    pc_level_data::{CollisionGeometry, StageMap},
    pc_object_collision::{ObjectCollision, ObjectGeometry},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeGeometry {
    Rectangle {
        min_x: i32,
        max_x: i32,
        min_z: i32,
        max_z: i32,
    },
    Circle {
        center_x: i32,
        center_z: i32,
        radius: i32,
    },
    OrientedRectangle {
        center_x: i32,
        center_z: i32,
        half_width_x: i32,
        half_length_z: i32,
        heading_u16: u16,
    },
}

impl From<CollisionGeometry> for RuntimeGeometry {
    fn from(shape: CollisionGeometry) -> Self {
        match shape {
            CollisionGeometry::Rectangle {
                min_x,
                max_x,
                min_z,
                max_z,
            } => Self::Rectangle {
                min_x,
                max_x,
                min_z,
                max_z,
            },
            CollisionGeometry::Circle {
                center_x,
                center_z,
                radius,
            } => Self::Circle {
                center_x,
                center_z,
                radius,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuntimeShape {
    pub geometry: RuntimeGeometry,
    /// Short at runtime collision record +0x0c; only values >1 collide.
    pub collision_gate: i16,
}

/// FUN_00431ba0 creates MPD records first; FUN_004321e0 appends collisions
/// for selected objects in placement order. The latter writes definition
/// collision code to record +0x0c, which FUN_00437ce0 uses as its gate.
pub fn stage11_runtime_shapes(map: &StageMap, objects: &[ObjectCollision]) -> Vec<RuntimeShape> {
    let mut shapes = Vec::with_capacity(map.collision_records.len() + objects.len());
    shapes.extend(map.collision_records.iter().map(|record| RuntimeShape {
        geometry: record.geometry.into(),
        collision_gate: record.initial_collision_gate,
    }));
    shapes.extend(objects.iter().map(|object| RuntimeShape {
        geometry: match object.geometry {
            ObjectGeometry::Rectangle {
                min_x,
                max_x,
                min_z,
                max_z,
            } => RuntimeGeometry::Rectangle {
                min_x,
                max_x,
                min_z,
                max_z,
            },
            ObjectGeometry::OrientedRectangle {
                center_x,
                center_z,
                half_width_x,
                half_length_z,
            } => RuntimeGeometry::OrientedRectangle {
                center_x,
                center_z,
                half_width_x,
                half_length_z,
                heading_u16: object.heading_u16,
            },
        },
        collision_gate: i16::from(object.collision_code),
    }));
    shapes
}

/// The common MPD collision records emitted by PC 00431ba0 before
/// stage-specific object callbacks append their own shapes.
pub fn map_runtime_shapes(map: &StageMap) -> Vec<RuntimeShape> {
    map.collision_records
        .iter()
        .map(|record| RuntimeShape {
            geometry: record.geometry.into(),
            collision_gate: record.initial_collision_gate,
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CollisionResult {
    pub x_fixed_16_16: i32,
    pub z_fixed_16_16: i32,
    /// FUN_00437ce0 returns zero after a collision, even when it slides.
    pub return_code: i32,
}

/// Kind-one branch at 0x00437dc3..0x00438070. The PC tests eight probe
/// directions around the proposed point and projects an overlap to one local
/// face, then rotates the adjusted point back into world coordinates.
fn resolve_oriented(
    exe: &[u8],
    proposed_x: i32,
    proposed_z: i32,
    center_x: i32,
    center_z: i32,
    half_width_x: i32,
    half_length_z: i32,
    heading_u16: u16,
) -> Result<Option<(i32, i32)>, String> {
    let angle = ((i32::from(heading_u16) >> 5) & 0x7ff) as usize;
    let sin = pc_collision_math::sin(exe, angle)?;
    let cos = pc_collision_math::cos(exe, angle)?;
    let dx = (proposed_x >> 16).wrapping_sub(center_x);
    let dz = (proposed_z >> 16).wrapping_sub(center_z);
    let local_x = cos.wrapping_mul(dx).wrapping_add(sin.wrapping_mul(dz)) >> 15;
    let local_z = cos.wrapping_mul(dz).wrapping_sub(sin.wrapping_mul(dx)) >> 15;
    let approach = pc_collision_math::angle_and_distance(exe, local_x, local_z, 0, 0)?.angle_index;
    for probe in (0..8).map(|index| index * 0x100) {
        let probe_dx = pc_collision_math::sin(exe, probe)? >> 9;
        let probe_dz = pc_collision_math::cos(exe, probe)? >> 9;
        let test_x = local_x.wrapping_add(probe_dx);
        let test_z = local_z.wrapping_add(probe_dz);
        if test_x <= -half_width_x
            || test_x >= half_width_x
            || test_z <= -half_length_z
            || test_z >= half_length_z
        {
            continue;
        }
        let corner =
            pc_collision_math::angle_and_distance(exe, 0, 0, half_width_x, -half_length_z)?
                .angle_index;
        let (adjusted_x, adjusted_z) = if approach < corner || 0x800 - corner < approach {
            (local_x, half_length_z.wrapping_sub(probe_dz))
        } else if approach < 0x400 - corner {
            (-(half_width_x.wrapping_add(probe_dx)), local_z)
        } else if corner + 0x400 <= approach {
            (half_width_x.wrapping_sub(probe_dx), local_z)
        } else {
            (local_x, -(half_length_z.wrapping_add(probe_dz)))
        };
        let inverse_angle = ((-(i32::from(heading_u16)) >> 5) & 0x7ff) as usize;
        let inverse_sin = pc_collision_math::sin(exe, inverse_angle)?;
        let inverse_cos = pc_collision_math::cos(exe, inverse_angle)?;
        let world_x = inverse_cos
            .wrapping_mul(adjusted_x)
            .wrapping_add(inverse_sin.wrapping_mul(adjusted_z))
            .wrapping_mul(2)
            & 0xffff_0000u32 as i32;
        let world_z = inverse_cos
            .wrapping_mul(adjusted_z)
            .wrapping_sub(inverse_sin.wrapping_mul(adjusted_x))
            .wrapping_mul(2)
            & 0xffff_0000u32 as i32;
        return Ok(Some((
            world_x.wrapping_add(center_x.wrapping_shl(16)),
            world_z.wrapping_add(center_z.wrapping_shl(16)),
        )));
    }
    Ok(None)
}

/// Translate the kind-zero rectangle branch at 0x00438118..0x00438296,
/// kind-one oriented rectangle branch at 0x00437dc3..0x00438070,
/// kind-two circle branch at 0x00438330..0x004383d1, and the second pass
/// at 0x004384d8..0x004385e6. Shapes must retain the PC runtime order and
/// current gate value, including inactive records.
/// The actor's offset-0x50 bypass flag and object callbacks are excluded.
pub fn resolve_runtime_shapes(
    exe: &[u8],
    current_x_fixed_16_16: i32,
    current_z_fixed_16_16: i32,
    proposed_x_fixed_16_16: i32,
    proposed_z_fixed_16_16: i32,
    shapes: &[RuntimeShape],
) -> Result<CollisionResult, String> {
    resolve_runtime_shapes_observed(
        exe, current_x_fixed_16_16, current_z_fixed_16_16,
        proposed_x_fixed_16_16, proposed_z_fixed_16_16, shapes, |_| Ok(()),
    )
}

/// `00437ce0` invokes an attached object's callback while resolving the
/// shape, before it advances to the next record. Oriented and circular
/// records reuse the prior collision flag; rectangles only call back after
/// their own bounds overlap.
pub fn resolve_runtime_shapes_observed(
    exe: &[u8],
    current_x_fixed_16_16: i32,
    current_z_fixed_16_16: i32,
    proposed_x_fixed_16_16: i32,
    proposed_z_fixed_16_16: i32,
    shapes: &[RuntimeShape],
    on_contact: impl FnMut(usize) -> Result<(), String>,
) -> Result<CollisionResult, String> {
    let mut world = FixedCollisionWorld {
        shapes,
        on_contact,
        fallback: [current_x_fixed_16_16, current_z_fixed_16_16],
    };
    resolve_runtime_world(
        exe,
        current_x_fixed_16_16,
        current_z_fixed_16_16,
        proposed_x_fixed_16_16,
        proposed_z_fixed_16_16,
        &mut world,
    )
}

/// Live record access for original37CE0 callbacks that can change collider
/// gates, geometry or the active count. Records are read by value immediately
/// before use; the world remains available for synchronous contact dispatch.
/// Actor action/contact-history gates belong to the caller of `on_contact`.
pub trait RuntimeCollisionWorld {
    fn record_count(&self) -> usize;
    fn record(&self, index: usize) -> Result<RuntimeShape, String>;
    fn on_contact(&mut self, index: usize) -> Result<(), String>;
    /// Source385C4/385F6 reads the actor position after contact callbacks.
    fn fallback_position(&self) -> Result<[i32; 2], String>;
}

struct FixedCollisionWorld<'a, F> {
    shapes: &'a [RuntimeShape],
    on_contact: F,
    fallback: [i32; 2],
}
impl<F: FnMut(usize) -> Result<(), String>> RuntimeCollisionWorld for FixedCollisionWorld<'_, F> {
    fn record_count(&self) -> usize {
        self.shapes.len()
    }
    fn record(&self, index: usize) -> Result<RuntimeShape, String> {
        self.shapes.get(index).copied()
            .ok_or_else(|| format!("collision record {index} is absent"))
    }
    fn on_contact(&mut self, index: usize) -> Result<(), String> {
        (self.on_contact)(index)
    }
    fn fallback_position(&self) -> Result<[i32; 2], String> {
        Ok(self.fallback)
    }
}

/// Same verified37CE0 geometry, with live record/count reads. Original38480
/// reloads the count after each first-pass callback;38589 rereads it during
/// the second pass. Do not freeze the world before dispatching a callback.
pub fn resolve_runtime_world(
    exe: &[u8],
    current_x_fixed_16_16: i32,
    current_z_fixed_16_16: i32,
    proposed_x_fixed_16_16: i32,
    proposed_z_fixed_16_16: i32,
    world: &mut impl RuntimeCollisionWorld,
) -> Result<CollisionResult, String> {
    let mut x = proposed_x_fixed_16_16;
    let mut z = proposed_z_fixed_16_16;
    let mut collided = false;
    let current_x = current_x_fixed_16_16 >> 16;
    let current_z = current_z_fixed_16_16 >> 16;
    // The executable subtracts current X from BOTH proposal words here.
    // See 0x00437d62 and 0x00437d6e; do not silently "correct" the Z term.
    let x_delta = proposed_x_fixed_16_16.wrapping_sub(current_x);
    let z_delta = proposed_z_fixed_16_16.wrapping_sub(current_x);

    let mut next_record = 0;
    while next_record < world.record_count() {
        let record_index = next_record;
        next_record += 1;
        let entry = world.record(record_index)?;
        if entry.collision_gate <= 1 {
            continue;
        }
        let shape = entry.geometry;
        if let RuntimeGeometry::OrientedRectangle {
            center_x,
            center_z,
            half_width_x,
            half_length_z,
            heading_u16,
        } = shape
        {
            if let Some((resolved_x, resolved_z)) = resolve_oriented(
                exe,
                x,
                z,
                center_x,
                center_z,
                half_width_x,
                half_length_z,
                heading_u16,
            )? {
                collided = true;
                x = resolved_x;
                z = resolved_z;
            }
            // 00437ce0 initializes local_74 once before the record loop.
            // After any collision sets it to zero, later records may run
            // their object callback even when they did not overlap.
            if collided {
                world.on_contact(record_index)?;
            }
            continue;
        }
        let RuntimeGeometry::Rectangle {
            min_x,
            max_x,
            min_z,
            max_z,
        } = shape
        else {
            if let RuntimeGeometry::Circle {
                center_x,
                center_z,
                radius,
            } = shape
            {
                let angle = pc_collision_math::angle_and_distance(
                    exe,
                    x >> 16,
                    z >> 16,
                    center_x,
                    center_z,
                )?;
                let sin = pc_collision_math::sin(exe, angle.angle_index)?;
                let cos = pc_collision_math::cos(exe, angle.angle_index)?;
                let probe_x = x.wrapping_add(sin.wrapping_mul(0x100)) >> 16;
                let probe_z = z.wrapping_sub(cos.wrapping_mul(0x100)) >> 16;
                let probe_distance =
                    pc_collision_math::approximate_distance(probe_x, probe_z, center_x, center_z);
                if probe_distance < radius {
                    collided = true;
                    let correction = radius
                        .wrapping_sub(angle.approximate_distance)
                        .wrapping_mul(2)
                        .wrapping_add(0x100);
                    x = x.wrapping_sub(correction.wrapping_mul(sin));
                    z = z.wrapping_add(correction.wrapping_mul(cos));
                }
                if collided {
                    world.on_contact(record_index)?;
                }
                continue;
            }
            unreachable!();
        };
        let left = min_x - 0x20;
        let right = max_x + 0x20;
        let near = min_z - 0x20;
        let far = max_z + 0x20;
        let proposed_x = x >> 16;
        let proposed_z = z >> 16;
        if proposed_x < left || proposed_x > right || proposed_z < near || proposed_z > far {
            continue;
        }
        collided = true;
        let mut integer_x = proposed_x;
        let mut integer_z = proposed_z;
        let mut side = 0;
        if current_x < left {
            side = 1;
        } else if current_x > right {
            side = 2;
        }
        if current_z < near {
            side |= 4;
        } else if current_z > far {
            side |= 8;
        }
        // The four corner cases choose the first crossed boundary using the
        // PC's 32-bit signed multiplication and comparison at 0x004381a2 onward.
        side = match side {
            5 => {
                if near.wrapping_sub(current_z).wrapping_mul(x_delta)
                    >= left.wrapping_sub(current_x).wrapping_mul(z_delta)
                {
                    1
                } else {
                    4
                }
            }
            6 => {
                if near.wrapping_sub(current_z).wrapping_mul(x_delta)
                    >= right.wrapping_sub(current_x).wrapping_mul(z_delta)
                {
                    4
                } else {
                    2
                }
            }
            9 => {
                if far.wrapping_sub(current_z).wrapping_mul(x_delta)
                    >= left.wrapping_sub(current_x).wrapping_mul(z_delta)
                {
                    8
                } else {
                    1
                }
            }
            10 => {
                if far.wrapping_sub(current_z).wrapping_mul(x_delta)
                    >= right.wrapping_sub(current_x).wrapping_mul(z_delta)
                {
                    2
                } else {
                    8
                }
            }
            other => other,
        };
        match side {
            1 => integer_x = left.wrapping_sub(1),
            2 => integer_x = right.wrapping_add(1),
            4 => integer_z = near.wrapping_sub(1),
            8 => integer_z = far.wrapping_add(1),
            _ => {}
        }
        // 00438284..00438293 shifts both integer proposal words back to
        // fixed point even if only one boundary was corrected. This clears
        // the untouched coordinate's fractional bits on a rectangle hit.
        x = integer_x.wrapping_shl(16);
        z = integer_z.wrapping_shl(16);
        if collided {
            world.on_contact(record_index)?;
        }
    }

    if collided {
        // The PC rechecks the adjusted proposal against every active shape.
        // If it remains inside any one, it restores BOTH original coordinates.
        let mut next_record = 0;
        while next_record < world.record_count() {
            let entry = world.record(next_record)?;
            next_record += 1;
            if entry.collision_gate <= 1 {
                continue;
            }
            let shape = entry.geometry;
            // 004384c6 skips kind one in the second pass.
            if matches!(shape, RuntimeGeometry::OrientedRectangle { .. }) {
                continue;
            }
            if let RuntimeGeometry::Circle {
                center_x,
                center_z,
                radius,
            } = shape
            {
                let angle = pc_collision_math::angle_and_distance(
                    exe,
                    x >> 16,
                    z >> 16,
                    center_x,
                    center_z,
                )?;
                let sin = pc_collision_math::sin(exe, angle.angle_index)?;
                let cos = pc_collision_math::cos(exe, angle.angle_index)?;
                let probe_x = x.wrapping_add(sin.wrapping_mul(0x100)) >> 16;
                let probe_z = z.wrapping_sub(cos.wrapping_mul(0x100)) >> 16;
                if pc_collision_math::approximate_distance(probe_x, probe_z, center_x, center_z)
                    <= radius
                {
                    let [fallback_x, fallback_z] = world.fallback_position()?;
                    return Ok(CollisionResult {
                        x_fixed_16_16: fallback_x,
                        z_fixed_16_16: fallback_z,
                        return_code: 0,
                    });
                }
                continue;
            }
            let RuntimeGeometry::Rectangle {
                min_x,
                max_x,
                min_z,
                max_z,
            } = shape
            else {
                unreachable!();
            };
            let x_units = x >> 16;
            let z_units = z >> 16;
            if x_units >= min_x - 0x20
                && x_units <= max_x + 0x20
                && z_units >= min_z - 0x20
                && z_units <= max_z + 0x20
            {
                let [fallback_x, fallback_z] = world.fallback_position()?;
                return Ok(CollisionResult {
                    x_fixed_16_16: fallback_x,
                    z_fixed_16_16: fallback_z,
                    return_code: 0,
                });
            }
        }
    }
    Ok(CollisionResult {
        x_fixed_16_16: x,
        z_fixed_16_16: z,
        return_code: i32::from(!collided),
    })
}

/// Rectangle-only entry point for disassembly-derived fixtures. It omits
/// circles; level collision should use `resolve_runtime_shapes` instead.
pub fn resolve_axis_aligned_only(
    current_x_fixed_16_16: i32,
    current_z_fixed_16_16: i32,
    proposed_x_fixed_16_16: i32,
    proposed_z_fixed_16_16: i32,
    rectangles: &[CollisionGeometry],
) -> Result<CollisionResult, String> {
    if rectangles
        .iter()
        .any(|shape| !matches!(shape, CollisionGeometry::Rectangle { .. }))
    {
        return Err("axis-aligned resolver received a non-rectangle".into());
    }
    let active_rectangles = rectangles
        .iter()
        .copied()
        .map(|geometry| RuntimeShape {
            geometry: geometry.into(),
            collision_gate: 2,
        })
        .collect::<Vec<_>>();
    resolve_runtime_shapes(
        &[],
        current_x_fixed_16_16,
        current_z_fixed_16_16,
        proposed_x_fixed_16_16,
        proposed_z_fixed_16_16,
        &active_rectangles,
    )
}


