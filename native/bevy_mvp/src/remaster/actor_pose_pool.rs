//!Stage-local ownership handoff for the source per-ActorSlot angle cache.
//!A live ScriptedActorPlayback owns its entries; this pool owns unbound slots.
use super::*;
use crate::retained_skeleton_cache::RetainedSkeletonCache;
use bevy::ecs::{lifecycle::HookContext, world::DeferredWorld};
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ActorPosePool {
    slots: [Option<RetainedSkeletonCache>; 8],
}
impl ActorPosePool {
    pub(crate) fn retained(&self, slot: ActorSlot) -> Option<&RetainedSkeletonCache> {
        self.slots.get(usize::from(slot.0)).and_then(Option::as_ref)
    }
    fn take(&mut self, slot: ActorSlot) -> Option<RetainedSkeletonCache> {
        self.slots
            .get_mut(usize::from(slot.0))
            .and_then(Option::take)
    }
    fn remember(&mut self, slot: ActorSlot, cache: RetainedSkeletonCache) {
        self.slots[usize::from(slot.0)] = Some(cache);
    }
}
///Bevy0.20 discard runs before removal/replacement, while associated slot
///and old component remain readable. It also covers same-entity replacement.
pub(crate) fn on_discard(mut world: DeferredWorld, context: HookContext) {
    let Some(slot) = world.get::<ActorSlot>(context.entity).copied() else {
        return;
    };
    let Some(cache) = world
        .get::<ScriptedActorPlayback>(context.entity)
        .map(|a| a.retained_skeleton().clone())
    else {
        return;
    };
    if let Some(mut pool) = world.get_resource_mut::<ActorPosePool>() {
        pool.remember(slot, cache)
    } else {
        //Standalone fixture compatibility. Real allocation initializes the pool
        //synchronously before any component insertion or same-pass slot reuse.
        world.commands().queue(move |world: &mut World| {
            world.init_resource::<ActorPosePool>();
            let live = world
                .iter_entities()
                .find(|e| {
                    e.get::<ActorSlot>() == Some(&slot) && e.contains::<ScriptedActorPlayback>()
                })
                .map(|e| e.id());
            if let Some(entity) = live {
                world
                    .get_mut::<ScriptedActorPlayback>(entity)
                    .expect("live retained owner")
                    .inherit_retained_skeleton(&cache);
                world.resource_mut::<ActorPosePool>().take(slot);
            } else {
                world.resource_mut::<ActorPosePool>().remember(slot, cache);
            }
        });
    }
}
pub(crate) fn on_insert(mut world: DeferredWorld, context: HookContext) {
    let Some(slot) = world.get::<ActorSlot>(context.entity).copied() else {
        return;
    };
    if world.get_resource::<ActorPosePool>().is_none() {
        world.commands().init_resource::<ActorPosePool>();
    }
    let previous = world
        .get_resource_mut::<ActorPosePool>()
        .and_then(|mut pool| pool.take(slot));
    if let Some(previous) = previous {
        world
            .get_mut::<ScriptedActorPlayback>(context.entity)
            .expect("inserted retained actor")
            .inherit_retained_skeleton(&previous);
    }
}




