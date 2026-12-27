//!43B000 post-static cleanup. Rows, gates and player storage retain their
//!existing owners; only the scene index's live prefix becomes shorter.
use super::*;
use scene_update_order::{SceneOwner, SceneUpdateOrder};
#[derive(Resource, Clone, Debug)]
pub(crate) struct Stage12GateCleanup;
fn model(world: &World, owner: SceneOwner) -> Result<i32, String> {
    match owner {
        SceneOwner::Prop(entity) => Ok(world
            .get::<Prop>(entity)
            .ok_or("cleanup Prop absent")?
            .model_id),
        SceneOwner::StaticRow { row } => Ok(world
            .resource::<static_scene_rows::StaticSceneRows>()
            .row(row.index())
            .ok_or("cleanup sparse row absent")?
            .model_id),
        SceneOwner::EnvironmentControl { control } => Ok(world
            .resource::<actor_environment_suffix::EnvironmentControls>()
            .indexed_row(control, world.resource::<StageRun>())
            .ok_or("cleanup environment row absent")?
            .1
            .model_id),
        _ => Err("Stage12 cleanup scene identity has an unsupported actual owner".into()),
    }
}
pub(crate) fn install(world: &mut World) -> Result<(), String> {install_bindings(world,false)}
///43B000 may already have reduced C6F9C0 while retaining all allocated rows.
///Restore derives the service from that saved prefix; it must not regrow it.
pub(crate) fn restore_bindings(world:&mut World)->Result<(),String>{install_bindings(world,true)}
fn install_bindings(world:&mut World,restoring:bool)->Result<(),String>{
    if world.resource::<StageBlueprint>().stage_id.campaign_index() != Some(1) {
        world.remove_resource::<Stage12GateCleanup>();
        return Ok(());
    }
    let order = world.resource::<SceneUpdateOrder>();
    let valid_live_count = if restoring { matches!(order.len(), 30 | 31) } else { order.len() == 31 };
    if order.bindings().len() != 31 || !valid_live_count {
        return Err("Stage12 cleanup requires31 allocated rows and its valid live prefix".into());
    }
    for binding in order.bindings() {
        let owner = binding.owner.ok_or("Stage12 cleanup scene owner absent")?;
        model(world, owner)?;
    }
    if model(world, order.owner(order.slot(30)?)?)? != 0x7b {
        return Err("Stage12 cleanup final initialized row is not123".into());
    }
    world.insert_resource(Stage12GateCleanup);
    Ok(())
}
///Player storage predicate4041A0, including solo dead/removed storage. This is
///deliberately distinct from selector/presence admission and404140's direction.
fn crossed(world: &World) -> Result<bool, String> {
    let mut z = [0; 2];
    let mut hp = [0; 2];
    let mut seen = [false; 2];
    let mut count = 0;
    for actor in world
        .iter_entities()
        .filter(|actor| actor.contains::<Player>())
    {
        let slot = usize::from(
            actor
                .get::<ActorSlot>()
                .ok_or("cleanup player slot absent")?
                .0,
        );
        if slot >= 2 || seen[slot] {
            return Err("cleanup player identities invalid".into());
        }
        seen[slot] = true;
        count += 1;
        z[slot] = actor
            .get::<Body>()
            .ok_or("cleanup retained player position absent")?
            .source_position
            .z;
        hp[slot] = actor
            .get::<Fighter>()
            .ok_or("cleanup retained player HP absent")?
            .health;
    }
    if !seen[0] || count == 2 && !seen[1] {
        return Err("cleanup source players must begin at0".into());
    }
    Ok(if count == 1 {
        z[0] < -0x01000000
    } else {
        (hp[0] <= 0 || z[0] <= -0x01000000) && (hp[1] <= 0 || z[1] <= -0x01000000)
    })
}
pub(crate) fn advance(world: &mut World) -> Result<(), String> {
    if !world.contains_resource::<Stage12GateCleanup>() {
        return Err("Stage12 cleanup actual factory service absent".into());
    }
    let run = world.resource::<StageRun>();
    if run.source_stage_state() != 1
        || !matches!(run.progress, StageProgress::WaitingForGate { .. })
        || !crossed(world)?
    {
        return Ok(());
    }
    //Source phase/unlock then live-count write precede the row and gate loops.
    world.resource_mut::<StageRun>().section = StageSection::BeyondGate;
    let count = world
        .resource::<SceneUpdateOrder>()
        .len()
        .checked_sub(1)
        .ok_or("Stage12 cleanup scene pool empty")?;
    world
        .resource_mut::<SceneUpdateOrder>()
        .reduce_live_count(count)?;
    for slot in 0..count {
        let owner = {
            let order = world.resource::<SceneUpdateOrder>();
            order.owner(order.slot(slot)?)?
        };
        if model(world, owner)? != 0x7c {
            continue;
        }
        match owner {
            SceneOwner::Prop(entity) => {
                world
                    .get_mut::<Prop>(entity)
                    .ok_or("cleanup panel Prop absent")?
                    .model_id = 0x37
            }
            SceneOwner::StaticRow { row } => {
                world
                    .resource_mut::<static_scene_rows::StaticSceneRows>()
                    .row_mut(row.index())
                    .ok_or("cleanup panel row absent")?
                    .model_id = 0x37
            }
            _ => return Err("Stage12 panel model124 has unsupported mutable owner".into()),
        }
    }
    let count = world.resource::<WorldCollision>().source_collision_count();
    for record in 0..count {
        let order = world
            .resource::<WorldCollision>()
            .object_order_for_record(record);
        let prop = order.and_then(|order| {
            world
                .iter_entities()
                .find(|actor| {
                    actor
                        .get::<Prop>()
                        .is_some_and(|prop| prop.collision_order == order)
                })
                .map(|actor| actor.id())
        });
        if let Some(entity) = prop {
            let mut prop = world
                .get_mut::<Prop>(entity)
                .ok_or("cleanup physical gate owner absent")?;
            if prop.collision_code == 0 {
                prop.collision_code = 3;
            }
        } else {
            world
                .resource_mut::<WorldCollision>()
                .with_record_gate(record, |gate| {
                    if *gate == 0 {
                        *gate = 3;
                    }
                })?;
        }
    }
    Ok(())
}


