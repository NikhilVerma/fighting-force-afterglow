//!Paired actual sparse scene owners; no second door-heading/latch state.
use super::*;
use fighting_force_pc_core::pc_office_exit_door as core;
fn binding(world: &World, caller: usize) -> Result<(usize, usize), String> {
    let rows = world
        .get_resource::<static_scene_rows::StaticSceneRows>()
        .ok_or("office door actual sparse rows absent")?;
    let order = world
        .get_resource::<scene_update_order::SceneUpdateOrder>()
        .ok_or("office door source order absent")?;
    //411DC0 retains LAST matching placement, not firstmodel/position matching.
    let mut left = None;
    let mut right = None;
    for slot in 0..order.len() {
        let origin = order.initialized_origin(order.slot(slot)?)?;
        if origin.generated_by
            != fighting_force_pc_core::pc_ordered_stage_map::GeneratedBy::Placement
        {
            continue;
        }
        if let Some(row) = rows.initial_row(slot) {
            match row.model_id {
                0x89 => left = Some(slot),
                0x8a => right = Some(slot),
                _ => {}
            }
        }
    }
    let (left, right) = (
        left.ok_or("office left source registration absent")?,
        right.ok_or("office right source registration absent")?,
    );
    for slot in [caller, left, right] {
        let Some(scene_update_order::SceneOwner::StaticRow { row }) = order.binding(slot)?.owner
        else {
            return Err("office door actual scene cell belongs to another owner".into());
        };
        if row.index() != slot || rows.row(slot).is_none() {
            return Err("office door source slot reference differs".into());
        }
    }
    if fighting_force_pc_core::pc_item_update_registry::callback_address(
        rows.row(caller).unwrap().model_id,
    )? != Some(0x40e010)
    {
        return Err("office caller has no live40E010".into());
    }
    Ok((left, right))
}
pub(crate) fn validate(world: &World, caller: usize) -> Result<(), String> {
    binding(world, caller)?;
    world
        .get_resource::<StageRun>()
        .ok_or("office door exit/impact owner absent")?;
    world
        .get_resource::<SoundCueQueue>()
        .ok_or("office door actual sound queue absent")?;
    let collision = world
        .get_resource::<WorldCollision>()
        .ok_or("office door actual collision owner absent")?;
    if !collision.scene_door_owns_exit_gate() {
        return Err("office exit gate callback ownership absent".into());
    }
    collision
        .exit_control_record()
        .ok_or("office actual type14 exit record absent")?;
    Ok(())
}
struct Host<'a> {
    world: &'a mut World,
    caller: usize,
    left: usize,
    right: usize,
}
impl core::World for Host<'_> {
    fn exit_requested(&self) -> bool {
        self.world.resource::<StageRun>().exit_barrier_open()
    }
    fn left_heading(&self) -> i16 {
        self.world
            .resource::<static_scene_rows::StaticSceneRows>()
            .row(self.left)
            .unwrap()
            .orientation
            .yaw as i16
    }
    fn latch(&self) -> i16 {
        self.world
            .resource::<static_scene_rows::StaticSceneRows>()
            .row(self.caller)
            .unwrap()
            .initializer
            .at_1e
    }
    fn set_latch(&mut self, v: i16) {
        self.world
            .resource_mut::<static_scene_rows::StaticSceneRows>()
            .row_mut(self.caller)
            .unwrap()
            .initializer
            .at_1e = v;
    }
    fn play(&mut self, id: i32, v: i32, p: i32) -> Result<(), String> {
        self.world.resource_mut::<SoundCueQueue>().play(id, v, p);
        Ok(())
    }
    fn impact(&mut self, v: i32) {
        self.world.resource_mut::<StageRun>().prop_effect_frames = v;
    }
    fn open_exit_gate(&mut self) -> Result<(), String> {
        let record = self
            .world
            .resource::<WorldCollision>()
            .exit_control_record()
            .ok_or("office exit record disappeared")?;
        self.world
            .resource_mut::<WorldCollision>()
            .with_record_gate(record, |gate| *gate = 0)
    }
    fn set_headings(&mut self, l: i16, r: i16) {
        let mut rows = self
            .world
            .resource_mut::<static_scene_rows::StaticSceneRows>();
        rows.row_mut(self.left).unwrap().orientation.yaw = l as u16;
        rows.row_mut(self.right).unwrap().orientation.yaw = r as u16;
    }
}
pub(crate) fn advance(world: &mut World, caller: usize) -> Result<(), String> {
    validate(world, caller)?;
    let (left, right) = binding(world, caller)?;
    core::advance(&mut Host {
        world,
        caller,
        left,
        right,
    })
}
