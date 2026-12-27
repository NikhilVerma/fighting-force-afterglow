//! Original homing indexes a slot even after actor retirement. Retain only
//! absent targets' final points, never an alternate live actor row.
use super::*;
use bevy::ecs::{lifecycle::HookContext, world::DeferredWorld};
///Remaining allocated bodies (outside Enemy/Player) include source51.
///These are raw homing coordinates, not eligibility candidates.
pub(super) type OtherActorBodies<'w,'s> = Query<'w,'s,(&'static ActorSlot,&'static Body),(Without<Enemy>,Without<Player>)>;


pub(super) fn launch_position(
    target: Option<i16>,
    bodies: impl IntoIterator<Item = (u8, FixedPoint)>,
) -> Result<Option<[i32; 2]>, String> {
    let Some(target) = target else {
        return Ok(None);
    };
    let slot = u8::try_from(target)
        .ok()
        .filter(|v| *v < 8)
        .ok_or("guided target outside actor slots")?;
    bodies
        .into_iter()
        .find(|(candidate, _)| *candidate == slot)
        .map(|(_, point)| Some([point.x, point.z]))
        .map_or(Ok(None), Ok)
}

/// on_despawn runs before any components are removed. Latch final actual
/// coordinates, including a target retired before the first item callback.
pub(crate) fn retain_on_despawn(mut world: DeferredWorld, context: HookContext) {
    let Some(slot) = world.get::<ActorSlot>(context.entity).copied() else {
        return;
    };
    let Some(point) = world
        .get::<Body>(context.entity)
        .map(|body| body.source_position)
    else {
        return;
    };
    if let Some(mut items) = world.get_resource_mut::<WorldItems>() {
        items.retain_missile_target_position(slot.0, [point.x, point.z]);
    }
}

/// New allocation replaces the original slot storage. The new Body is now
/// authoritative; no retired coordinate may compete with it (also on restore).
pub(crate) fn forget_on_insert(mut world: DeferredWorld, context: HookContext) {
    let Some(slot) = world.get::<ActorSlot>(context.entity).copied() else {
        return;
    };
    if let Some(mut items) = world.get_resource_mut::<WorldItems>() {
        items.forget_retired_guidance_target(slot.0);
    }
}
