//!42C560 global prefix and live per-slot fields, before typed callbacks.
use super::*;
#[derive(Clone, Copy, Debug)]
pub(super) struct ProfilePulse(bool);
fn entity_for_slot(world: &World, slot: u8) -> Result<Option<Entity>, String> {
    let mut found = None;
    for e in world.iter_entities() {
        if e.get::<ActorSlot>().is_some_and(|s| s.0 == slot) {
            if found.replace(e.id()).is_some() {
                return Err("duplicate source actor slot in controller prefix".into());
            }
        }
    }
    Ok(found)
}
pub(super) fn begin(world: &mut World) -> Result<ProfilePulse, String> {
    let tick = world.resource::<StageRun>().ticks;
    let pulse = {
        let mut combat = world.resource_mut::<CombatDirector>();
        combat.finish_enemy_tick(
            tick.checked_add(1)
                .ok_or("source dispatcher clock overflow")?,
        );
        combat.begin_enemy_tick(tick, 0)
    };
    let mut player_x = [None; 2];
    for e in world.iter_entities() {
        if e.contains::<Player>() {
            let slot = e
                .get::<ActorSlot>()
                .ok_or("player claim position lacks slot")?
                .0;
            let out = player_x
                .get_mut(usize::from(slot))
                .ok_or("source player outside0..1")?;
            if out.is_some() {
                return Err("duplicate player claim position".into());
            }
            *out = Some(
                e.get::<Body>()
                    .ok_or("player claim position lacks Body")?
                    .source_position
                    .x
                    >> 16,
            );
        }
    }
    let mut claimants = Vec::new();
    for slot in 2..8 {
        let Some(entity) = entity_for_slot(world, slot)? else {
            continue;
        };
        let e = world.entity(entity);
        let Some(brain) = e.get::<EnemyBrain>() else {
            if e.contains::<BikeActor>() {
                continue;
            }
            return Err("allocated claimant lacks actual controller target owner".into());
        };
        if brain.source_type == -1 {
            continue;
        }
        let body = e.get::<Body>().ok_or("claimant lacks Body")?;
        let (target, mode) =
            if let Some(planning) = e.get::<crate::vulkan_planning::VulkanPlanningState>() {
                (
                    planning.target,
                    if planning.secondary_claim {
                        ClaimMode::Secondary
                    } else {
                        ClaimMode::Primary
                    },
                )
            } else {
                (brain.target, brain.claim)
            };
        claimants.push(Claimant {
            slot,
            target: match target {
                Some(EnemyTarget::Player(p)) => Some(p),
                _ => None,
            },
            combat_eligible: e.get::<Fighter>().is_some_and(|f| f.health > 0),
            x_source: body.source_position.x >> 16,
            mode,
        });
    }
    enemy_claims::rebalance_for_targets(&mut claimants, player_x)?;
    for claimant in claimants {
        let entity = entity_for_slot(world, claimant.slot)?
            .ok_or("claimant disappeared without callback")?;
        if let Some(mut planning) =
            world.get_mut::<crate::vulkan_planning::VulkanPlanningState>(entity)
        {
            //Mode0/4 must not become a fabricated player claim. The bool is meaningful
            //only when this actual source target is a player.
            if matches!(planning.target, Some(EnemyTarget::Player(_))) {
                planning.secondary_claim = claimant.mode == ClaimMode::Secondary;
            }
            //42C420 changes the single shared source A4 before ANY slot runs.
            //Ordinary crowd/claim readers consume this existing Brain projection;
            //publish the canonical Vulkan owner now, not at its later callback.
            let target = planning.target;
            let mode = if matches!(target, Some(EnemyTarget::Player(_))) {
                claimant.mode
            } else {
                ClaimMode::Unassigned
            };
            drop(planning);
            let mut brain = world.get_mut::<EnemyBrain>(entity)
                .ok_or("Vulkan claim projection Brain disappeared")?;
            brain.target = target;
            brain.claim = mode;
        } else {
            world
                .get_mut::<EnemyBrain>(entity)
                .ok_or("claimant Brain disappeared")?
                .claim = claimant.mode;
        }
    }
    Ok(ProfilePulse(pulse))
}
pub(super) fn before_slot(world: &mut World, slot: u8, pulse: ProfilePulse) -> Result<(), String> {
    let Some(entity) = entity_for_slot(world, slot)? else {
        return Ok(());
    };
    let e = world.entity(entity);
    let kind = e
        .get::<EnemyBrain>()
        .map(|b| b.source_type)
        .or_else(|| {
            e.get::<ScriptedActorPlayback>()
                .map(|p| p.source_identity().0)
        })
        .ok_or("controller prefix kind owner absent")?;
    if kind == -1 {
        return Ok(());
    }
    let age = if kind == 48 {
        e.get::<jet_native_controller::JetRuntime>()
            .ok_or("Jet prefix death owner absent")?
            .death_age
    } else if kind == 50 {
        e.get::<crate::vulkan_runtime::VulkanRuntime>()
            .ok_or("Vulkan prefix death owner absent")?
            .death_age
    } else {
        e.get::<EnemyDeath>().map_or(0, |d| d.counter as i8)
    };
    if age != 0 {
        world
            .resource_mut::<CombatDirector>()
            .record_recovering_actor();
    }
    if !pulse.0 {
        return Ok(());
    }
    if kind == 51 {
        let mut p = world
            .get_mut::<super::bike_profile::BikeProfileState>(entity)
            .ok_or("bike prefix profile owner absent")?;
        if p.selector < 4 {
            p.selector = p.selector.wrapping_add(1);
            p.sequence_cursor = 0;
        }
        return Ok(());
    }
    if kind == 50 {
        let mut p = world
            .get_mut::<crate::vulkan_planning::VulkanPlanningState>(entity)
            .ok_or("Vulkan prefix selector absent")?;
        if p.selector >= 4 {
            return Ok(());
        }
        p.selector += 1;
        drop(p);
        world
            .get_mut::<crate::vulkan_close_attack::CloseAttackState>(entity)
            .ok_or("Vulkan prefix sequence cursor absent")?
            .sequence_cursor = 0;
        return Ok(());
    }
    let mut brain = world
        .get_mut::<EnemyBrain>(entity)
        .ok_or("ordinary prefix selector absent")?;
    if brain.melee_selector >= 4 {
        return Ok(());
    }
    brain.melee_selector += 1;
    drop(brain);
    if kind == 48 {
        world
            .get_mut::<crate::vulkan_close_attack::CloseAttackState>(entity)
            .ok_or("Jet prefix sequence cursor absent")?
            .sequence_cursor = 0;
    } else {
        world
            .get_mut::<ComboState>(entity)
            .ok_or("ordinary prefix sequence cursor absent")?
            .cursor = 0;
    }
    Ok(())
}
