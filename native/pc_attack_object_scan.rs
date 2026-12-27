//! Attack-point collision scan from PC 004391c0, with first-level record order.
//! The returned contact is dispatched by its original collision code.

use crate::{
    pc_breakable_box::{self, Event, MetalBox},
    pc_collision::{RuntimeGeometry, RuntimeShape},
    pc_collision_math,
    pc_level_data::StageMap,
    pc_object_collision::{ObjectCollision, ObjectGeometry},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttackRecord {
    pub geometry: RuntimeGeometry,
    pub collision_code: i16,
    /// Collision record +0x10. A negative counter disables attack contact.
    pub hits_minus_one: i16,
    /// Collision record +0x12, set from the object's callback selector by
    /// 00418cc0 and read by 0044e970 to choose a low punch.
    pub callback_index: i16,
    /// Runtime object pointer at +0x14. StageWorld binds map records after
    /// expanding their object placements, as PC 00431ba0 does.
    pub has_object: bool,
    pub object_index: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contact {
    pub record_index: usize,
    pub object_index: Option<usize>,
    pub collision_code: i16,
    /// PC global 00c735e4, written by oriented rectangle contact.
    pub oriented_side: Option<i32>,
}

/// Initial record geometry. StageWorld adds 00431ba0's map-object links after
/// expanded object placement, then appends 004321e0's object records.
pub fn stage11_attack_records(map: &StageMap, objects: &[ObjectCollision]) -> Vec<AttackRecord> {
    let mut records = Vec::with_capacity(map.collision_records.len() + objects.len());
    for record in &map.collision_records {
        records.push(AttackRecord {
            geometry: record.geometry.into(),
            collision_code: record.initial_collision_gate,
            hits_minus_one: 0,
            callback_index: 0,
            has_object: false,
            object_index: None,
        });
    }
    for (index, object) in objects.iter().enumerate() {
        let geometry = match object.geometry {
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
        };
        records.push(AttackRecord {
            geometry,
            collision_code: i16::from(object.collision_code),
            // 004313c0 writes variant-1. The stage-one definition table at
            // 0046f1c8 gives BOXMETL2 variant 2 and the other four models 4.
            hits_minus_one: if object.model_id == 0x260 { 1 } else { 3 },
            callback_index: i16::from(object.callback_index),
            has_object: true,
            object_index: Some(index),
        });
    }
    records
}

/// The movement solver 00437ce0 reads the same +0x0c gate. Rebuild its view
/// from current records after callbacks change a gate, including box breakage.
pub fn movement_shapes(records: &[AttackRecord]) -> Vec<RuntimeShape> {
    records
        .iter()
        .map(|record| RuntimeShape {
            geometry: record.geometry,
            collision_gate: record.collision_code,
        })
        .collect()
}

/// Apply the code-6 callback's collision-record changes after 0043c860.
pub fn sync_broken_box(
    records: &mut [AttackRecord],
    record_index: usize,
    hits_minus_one: i16,
    collision_code: i16,
) -> Result<(), String> {
    let record = records
        .get_mut(record_index)
        .ok_or("attack record index outside stage")?;
    if record.object_index.is_none() || record.collision_code != 6 {
        return Err("attack record is not an active first-level box".into());
    }
    record.hits_minus_one = hits_minus_one;
    record.collision_code = collision_code;
    Ok(())
}

/// Join a selected code-6 contact to 0043c860 and immediately publish the
/// modified collision gate for the next 00437ce0 movement pass.
pub fn dispatch_metal_box(
    records: &mut [AttackRecord],
    contact: Contact,
    metal_box: &mut MetalBox,
    point_fixed: [i32; 3],
    attacker_hits: &mut i16,
    attacker_heading: i16,
    random_values: &[u32; 9],
    events: &mut Vec<Event>,
) -> Result<i32, String> {
    let selected = records
        .get(contact.record_index)
        .ok_or("missing box contact")?;
    if contact.collision_code != 6
        || selected.collision_code != 6
        || selected.object_index != contact.object_index
        || metal_box.model_id != 0x260
    {
        return Err("contact does not select a live first-level metal box".into());
    }
    metal_box.hits_minus_one = selected.hits_minus_one;
    metal_box.collision_code = selected.collision_code;
    let result = pc_breakable_box::hit(
        metal_box,
        point_fixed,
        Some(attacker_hits),
        attacker_heading,
        random_values,
        events,
    );
    sync_broken_box(
        records,
        contact.record_index,
        metal_box.hits_minus_one,
        metal_box.collision_code,
    )?;
    Ok(result)
}

/// 004391c0. This selects the first contact and sets attacker's +0x52 high
/// bit before callback dispatch. `point_fixed` contains X,Y,Z in 16.16 units.
pub fn scan(
    exe: &[u8],
    records: &[AttackRecord],
    point_fixed: Option<[i32; 3]>,
    attacker_flags: &mut u16,
) -> Result<Option<Contact>, String> {
    let Some(point) = point_fixed else {
        return Ok(None);
    };
    if *attacker_flags & 0x8000 != 0 {
        return Ok(None);
    }
    let x = point[0] >> 16;
    let z = point[2] >> 16;
    for (index, record) in records.iter().enumerate() {
        let code = record.collision_code;
        if !(code > 2 || code == 1) || record.hits_minus_one < 0 {
            continue;
        }
        let mut side = None;
        let hit = match record.geometry {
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
            } => pc_collision_math::approximate_distance(x, z, center_x, center_z) < radius,
            RuntimeGeometry::OrientedRectangle {
                center_x,
                center_z,
                half_width_x,
                half_length_z,
                heading_u16,
            } => {
                if !record.has_object {
                    false
                } else {
                    let dx = x.wrapping_sub(center_x);
                    let dz = z.wrapping_sub(center_z);
                    let angle = ((heading_u16 as usize) >> 5) & 0x7ff;
                    let sine = pc_collision_math::sin(exe, angle)?;
                    let cosine = pc_collision_math::cos(exe, angle)?;
                    let local_x = cosine.wrapping_mul(dx).wrapping_add(sine.wrapping_mul(dz)) >> 15;
                    let local_z = cosine.wrapping_mul(dz).wrapping_sub(sine.wrapping_mul(dx)) >> 15;
                    if -half_width_x < local_x
                        && local_x < half_width_x
                        && -half_length_z < local_z
                        && local_z < half_length_z
                    {
                        let angle_point =
                            pc_collision_math::angle_and_distance(exe, local_x, local_z, 0, 0)?
                                .angle_index as i32;
                        let angle_corner = pc_collision_math::angle_and_distance(
                            exe,
                            0,
                            0,
                            half_width_x,
                            -half_length_z,
                        )?
                        .angle_index as i32;
                        side = Some(
                            if angle_point < angle_corner || 0x800 - angle_corner < angle_point {
                                0
                            } else if angle_point < 0x400 - angle_corner {
                                1
                            } else if angle_point < angle_corner + 0x400 {
                                2
                            } else {
                                3
                            },
                        );
                        true
                    } else {
                        false
                    }
                }
            }
        };
        if hit && record.has_object {
            *attacker_flags |= 0x8000;
            return Ok(Some(Contact {
                record_index: index,
                object_index: record.object_index,
                collision_code: code,
                oriented_side: side,
            }));
        }
    }
    Ok(None)
}
