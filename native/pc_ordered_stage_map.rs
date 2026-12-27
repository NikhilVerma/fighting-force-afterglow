//! One ordered `00431ba0` placement walk for stages whose pre-initializer
//! callback branches have been classified. The caller owns the live PC RNG.

use crate::pc_rng::PcRng;
use crate::pc_scene_static_initializer::{
    apply_source_initializer, InitializerTables, SourceSceneObject,
};
use crate::pc_vehicle_shell_init::{expand_shell, SceneObject as VehicleSceneObject};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BoundPlacement {
    pub mpd_offset: usize,
    pub model_id: i16,
    pub x_fixed: i32,
    pub z_fixed: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GeneratedBy {
    Placement,
    VehicleShell00411dc0,
    SimpleChild00411dc0,
    Expanded004065f0,
    StaticInitializer0041c330,
    ///Stage-index1 post-placement row; it has no MPD placement or parent.
    StageTail00431dd8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObjectOrigin {
    ///No MPD offset exists for StageTail00431dd8 (stored as usize::MAX).
    pub mpd_offset: usize,
    pub generated_by: GeneratedBy,
    pub parent_slot: Option<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InitialGroundItem {
    pub mpd_offset: usize,
    pub model_id: i16,
    pub x_fixed: i32,
    pub z_fixed: i32,
    pub heading: i16,
    pub use_count: i16,
    /// `00431ba0` writes `00c7888c` first for models 587..596, then
    /// overwrites the record with the RNG heading before returning.
    pub transient_camera_heading: Option<i16>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OrderedMapInit {
    /// Pre-height-pass PC static objects, in object pool slot order.
    pub objects: Vec<SourceSceneObject>,
    pub origins: Vec<ObjectOrigin>,
    /// Dynamic free-item pool records, in first-free-slot order.
    pub items: Vec<InitialGroundItem>,
    pub post_load_rng_state: u32,
    /// Object selected by004065f0 for the later army-truck callback.
    pub army_truck_slot: Option<usize>,
    /// Helicopter selected by00411dc0 for scripted flight.
    pub helicopter_slot: Option<usize>,
}

/// A source branch in either earlier helper needs its own typed adapter.
/// Refuse it instead of treating an unknown expansion as a no-op.
fn check_pre_initializer_capability(model: i16) -> Result<(), String> {
    let model = i32::from(model);
    if matches!(model, 0x89 | 0x8a | 0x297 | 0x85 | 0x10c | 0x5e | 0x5f | 0x6c | 0x6d | 0x2d0 | 0xd3 | 0x310 | 0x18e | 0x30d | 0x155 | 0x1ad | 0x1af)
        || (0x38f..=0x392).contains(&model) {
        return Ok(());
    }
    if matches!(
        model,
        0x398
            | 0x5e
            | 0x5f
            | 0x6c
            | 0x6d
            | 0x3e
            | 0x85
            | 0x297
            | 0x308
            | 0x310
            | 0x18e
            | 0x1ad
            | 0x1af
            | 0x89
            | 0x8a
            | 0x155
            | 0x10c
            | 0x167
            | 0x30d
    )
    {
        return Err(format!(
            "source model {model:#x} reaches an unjoined 00411dc0/004065f0 branch"
        ));
    }
    Ok(())
}

/// `placements` must be bound MPD entries in file order. `item_uses` reads
/// the initialized PC table `00c6d0e4 + model`; its values are not inferred
/// from the stage ID. The current camera heading is a retained caller input.
pub fn initialize_ordered_placements(
    placements: &[BoundPlacement],
    random: &mut PcRng,
    current_camera_heading: i16,
    tables: &InitializerTables<'_>,
    item_uses: &impl Fn(i16) -> Result<i16, String>,
) -> Result<OrderedMapInit, String> {
    let mut objects = Vec::new();
    let mut origins = Vec::new();
    let mut items = Vec::new();
    let mut army_truck_slot = None;
    let mut helicopter_slot = None;
    for placement in placements {
        let model = placement.model_id;
        if (0x1dd..=0x232).contains(&model) || (0x24b..=0x254).contains(&model) {
            if items.len() >= 64 {
                return Err("PC free-item pool is full".into());
            }
            let second_range = (0x24b..=0x254).contains(&model);
            let use_count = if second_range { 300 } else { item_uses(model)? };
            let heading = random.next_word().wrapping_mul(2) as i16;
            items.push(InitialGroundItem {
                mpd_offset: placement.mpd_offset,
                model_id: model,
                x_fixed: placement.x_fixed,
                z_fixed: placement.z_fixed,
                heading,
                use_count,
                transient_camera_heading: second_range.then_some(current_camera_heading),
            });
            continue;
        }
        //411DC0 models89/8A only register the last left/right placement.
        //No scene-row writes occur; office_exit_door binds their exact origins.
        check_pre_initializer_capability(model)?;
        if objects.len() >= 128 {
            return Err("PC static-object pool is full".into());
        }
        let base_slot = objects.len();
        objects.push(SourceSceneObject::placement(
            i32::from(model),
            placement.x_fixed,
            placement.z_fixed,
        ));
        origins.push(ObjectOrigin {
            mpd_offset: placement.mpd_offset,
            generated_by: GeneratedBy::Placement,
            parent_slot: None,
        });

        //00431ba0 passes the next free row to00411dc0. Its negative
        //offsets therefore rewrite this placement, not an earlier placement.
        if (0x38f..=0x392).contains(&model) {
            objects[base_slot].model_id = 0x32d;
            objects[base_slot].orientation.yaw = tables.barrier_yaws[(model - 0x38f) as usize];
        }
        // `00411dc0` runs before `004065f0` and `0041c330`.
        if model==0x85 {
            //411DC0 retains this base slot (C74CF8), then appends three
            //matching platforms and four complementary wall sections.
            if objects.len()+7>128{return Err("PC hall expansion exceeds static-object pool".into())}
            for child_model in [0x85,0x85,0x85,0x86,0x86,0x86,0x86]{
                objects.push(SourceSceneObject::placement(child_model,placement.x_fixed,placement.z_fixed));
                origins.push(ObjectOrigin{mpd_offset:placement.mpd_offset,generated_by:GeneratedBy::VehicleShell00411dc0,parent_slot:Some(base_slot)});
            }
        }else if model==0x297{
            if objects.len()>=128{return Err("PC mirrored section exceeds static-object pool".into())}
            let mut child=SourceSceneObject::placement(0x297,placement.x_fixed.wrapping_neg(),placement.z_fixed);
            child.orientation.yaw=0x8000;objects.push(child);
            origins.push(ObjectOrigin{mpd_offset:placement.mpd_offset,generated_by:GeneratedBy::VehicleShell00411dc0,parent_slot:Some(base_slot)});
        }else if matches!(model, 0x5e | 0x5f | 0x6c | 0x6d | 0x2d0) {
            if objects.len() >= 128 {
                return Err("PC static-object pool is full".into());
            }
            let mut body = VehicleSceneObject {
                model: objects[base_slot].model_id,
                position: [
                    objects[base_slot].position.x,
                    objects[base_slot].position.y,
                    objects[base_slot].position.z,
                ],
                heading: objects[base_slot].orientation.yaw as i16,
            };
            let mut following = VehicleSceneObject {
                model: 0,
                position: [0; 3],
                heading: 0,
            };
            let count = expand_shell(
                i32::from(model),
                placement.x_fixed,
                placement.z_fixed,
                &mut body,
                &mut following,
            );
            if count != 1 {
                return Err("PC vehicle shell expansion count changed".into());
            }
            objects[base_slot].orientation.yaw = body.heading as u16;
            let mut child = SourceSceneObject::placement(
                following.model,
                following.position[0],
                following.position[2],
            );
            child.position.y = following.position[1];
            child.orientation.yaw = following.heading as u16;
            objects.push(child);
            origins.push(ObjectOrigin {
                mpd_offset: placement.mpd_offset,
                generated_by: GeneratedBy::VehicleShell00411dc0,
                parent_slot: Some(base_slot),
            });
        } else if matches!(model,0xd3 | 0x310 | 0x18e | 0x1ad | 0x1af) {
            if objects.len() >= 128 {
                return Err("PC static-object pool is full".into());
            }
            objects.push(SourceSceneObject::placement(
                match model {0xd3=>0xd4,0x18e=>0x18f,0x1ad|0x1af=>0x1b1,_=>0x30f},
                placement.x_fixed,
                placement.z_fixed,
            ));
            origins.push(ObjectOrigin {
                mpd_offset: placement.mpd_offset,
                generated_by: GeneratedBy::SimpleChild00411dc0,
                parent_slot: Some(base_slot),
            });
        }

        //004065f0 expands model0x10c into three rows with part selectors
        //0/1/2. The last part has a source-fixed X, not a placement offset.
        if model == 0x10c {
            if objects.len() + 2 > 128 {
                return Err("PC static-object pool is full".into());
            }
            objects[base_slot].initializer.at_1e = 0;
            for (part, x) in [(1, placement.x_fixed), (2, 0xf3800000u32 as i32)] {
                let mut child = SourceSceneObject::placement(i32::from(model), x, placement.z_fixed);
                child.initializer.at_1e = part;
                objects.push(child);
                origins.push(ObjectOrigin {
                    mpd_offset: placement.mpd_offset,
                    generated_by: GeneratedBy::Expanded004065f0,
                    parent_slot: Some(base_slot),
                });
            }
        }

        if model==0x155 { helicopter_slot=Some(base_slot); }

        //004065f0 stores the last army-truck object pointer and its yaw.
        //Preserve the identity as a pool index, not an emulated address.
        if model==0x30d {
            objects[base_slot].orientation.yaw=0xc000;
            army_truck_slot=Some(base_slot);
        }
        let appended = apply_source_initializer(
            &mut objects,
            base_slot,
            i32::from(model),
            tables,
            &mut || random.next_word(),
        )?;
        if appended > 1 {
            return Err("0041c330 appended more than one row".into());
        }
        if appended == 1 {
            origins.push(ObjectOrigin {
                mpd_offset: placement.mpd_offset,
                generated_by: GeneratedBy::StaticInitializer0041c330,
                parent_slot: Some(base_slot),
            });
        }
    }
    if objects.len() != origins.len() {
        return Err("object origin count differs".into());
    }
    Ok(OrderedMapInit {
        objects,
        origins,
        items,
        post_load_rng_state: random.state(),
        army_truck_slot,
        helicopter_slot,
    })
}
