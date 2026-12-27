//! Stage-zero object collision setup translated from PC FUN_004321e0,
//! FUN_00418cc0, FUN_004313c0, and the 0x398 branch of FUN_00411dc0.

use crate::{pc_assets, pc_level_data};
use std::collections::HashSet;

const COLLISION_TABLE_VA: u32 = 0x0046_f1c8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectGeometry {
    Rectangle {
        min_x: i32,
        max_x: i32,
        min_z: i32,
        max_z: i32,
    },
    OrientedRectangle {
        center_x: i32,
        center_z: i32,
        half_width_x: i32,
        half_length_z: i32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectCollision {
    pub source_mpd_offset: usize,
    pub model_id: i16,
    /// Object heading read by FUN_00437ce0 at its attached actor +0x10.
    pub heading_u16: u16,
    pub collision_code: i8,
    pub callback_index: i8,
    /// First payload byte of the PC six-byte collision definition. 004313c0
    /// initializes the mutable hit counter to this value minus one.
    pub initial_hits: u8,
    pub geometry: ObjectGeometry,
}

#[derive(Clone, Copy)]
struct Definition {
    model_id: i16,
    initial_hits: u8,
    collision_code: i8,
    margin: i8,
    callback_index: i8,
}

fn model_name(id: i16) -> Option<&'static str> {
    // Model IDs and records are paired by PC FUN_00412120.
    Some(match id {
        0x260 => "BOXMETL2.MOD", // 00412120 aliases 0x275 to 0x260.
        0x5e => "CAR1BOD1.MOD",
        0x6c => "PCARBOD1.MOD",
        0x46 => "STG1GATE.MOD",
        0x4e => "PICKUP2.MOD",
        0x4f => "JEEP1.MOD",
        0x50 => "BUS.MOD",
        0x51 => "CARRED1.MOD",
        0x52 => "CARBLUE1.MOD",
        0x53 => "POLICAR.MOD",
        0x54 => "TAXI.MOD",
        _ => return None,
    })
}

fn definitions(exe: &[u8]) -> Result<Vec<Definition>, String> {
    let origin = pc_level_data::pe_offset(exe, COLLISION_TABLE_VA)?;
    let mut result = Vec::new();
    for index in 0..1024 {
        let at = origin + index * 6;
        let row = exe.get(at..at + 6).ok_or("short collision definition")?;
        let model_id = i16::from_le_bytes([row[0], row[1]]);
        if model_id == -1 {
            return Ok(result);
        }
        result.push(Definition {
            model_id,
            initial_hits: row[2],
            collision_code: row[3] as i8,
            margin: row[4] as i8,
            callback_index: row[5] as i8,
        });
    }
    Err("collision definition table has no terminator".into())
}

/// Selector written by the in-place traffic definition rebind in 0040D6B0.
pub fn definition_point_probe_selector(exe: &[u8], model: i16) -> Result<i8, String> {
    definitions(exe)?.into_iter().rev().find(|definition| definition.model_id == model)
        .map(|definition| definition.callback_index).ok_or_else(||
            format!("missing collision definition for model {model:#x}"))
}

///004321e0 scans initialized static rows in slot order and00418cc0
///appends one collider for each model found in the source definition table.
///This returns exact scene identities without rebuilding geometry or matching
///MPD offsets/positions (generated children can share those values).
pub fn initial_scene_collision_slots(
    exe: &[u8], models: impl IntoIterator<Item = i32>,
) -> Result<Vec<usize>, String> {
    let definitions=definitions(exe)?;
    Ok(models.into_iter().enumerate().filter_map(|(slot,model)| {
        definitions.iter().any(|row|i32::from(row.model_id)==model).then_some(slot)
    }).collect())
}

fn shape(
    model: &pc_assets::Model,
    model_id: i16,
    definition: Definition,
    x_fixed: i32,
    z_fixed: i32,
) -> Result<ObjectGeometry, String> {
    if model.vertices.is_empty() {
        return Err("empty collision model".into());
    }
    let mut min_x = i32::MAX;
    let mut max_x = i32::MIN;
    let mut min_z = i32::MAX;
    let mut max_z = i32::MIN;
    for vertex in &model.vertices {
        min_x = min_x.min(i32::from(vertex[0]));
        max_x = max_x.max(i32::from(vertex[0]));
        min_z = min_z.min(i32::from(vertex[2]));
        max_z = max_z.max(i32::from(vertex[2]));
    }
    let margin = i32::from(definition.margin);
    min_x = (min_x - margin).min(-0x40);
    max_x = (max_x + margin).max(0x40);
    min_z = (min_z - margin).min(-0x40);
    max_z = (max_z + margin).max(0x40);
    let x = x_fixed >> 16;
    let z = z_fixed >> 16;
    if matches!(definition.collision_code, 10 | 11 | 12 | 13 | 21) || model_id == 0x30d {
        Ok(ObjectGeometry::OrientedRectangle {
            center_x: x,
            center_z: z,
            half_width_x: (max_x - min_x) >> 1,
            half_length_z: (max_z - min_z) >> 1,
        })
    } else {
        Ok(ObjectGeometry::Rectangle {
            min_x: x + min_x,
            max_x: x + max_x,
            min_z: z + min_z,
            max_z: z + max_z,
        })
    }
}

/// Rebuild `004313c0`'s model-sized collision after `0040d6b0` changes a
/// traffic vehicle model. The same executable definition table and original
/// MOD vertices are used by the Stage 11 opening collision loader.
pub fn updated_traffic_collision(
    exe: &[u8], models_wad: &[u8], model_id: i16,
    x_fixed: i32, z_fixed: i32,
) -> Result<ObjectGeometry, String> {
    if !(0x4e..=0x54).contains(&model_id) {
        return Err(format!("PC traffic model {model_id} is not registered"));
    }
    let definition = definitions(exe)?.into_iter()
        .find(|definition| definition.model_id == model_id)
        .ok_or(format!("PC traffic collision definition {model_id} is absent"))?;
    let name = model_name(model_id).ok_or("PC traffic model has no source MOD record")?;
    let model = pc_assets::model(pc_assets::record(models_wad, name)?)?;
    shape(&model, model_id, definition, x_fixed, z_fixed)
}

pub fn stage11_object_collisions(
    exe: &[u8],
    models_wad: &[u8],
    map: &pc_level_data::StageMap,
) -> Result<Vec<ObjectCollision>, String> {
    let definitions = definitions(exe)?;
    let mut collisions = Vec::new();
    for object in &map.objects {
        let mut instances = Vec::new();
        if object.model_id == 0x398 {
            // 00411dc0 replaces the marker and writes two further JEEP1 objects.
            for z in [0xe9a0_0000u32, 0xe720_0000, 0xe490_0000] {
                instances.push((0x4f, 0x5000_0000i32, z as i32, 0xc000));
            }
        } else {
            // 00431ba0 zeroes the object array. 00411dc0 sets these car
            // headings on both the body and its extra non-colliding object.
            let heading = match object.model_id {
                0x5e => 0x4900,
                0x6c => 0xa000,
                _ => 0,
            };
            instances.push((
                object.model_id,
                object.x_fixed_16_16,
                object.z_fixed_16_16,
                heading,
            ));
        }
        for (model_id, x_fixed, z_fixed, heading_u16) in instances {
            let Some(definition) = definitions.iter().find(|row| row.model_id == model_id) else {
                continue;
            };
            let name =
                model_name(model_id).ok_or(format!("unmapped collision model {model_id:#x}"))?;
            let model = pc_assets::model(pc_assets::record(models_wad, name)?)?;
            collisions.push(ObjectCollision {
                source_mpd_offset: object.mpd_offset,
                model_id,
                heading_u16,
                collision_code: definition.collision_code,
                callback_index: definition.callback_index,
                initial_hits: definition.initial_hits,
                geometry: shape(&model, model_id, *definition, x_fixed, z_fixed)?,
            });
        }
    }
    Ok(collisions)
}

/// Common 004321e0 placement-order collider pass for stages without the
/// Stage 11 traffic substitutions. `record_name` is the stage's verified
/// model loader table, kept outside this geometry subsystem.
pub fn stage_object_collisions(
    exe: &[u8],
    models_wad: &[u8],
    map: &pc_level_data::StageMap,
    record_name: impl Fn(i16) -> Option<&'static str>,
) -> Result<Vec<ObjectCollision>, String> {
    stage_object_collisions_with_pose(exe, models_wad, map, record_name, |_, z| (0, z))
}

/// Apply a stage's verified object initializer before creating ordered
/// colliders. The caller keeps stage content outside the shared shape loader.
pub fn stage_object_collisions_with_pose(
    exe: &[u8],
    models_wad: &[u8],
    map: &pc_level_data::StageMap,
    record_name: impl Fn(i16) -> Option<&'static str>,
    initial_pose: impl Fn(i16, i32) -> (u16, i32),
) -> Result<Vec<ObjectCollision>, String> {
    let definitions = definitions(exe)?;
    let mut collisions = Vec::new();
    for object in &map.objects {
        let Some(definition) = definitions.iter().find(|row| row.model_id == object.model_id) else {
            continue;
        };
        let name = record_name(object.model_id)
            .ok_or_else(|| format!("unmapped collision model {} at MPD {:#x}", object.model_id, object.mpd_offset))?;
        let model = pc_assets::model(pc_assets::record(models_wad, name)?)?;
        let (heading_u16, z_fixed) = initial_pose(object.model_id, object.z_fixed_16_16);
        collisions.push(ObjectCollision {
            source_mpd_offset: object.mpd_offset,
            model_id: object.model_id,
            heading_u16,
            collision_code: definition.collision_code,
            callback_index: definition.callback_index,
            initial_hits: definition.initial_hits,
            geometry: shape(&model, object.model_id, *definition, object.x_fixed_16_16, z_fixed)?,
        });
    }
    Ok(collisions)
}

/// Final static-pool values consumed in order by PC `004321e0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InitializedCollisionPlacement {
    pub source_mpd_offset: usize,
    pub model_id: i16,
    pub x_fixed: i32,
    pub z_fixed: i32,
    pub heading_u16: u16,
}

/// Build `004321e0` collisions from final static-pool values. The caller
/// owns map initialization and supplies pool order, final model and pose.
pub fn initialized_object_collisions(
    exe: &[u8],
    models_wad: &[u8],
    placements: impl IntoIterator<Item = InitializedCollisionPlacement>,
    record_name: impl Fn(i16) -> Option<&'static str>,
) -> Result<Vec<ObjectCollision>, String> {
    let definitions = definitions(exe)?;
    let mut collisions = Vec::new();
    let mut seen_offsets = HashSet::new();
    for (slot, placement) in placements.into_iter().enumerate() {
        let model_id = placement.model_id;
        let Some(definition) = definitions.iter().find(|row| row.model_id == model_id) else {
            continue;
        };
        if !seen_offsets.insert(placement.source_mpd_offset) {
            return Err(format!(
                "colliding ordered objects share MPD origin {:#x}; assign distinct slot-based prop IDs",
                placement.source_mpd_offset
            ));
        }
        let name = record_name(model_id).ok_or_else(|| {
            format!("unmapped collision model {model_id:#x} at ordered slot {slot}")
        })?;
        let model = pc_assets::model(pc_assets::record(models_wad, name)?)?;
        collisions.push(ObjectCollision {
            source_mpd_offset: placement.source_mpd_offset,
            model_id,
            heading_u16: placement.heading_u16,
            collision_code: definition.collision_code,
            callback_index: definition.callback_index,
            initial_hits: definition.initial_hits,
            geometry: shape(&model, model_id, *definition, placement.x_fixed, placement.z_fixed)?,
        });
    }
    Ok(collisions)
}
