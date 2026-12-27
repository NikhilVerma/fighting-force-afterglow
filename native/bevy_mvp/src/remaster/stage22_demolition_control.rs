//!43B770 index6 demolition and its authored scene emitters. All scene and
//!effect mutations borrow their existing owners; no private frame/phase clock.
use super::*;
use fighting_force_pc_core::pc_stage22_demolition as source;
use scene_update_order::{SceneOwner, SceneUpdateOrder};
#[derive(Resource, Clone, Debug)]
pub(crate) struct Stage22Demolition {
    smoke_points: Vec<[i32; 3]>,
}
fn row(
    world: &World,
    slot: usize,
) -> Result<&fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject, String> {
    let order = world.resource::<SceneUpdateOrder>();
    let SceneOwner::StaticRow { row } = order.owner(order.slot(slot)?)? else {
        return Err("Stage22 scene cell has a competing physical/specialized owner".into());
    };
    if row.index() != slot {
        return Err("Stage22 sparse identity differs from source slot".into());
    }
    world
        .resource::<static_scene_rows::StaticSceneRows>()
        .row(slot)
        .ok_or("Stage22 actual scene cell absent".into())
}
pub(crate) fn install(world: &mut World) -> Result<(), String> {
    if world.resource::<StageBlueprint>().stage_id.campaign_index() != Some(6) {
        world.remove_resource::<Stage22Demolition>();
        return Ok(());
    }
    let count = world.resource::<SceneUpdateOrder>().len();
    for slot in 0..count {
        row(world, slot)?;
    }
    let smoke_points = source::truck_smoke_points(world.resource::<WorldCollision>().executable())?;
    world.insert_resource(Stage22Demolition { smoke_points });
    Ok(())
}
pub(crate) fn validate(world: &World) -> Result<(), String> {
    world
        .get_resource::<Stage22Demolition>()
        .ok_or("Stage22 actual demolition/emitter service absent")?;
    for slot in 0..world.resource::<SceneUpdateOrder>().len() {
        row(world, slot)?;
    }
    Ok(())
}
struct Host<'a> {
    world: &'a mut World,
}
impl source::DemolitionHost for Host<'_> {
    type Error = String;
    fn scene_count(&mut self) -> Result<usize, String> {
        Ok(self.world.resource::<SceneUpdateOrder>().len())
    }
    fn model(&mut self, slot: usize) -> Result<i32, String> {
        Ok(row(self.world, slot)?.model_id)
    }
    fn position(&mut self, slot: usize) -> Result<[i32; 2], String> {
        let row = row(self.world, slot)?;
        Ok([row.position.x, row.position.z])
    }
    fn sound(&mut self) -> Result<(), String> {
        self.world
            .resource_mut::<SoundCueQueue>()
            .push(0x13, 255, 0x1800);
        Ok(())
    }
    fn feedback(&mut self) -> Result<(), String> {
        let mut run = self.world.resource_mut::<StageRun>();
        run.prop_effect_frames = 16;
        run.prop_shake = 4;
        Ok(())
    }
    fn random_word(&mut self) -> Result<u32, String> {
        Ok(self
            .world
            .resource_mut::<CombatDirector>()
            .shared_random_word())
    }
    fn fragment(&mut self, model: i32, position: [i32; 3]) -> Result<(), String> {
        let exe = self.world.resource::<WorldCollision>().executable_handle();
        self.world
            .resource_scope(|world, effects: Mut<WorldEffects>| {
                let mut effects = effects;
                effects.prop_fragment(
                    &exe,
                    model,
                    position,
                    &mut world.resource_mut::<CombatDirector>(),
                )
            })
    }
    fn retire(&mut self, slot: usize) -> Result<(), String> {
        self.world
            .resource_mut::<static_scene_rows::StaticSceneRows>()
            .row_mut(slot)
            .ok_or("demolition row disappeared")?
            .model_id = 55;
        Ok(())
    }
}
pub(crate) fn advance(world: &mut World) -> Result<(), String> {
    validate(world)?;
    let run = world.resource::<StageRun>();
    let frame = run.ticks.wrapping_add(1) as i32;
    let phase = i32::from(run.stage22_started);
    source::advance(frame, phase, &mut Host { world })?;
    Ok(())
}
pub(crate) fn validate_emitter(world: &World, slot: usize) -> Result<(), String> {
    world
        .get_resource::<Stage22Demolition>()
        .ok_or("Stage22 emitter profile absent")?;
    let callback = fighting_force_pc_core::pc_item_update_registry::callback_address(
        row(world, slot)?.model_id,
    )?;
    if !matches!(callback, Some(0x41d3a0 | 0x41d400)) {
        return Err("Stage22 source row has no authored emitter callback".into());
    }
    Ok(())
}
pub(crate) fn advance_emitter(world: &mut World, slot: usize) -> Result<(), String> {
    validate_emitter(world, slot)?;
    let object = *row(world, slot)?;
    let exe = world.resource::<WorldCollision>().executable_handle();
    match fighting_force_pc_core::pc_item_update_registry::callback_address(object.model_id)? {
        Some(0x41d3a0) => {
            let p = [
                object.position.x,
                object.position.y.wrapping_sub(0x500000),
                object.position.z,
            ];
            world.resource_scope(|world, effects: Mut<WorldEffects>| {
                let mut effects = effects;
                effects.stage22_water(
                    &exe,
                    p,
                    object.orientation.yaw as i16,
                    &mut world.resource_mut::<CombatDirector>(),
                )
            })?;
            let phase = object.initializer.at_16.wrapping_add(8) & 2047;
            let heading = ((fighting_force_pc_core::pc_collision_math::sin(&exe, phase as usize)?
                as i16)
                >> 2)
                .wrapping_add(1024);
            let mut rows = world.resource_mut::<static_scene_rows::StaticSceneRows>();
            let row = rows.row_mut(slot).ok_or("water cannon row disappeared")?;
            row.initializer.at_16 = phase;
            row.orientation.yaw = heading as u16;
        }
        Some(0x41d400) => {
            if world.resource::<StageRun>().ticks.wrapping_add(1) & 1 != 0 {
                return Ok(());
            }
            let word = world.resource_mut::<CombatDirector>().shared_random_word();
            let points = &world.resource::<Stage22Demolition>().smoke_points;
            let index = word as usize % points.len();
            let offset = points[index];
            world
                .resource_mut::<static_scene_rows::StaticSceneRows>()
                .row_mut(slot)
                .ok_or("truck smoke row disappeared")?
                .initializer
                .at_1a = (index as i16).wrapping_mul(3);
            let p = [
                object.position.x.wrapping_add(offset[0]),
                object
                    .position
                    .y
                    .wrapping_add(offset[1])
                    .wrapping_add(((word & 0x3f00) as i32).wrapping_mul(256)),
                object.position.z.wrapping_add(offset[2]),
            ];
            world.resource_mut::<WorldEffects>().stage22_truck_smoke(p);
        }
        _ => return Err("Stage22 emitter callback changed during dispatch".into()),
    }
    Ok(())
}

