//! Live adapter for the PC collision-code-9 breakable prop callback.
//! Callback callees run in source order against the shared item/effect pools.

use fighting_force_pc_core::{
    pc_breakable_prop::{
        self, ItemField, ItemRequest, PropCollision, PropDraw, PropObject, PropRuntime, PropWorld,
    },
    pc_object_interactions::WORLD_ITEM_SLOTS,
    pc_stage_initial_state::item_default_use_count,
};

use super::super::car_breakout::BreakoutPickupSpawn;
use super::super::world_collision::FixedPoint;
use super::free_item_motion::FreeItemMotion;
use super::world_effects::WorldEffects;
use super::world_items::{ItemLocation, SourceItemSpawn, WorldItem, WorldItems};
use crate::enemy_combat::CombatDirector;
use crate::game_audio::SoundCueQueue;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PropApplyOutcome {
    pub hit: bool,
    /// `00431290` returned -1; no item record was available.
    pub failed_item_allocations: usize,
    /// The PC writes before its item array after -1. The host records these
    /// requests without writing outside the 64-slot item pool.
    pub discarded_item_fields: usize,
}

struct PropHost<'a> {
    exe: &'a [u8],
    camera_yaw: i16,
    items: &'a mut WorldItems,
    effects: &'a mut WorldEffects,
    combat: &'a mut CombatDirector,
    sounds: &'a mut SoundCueQueue,
    failed_item_allocations: usize,
    discarded_item_fields: usize,
}

fn motion_for(item: &WorldItem) -> FreeItemMotion {
    let source = item.source_spawn.expect("prop item retains source fields");
    FreeItemMotion::car_breakout(BreakoutPickupSpawn {
        model_id: item.model_id,
        position: [item.position.x, item.y_fixed, item.position.z],
        heading: item.heading,
        use_count: item.use_count,
        source_field_18: source.field_18.unwrap_or(0),
        source_field_20: source.field_20.unwrap_or(0),
        source_field_22: source.field_22.unwrap_or(0),
    })
}

impl PropRuntime for PropHost<'_> {
    type Error = String;

    fn impact(&mut self, model: i32, position: [i32; 3]) -> Result<(), String> {
        self.items
            .spawn_impact_flash(model, position, self.camera_yaw)?;
        Ok(())
    }

    fn particle(&mut self, position: [i32; 3], heading: i16) -> Result<(), String> {
        self.effects
            .prop_hit_particle(position, heading, self.combat)
    }

    fn sound(&mut self, id: i32, volume: i32, pitch: i32) -> Result<(), String> {
        self.sounds.push(id, volume, pitch);
        Ok(())
    }

    fn break_effect(&mut self, model: i32, position: [i32; 3]) -> Result<(), String> {
        self.effects.prop_break_effect(model, position);
        Ok(())
    }

    fn draw(&mut self, _source: PropDraw) -> Result<u32, String> {
        Ok(self.combat.shared_random_word())
    }

    fn fragment(&mut self, model: i32, position: [i32; 3]) -> Result<(), String> {
        self.effects
            .prop_fragment(self.exe, model, position, self.combat)
    }

    fn allocate_item(&mut self, request: ItemRequest) -> Result<i32, String> {
        let free = self
            .items
            .slots
            .iter()
            .position(|item| item.location == ItemLocation::Removed)
            .or_else(|| {
                (self.items.slots.len() < WORLD_ITEM_SLOTS).then_some(self.items.slots.len())
            });
        let Some(slot) = free else {
            self.failed_item_allocations += 1;
            return Ok(-1);
        };
        let use_count = if (0x24b..=0x254).contains(&request.model) {
            300
        } else {
            i16::from(item_default_use_count(request.model as i16))
        };
        let mut item = WorldItem {
            model_id: request.model,
            position: FixedPoint {
                x: request.position[0],
                z: request.position[2],
            },
            y_fixed: request.position[1],
            heading: request.angle,
            use_count,
            bounce_count: 0,
            location: ItemLocation::Dropped,
            free_motion: None,
            missile: None,
            smoke: None,
            scene_debris:None, source_spawn:Some(SourceItemSpawn {
                y_fixed: request.position[1],
                heading: request.angle,
                field_12: None,
                field_18: None,
                field_20: None,
                field_22: None,
            }),
        };
        item.free_motion = Some(motion_for(&item));
        if slot == self.items.slots.len() {
            self.items.slots.push(item);
        } else {
            self.items.slots[slot] = item;
        }
        Ok(slot as i32)
    }

    fn write_item(&mut self, slot: i32, field: ItemField, value: i16) -> Result<(), String> {
        if slot == -1 {
            self.discarded_item_fields += 1;
            return Ok(());
        }
        let item = self
            .items
            .slots
            .get_mut(slot as usize)
            .ok_or_else(|| format!("prop item slot {slot} outside PC pool"))?;
        let source = item
            .source_spawn
            .as_mut()
            .ok_or("prop item lacks source spawn")?;
        match field {
            ItemField::Field18 => source.field_18 = Some(value),
            ItemField::Field20 => source.field_20 = Some(value),
            ItemField::Field22 => source.field_22 = Some(value),
        }
        item.free_motion = Some(motion_for(item));
        Ok(())
    }
}

pub fn apply(
    collision: &mut PropCollision,
    object: &mut PropObject,
    contact: [i32; 3],
    attacker: Option<(&mut i16, i16)>,
    world: &mut PropWorld,
    exe: &[u8],
    camera_yaw: i16,
    items: &mut WorldItems,
    effects: &mut WorldEffects,
    combat: &mut CombatDirector,
    sounds: &mut SoundCueQueue,
) -> Result<PropApplyOutcome, String> {
    let mut host = PropHost {
        exe,
        camera_yaw,
        items,
        effects,
        combat,
        sounds,
        failed_item_allocations: 0,
        discarded_item_fields: 0,
    };
    let hit = pc_breakable_prop::hit(
        Some(collision),
        Some(object),
        Some(contact),
        attacker,
        world,
        &mut host,
    )?;
    Ok(PropApplyOutcome {
        hit,
        failed_item_allocations: host.failed_item_allocations,
        discarded_item_fields: host.discarded_item_fields,
    })
}
