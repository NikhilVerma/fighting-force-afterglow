//! Live adapter for the source code-11 vehicle shell callback `0043d4a0`.

use fighting_force_pc_core::{
    pc_car_transition_effects::transformed_point,
    pc_object_interactions::WORLD_ITEM_SLOTS,
    pc_scene_matrix::SceneMatrix,
    pc_vehicle_shell_hit::{
        self, PartRequest, ShellCollision, ShellDraw, ShellObject, ShellRuntime, ShellWorld,
    },
};

use super::super::world_collision::FixedPoint;
use super::world_effects::WorldEffects;
use super::world_items::{ItemLocation, SourceItemSpawn, WorldItem, WorldItems};
use crate::enemy_combat::CombatDirector;
use crate::game_audio::SoundCueQueue;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ShellApplyOutcome {
    pub return_code: i32,
    pub failed_part_allocations: usize,
    pub discarded_part_fields: usize,
}

struct ShellHost<'a> {
    exe: &'a [u8],
    camera_yaw: i16,
    items: &'a mut WorldItems,
    effects: &'a mut WorldEffects,
    combat: &'a mut CombatDirector,
    sounds: &'a mut SoundCueQueue,
    matrix: Option<SceneMatrix>,
    failed_part_allocations: usize,
    discarded_part_fields: usize,
}

impl ShellRuntime for ShellHost<'_> {
    type Error = String;

    fn impact(&mut self, model: i32, point: [i32; 3]) -> Result<(), String> {
        self.items
            .spawn_impact_flash(model, point, self.camera_yaw)?;
        Ok(())
    }

    fn particle(&mut self, point: [i32; 3], heading: i16) -> Result<(), String> {
        self.effects.prop_hit_particle(point, heading, self.combat)
    }

    fn sound(&mut self, id: i32, volume: i32, pitch: i32) -> Result<(), String> {
        self.sounds.push(id, volume, pitch);
        Ok(())
    }

    fn stop_sound(&mut self, zero_based_handle: i32) -> Result<(), String> {
        self.sounds.stop(zero_based_handle);
        Ok(())
    }

    fn begin_transform(&mut self, heading: i16) -> Result<(), String> {
        let mut matrix = SceneMatrix::identity();
        matrix.rotate_x(self.exe, 0x8000).map_err(str::to_owned)?;
        matrix
            .rotate_y(self.exe, i32::from(heading))
            .map_err(str::to_owned)?;
        self.matrix = Some(matrix);
        Ok(())
    }

    fn transform(&mut self, local: [i32; 3]) -> Result<[i32; 3], String> {
        let matrix = self
            .matrix
            .as_ref()
            .ok_or("vehicle shell transform outside matrix frame")?;
        Ok(transformed_point(matrix, local))
    }

    fn end_transform(&mut self) -> Result<(), String> {
        self.matrix = None;
        Ok(())
    }

    fn draw(&mut self, _source: ShellDraw) -> Result<u32, String> {
        Ok(self.combat.shared_random_word())
    }

    fn debris(&mut self, position: [i32; 3]) -> Result<(), String> {
        self.effects.shell_debris(position, self.combat)
    }

    fn allocate_part(&mut self, part: PartRequest) -> Result<i32, String> {
        let free = self
            .items
            .slots
            .iter()
            .position(|item| item.location == ItemLocation::Removed)
            .or_else(|| {
                (self.items.slots.len() < WORLD_ITEM_SLOTS).then_some(self.items.slots.len())
            });
        let Some(slot) = free else {
            self.failed_part_allocations += 1;
            return Ok(-1);
        };
        let item = WorldItem {
            model_id: part.model,
            position: FixedPoint {
                x: part.position[0],
                z: part.position[2],
            },
            y_fixed: part.position[1],
            heading: part.heading,
            use_count: 0,
            bounce_count: 0,
            location: ItemLocation::LoosePart,
            free_motion: None,
            missile: None,
            smoke: None,
            scene_debris:None, source_spawn:Some(SourceItemSpawn {
                y_fixed: part.position[1],
                heading: part.heading,
                field_12: None,
                field_18: None,
                field_20: None,
                field_22: None,
            }),
        };
        if slot == self.items.slots.len() {
            self.items.slots.push(item);
        } else {
            self.items.slots[slot] = item;
        }
        Ok(slot as i32)
    }

    fn write_part_field_12(&mut self, slot: i32, value: i16) -> Result<(), String> {
        if slot == -1 {
            self.discarded_part_fields += 1;
            return Ok(());
        }
        let item = self
            .items
            .slots
            .get_mut(slot as usize)
            .ok_or_else(|| format!("vehicle shell part slot {slot} outside PC pool"))?;
        item.source_spawn
            .as_mut()
            .ok_or("vehicle shell part lacks source fields")?
            .field_12 = Some(value);
        Ok(())
    }
}

pub fn apply(
    collision: &mut ShellCollision,
    object: &mut ShellObject,
    contact: &mut [i32; 4],
    attacker: Option<(&mut i16, i16)>,
    world: &mut ShellWorld,
    exe: &[u8],
    camera_yaw: i16,
    items: &mut WorldItems,
    effects: &mut WorldEffects,
    combat: &mut CombatDirector,
    sounds: &mut SoundCueQueue,
) -> Result<ShellApplyOutcome, String> {
    let mut host = ShellHost {
        exe,
        camera_yaw,
        items,
        effects,
        combat,
        sounds,
        matrix: None,
        failed_part_allocations: 0,
        discarded_part_fields: 0,
    };
    let return_code = pc_vehicle_shell_hit::hit(
        Some(collision),
        Some(object),
        Some(contact),
        attacker,
        world,
        &mut host,
    )?;
    Ok(ShellApplyOutcome {
        return_code,
        failed_part_allocations: host.failed_part_allocations,
        discarded_part_fields: host.discarded_part_fields,
    })
}
