//!441720 publish-before-update boundary over the existing111/64 owners.
use crate::{
    enemy_combat::CombatDirector,
    game::{
        world_effects::WorldEffects,
        world_items::{ItemLocation, WorldItem, WorldItems},
    },
};
use fighting_force_pc_core::{pc_effect_registry, pc_item_update_registry};
///Actual installed renderer callbacks, never an inferred model-name match.
pub(crate) struct DrawCapabilities<'a> {
    pub effects: &'a [u32],
    pub items: &'a [i32],
}
#[derive(Clone, Debug)]
pub(crate) struct EffectSnapshot {
    pub slot: usize,
    pub model: i32,
    pub position: [i32; 3],
    pub angles: [i16; 3],
    pub age: i16,
    pub draw_callback: u32,
}
#[derive(Clone)]
pub(crate) struct PoolSnapshot {
    pub effects: Vec<EffectSnapshot>,
    pub items: Vec<(usize, WorldItem)>,
}
///Required before committingC9 playback. Snapshot checks active rows again.
pub(crate) fn preflight(capabilities: &DrawCapabilities<'_>) -> Result<(), String> {
    let closure=crate::cinematic_callback_closure::closure()?;
    for effect in &closure.effects{
        let draw=effect.callback;
        if !capabilities.effects.contains(&draw){return Err(format!("cinematic renderer lacks source callback{draw:08x} for reachable effect{:x}",effect.model))}
    }
    for &model in &closure.items {
        if pc_item_update_registry::callback_address(model)?.is_none() {
            return Err(format!("C9 item{model:x} has no source update"));
        }
        if !capabilities.items.contains(&model) {
            return Err(format!("C9 renderer lacks source item{model:x}"));
        }
    }
    Ok(())
}
fn validate_items(items: &WorldItems) -> Result<(), String> {
    if items.slots.len() > 64 {
        return Err("canonical item pool exceeds source64 slots".into());
    }
    for item in &items.slots {
        if item.location == ItemLocation::Removed {
            continue;
        }
        if !crate::cinematic_callback_closure::closure()?.items.contains(&item.model_id) {
            return Err(format!("unsupported activeC9 item{:x}", item.model_id));
        }
        match item.model_id {
            0x1c0 if item.scene_debris.is_some() && item.location == ItemLocation::LoosePart => {}
            0x23f | 0x240 if item.smoke.is_some() && item.location == ItemLocation::Smoke => {}
            _ => {
                return Err(format!(
                    "C9 item{:x} has no canonical typed motion owner",
                    item.model_id
                ))
            }
        }
    }
    Ok(())
}
///Owned immutable presentation snapshot BEFORE either pool advances. Renderer
///uses canonical slot order and source callbacks; age is never incremented here.
pub(crate) fn snapshot(
    effects: &WorldEffects,
    items: &WorldItems,
    capabilities: &DrawCapabilities<'_>,
) -> Result<PoolSnapshot, String> {
    preflight(capabilities)?;
    validate_items(items)?;
    let effects = effects.cinematic_pool_snapshot()?;
    Ok(PoolSnapshot {
        effects,
        items: items
            .slots
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, i)| i.location != ItemLocation::Removed)
            .collect(),
    })
}
///One111-effect pass followed by one64-item pass; no contact/collision fallback.
///Later item allocations are eligible this pass, earlier slots wait next tick.
pub(crate) fn advance_after_publish(
    exe: &[u8],
    effects: &mut WorldEffects,
    items: &mut WorldItems,
    combat: &mut CombatDirector,
    camera_yaw: i16,
) -> Result<(), String> {
    //Validate whole incoming state before first mutation. Pool handlers may
    //still fail mid-pass; host must stop/reconstruct, never retry partial pass.
    let _ = effects.cinematic_pool_snapshot()?;
    validate_items(items)?;
    effects.advance(combat)?;
    advance_items_only(exe, items, combat, camera_yaw)
}
///Shared canonical item pass, also used by PlaybackServices' separate source
///boundary. This is the same pass as advance_after_publish, not a second loop.
pub(crate) fn advance_items_only(
    exe: &[u8],
    items: &mut WorldItems,
    combat: &mut CombatDirector,
    camera_yaw: i16,
) -> Result<(), String> {
    validate_items(items)?;
    for slot in 0..64 {
        let active = items
            .slots
            .get(slot)
            .is_some_and(|i| i.location != ItemLocation::Removed);
        let handled = items.advance_callback_item(slot, exe, camera_yaw, combat)?;
        if active && !handled {
            return Err(format!("required C9 item callback unhandled at slot{slot}"));
        }
    }
    Ok(())
}


