//! The car's second body transition, from PC callback 0043ceb0.
//!
//! This plans source-ordered item spawns. The object contact system owns the
//! body state change; the item system owns allocation and later pickup/use.

use super::world_collision::FixedPoint;
use fighting_force_pc_core::{pc_car_breakout, pc_stage_initial_state};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CarBreakoutInput {
    /// Source object placement fields +0x04/+0x0c, in signed 16.16 units.
    pub position: FixedPoint,
    pub heading: i16,
    /// The model before this contact: 0x5f or 0x6d.
    pub closed_model: i32,
    /// PC DAT_00c5a6b8, not the archive's numbered StageId.
    pub stage_state: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LoosePartSpawn {
    pub model_id: i32,
    pub position: [i32; 3],
    pub heading: i16,
    /// Source item record +0x12; four model-0x69 parts receive 0x4000.
    pub source_field_12: Option<i16>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BreakoutPickupSpawn {
    pub model_id: i32,
    pub position: [i32; 3],
    pub heading: i16,
    pub use_count: i16,
    /// Post-allocation source item fields; preserve them until their meaning
    /// is translated in the dynamic item subsystem.
    pub source_field_18: i16,
    pub source_field_20: i16,
    pub source_field_22: i16,
}

impl BreakoutPickupSpawn {
    pub fn ground_position(self) -> FixedPoint {
        FixedPoint {
            x: self.position[0],
            z: self.position[2],
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CarBreakoutPlan {
    pub opened_model: i32,
    /// The source collision record +0x10 resets to three after the contact.
    pub source_hit_counter: i16,
    /// The following36-byte scene record's model changes to the null model
    /// after all spawns. Object+0x24 is the NEXT record, not an own field.
    pub following_model: i32,
    pub sound_id: i32,
    /// The five 00431310 allocations must precede the optional 00431290.
    pub loose_parts: [LoosePartSpawn; 5],
    pub pickup: Option<BreakoutPickupSpawn>,
}

impl CarBreakoutPlan {
    /// Calculate source requests using the original executable's angle table.
    /// No item pool mutation occurs until a caller applies the plan.
    pub fn from_pc(executable: &[u8], input: CarBreakoutInput) -> Result<Self, String> {
        let opened_model = match input.closed_model {
            0x5f => 0x60,
            0x6d => 0x6e,
            other => {
                return Err(format!(
                    "car breakout requires closed model 0x5f or 0x6d, got {other:#x}"
                ));
            }
        };
        let source = pc_car_breakout::breakout_spawns(
            executable,
            input.position.x,
            input.position.z,
            input.heading,
            opened_model,
            input.stage_state,
        )?;
        let loose_parts = source.items.map(|item| LoosePartSpawn {
            model_id: item.model_id,
            position: item.position,
            heading: item.heading,
            source_field_12: item.item_field_12,
        });
        let pickup = source.pickup.map(|item| BreakoutPickupSpawn {
            model_id: item.model_id,
            position: item.position,
            heading: item.heading,
            use_count: i16::from(pc_stage_initial_state::item_default_use_count(
                item.model_id as i16,
            )),
            source_field_18: item.field_18,
            source_field_20: item.field_20,
            source_field_22: item.field_22,
        });
        Ok(Self {
            opened_model,
            source_hit_counter: 3,
            following_model: 0x37,
            sound_id: 0x74,
            loose_parts,
            pickup,
        })
    }
}


