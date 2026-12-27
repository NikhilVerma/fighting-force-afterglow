//!Explicit internal44E970 count2 interval. Not installed in the public Solo schedule.
use super::*;
use crate::game::{
    paired_life_interval as life,
    player_combat_owner::{self, CombatKind, SourceUnarmedPlayerPolicy},
};
use bevy::ecs::system::RunSystemOnce;
use fighting_force_pc_core::pc_player_life::CooperativeCallbackContinuation;




pub(crate) struct PairedCallbackState {
    inner: CallbackState,
}
impl PairedCallbackState {
    pub(crate) fn new(world: &mut World) -> Self {
        Self {
            inner: CallbackState::new(world),
        }
    }
}
#[derive(Default, Debug)]
pub(crate) struct RowOutcome {
    pub life: Option<crate::player_life::CooperativeLifeOutcome>,
    pub controller_prefix: bool,
    pub controller_prepared: bool,
    pub contacts: bool,
    pub electrical: bool,
}
#[derive(Debug)]
pub(crate) struct PairedCallbackOutcome {
    pub outer_exit_requested: bool,
    pub already_terminal: bool,
    pub cache_passes: u8,
    pub rows: [RowOutcome; 2],
}
///451E1F arms the shared terminal only when both actual signed16 HP are
///nonpositive and the counter is zero. The adjacent unconsumed C5A6AC store
///has no native gameplay owner (see dead-fall-bookkeeping.json audit scope).
pub(crate) trait PairedCallbackServices: life::PairedLifeServices {
    fn complete_dead_fall(
        &mut self,
        world: &mut World,
        actors: &life::PairedLifeActors,
    ) -> Result<(), String> {
        let mut health = [0i16; 2];
        for (index, entity) in actors.entities().into_iter().enumerate() {
            retain(world, entity, PlayerSlot::new(index as u8)?)?;
            let fighter = world.get::<Fighter>(entity).ok_or("dead-fall Fighter absent")?;
            health[index] = i16::try_from(fighter.health)
                .map_err(|_| "cooperative dead-fall health exceeds source signed16")?;
        }
        world.resource_mut::<PlayerRunTerminal>().arm_cooperative_dead_fall(health);
        Ok(())
    }
}
impl PairedCallbackServices for life::NoPairedRespawnServices {}
fn retain(world: &World, entity: Entity, owner: PlayerSlot) -> Result<Entity, String> {
    if world.get::<Player>(entity).is_none()
        || world.get::<ActorSlot>(entity) != Some(&ActorSlot(owner.index() as u8))
    {
        return Err("admitted paired callback entity/owner changed".into());
    }
    Ok(entity)
}
fn preflight(
    world: &mut World,
    state: &mut CallbackState,
    actors: &life::PairedLifeActors,
    services: &impl PairedCallbackServices,
) -> Result<(), String> {
    life::preflight(world, actors, services)?;
    let stage = &world
        .get_resource::<StageBlueprint>()
        .ok_or("paired callback stage absent")?
        .stage_id;
    let secondary=world.get_resource::<crate::player_motion::SecondaryPlayerMotion>()
        .ok_or("paired callback secondary prepared content absent")?;
    if secondary.prepared_stage()!=stage{
        return Err("paired callback prepared content belongs to another stage".into());
    }
    if world.contains_resource::<ArmedGrabProbe>() {
        return Err("paired callback Solo armed-grab diagnostic is not admitted".into());
    }
    if !world
        .get_resource::<SourceUnarmedPlayerPolicy>()
        .is_some_and(|p| p.allows_npc_only())
    {
        return Err("paired callback requires explicit original team-attack OFF policy".into());
    }
    world
        .resource::<StageRun>()
        .ticks
        .checked_add(1)
        .ok_or("paired callback clock overflow")?;
    for (index, entity) in actors.entities().into_iter().enumerate() {
        let owner = PlayerSlot::new(index as u8)?;
        retain(world, entity, owner)?;
        macro_rules! require{($($ty:ty),+)=>{$(if world.get::<$ty>(entity).is_none(){return Err(format!("paired callback owner{index} missing {}",stringify!($ty)))};)+}}
        require!(
            Fighter,
            Body,
            PlayerStride,
            PlayerHeading,
            PlayerEquipment,
            ActorContactHistory,
            CharacterId,
            crate::actor_contact_effect::ActorContactEffect,
            crate::actor_elevation::ActorElevation,
            actor_carry_state::ActorCarryState,
            player_action_audio::PlayerActionAudio,
            crate::player_contact_grace::PlayerContactGrace
        );
        let character = *world.get::<CharacterId>(entity).unwrap();
        crate::player_motion::motion_for_player(
            world
                .get_resource::<MotionProfile>()
                .ok_or("paired callback primary motion absent")?,
            world.get_resource::<crate::player_motion::SecondaryPlayerMotion>(),
            stage,
            owner,
            ActorSlot(index as u8),
            character,
        )
        .map_err(|error| format!("paired callback content owner{index}: {error:?}"))?;
    }
    //Validate actual leaf SystemParams without mutating their gameplay values.
    macro_rules! check{($($field:ident),+)=>{$(let _=state.$field.get_mut(world).map_err(|e|format!("paired {} parameters: {e}",stringify!($field)))?;)+}}
    check!(
        audio, electrical, pickup, rail, before, controller, after, released, melee, held, firearm,
        rocket
    );
    preflight_released(world)?;
    Ok(())
}
fn preflight_released(world: &World) -> Result<(), String> {
    for pair in world.resource::<PlayerGrapple>().released.values() {
        let Some(entity) = actor_presence::raw_slot(world, pair.slot.0)? else {
            continue;
        };
        if world
            .get::<crate::source_action_playback::SourceActionPlayback>(entity)
            .is_some()
        {
            return Err("paired released dedicated NPC callback is not composed".into());
        }
        if world.get::<Enemy>(entity).is_none()
            || world.get::<Fighter>(entity).is_none()
            || world.get::<Body>(entity).is_none()
            || world.get::<EnemyBrain>(entity).is_none()
            || world.get::<ComboState>(entity).is_none()
        {
            return Err("paired released victim lacks actual callback owners".into());
        }
        let character = *world
            .get::<CharacterId>(entity)
            .ok_or("paired released character absent")?;
        let catalog = world.resource::<MotionProfile>().for_enemy(character);
        let steps = if pair.kind == player_grapple::ThrowKind::Overhead {
            &catalog.suit_overhead_thrown_steps
        } else {
            &catalog.suit_thrown_steps
        };
        if steps.is_none() {
            return Err("paired released victim motion binding absent".into());
        }
        world
            .resource::<CharacterAssets>()
            .clip(character, pair.kind.victim_clip())?;
    }
    Ok(())
}
fn combat_preflight(world: &World, entity: Entity, owner: PlayerSlot, after_scan: bool) -> Result<(), String> {
    if world.resource::<PlayerLives>().get(owner).actor_removed()
        || world.get::<Fighter>(entity).is_some_and(|f| f.health <= 0)
    {
        return Ok(());
    }
    for kind in [
        CombatKind::Unarmed,
        CombatKind::Held,
        CombatKind::Firearm,
        CombatKind::Rocket,
    ] {
        if matches!(kind, CombatKind::Rocket) && !after_scan { continue; }
        player_combat_owner::preflight(world, entity, owner, kind)?;
    }
    Ok(())
}
///One outer448A80 +427BC0/cache pass, then complete row0 before row1's life
///plan. NPC/world updates and stage time remain the caller's later boundaries.
pub(crate) fn advance(
    world: &mut World,
    state: &mut PairedCallbackState,
    actors: &life::PairedLifeActors,
    services: &mut impl PairedCallbackServices,
) -> Result<PairedCallbackOutcome, String> {
    preflight(world, &mut state.inner, actors, services)?;
    let mut out = PairedCallbackOutcome {
        outer_exit_requested: false,
        already_terminal: false,
        cache_passes: 0,
        rows: std::array::from_fn(|_| RowOutcome::default()),
    };
    if world.resource::<PlayerRunTerminal>().emitted() {
        out.already_terminal = true;
        return Ok(out);
    }
    out.outer_exit_requested = life::advance_outer(world);
    world
        .run_system_once(crate::character_pose::sample_simulation_poses)
        .map_err(|e| e.to_string())?;
    world.flush();
    world
        .run_system_once(cached_actor_geometry::try_prepare_frame)
        .map_err(|e| e.to_string())??;
    world
        .run_system_once(capture_player_pose)
        .map_err(|e| e.to_string())?;
    out.cache_passes = 1;
    advance_rows(world,state,actors,services,out)
}

///Registered frame caller has already performed448A80 and427BC0 once.
///The exact stage/tick stamp rejects a stale or omitted shared cache; do not
///resample here or advance the outer terminal counter a second time.
pub(crate) fn advance_after_shared_prefix(
    world:&mut World,state:&mut PairedCallbackState,actors:&life::PairedLifeActors,
    services:&mut impl PairedCallbackServices,
)->Result<PairedCallbackOutcome,String>{
    preflight(world,&mut state.inner,actors,services)?;
    let tick=world.resource::<StageRun>().ticks.checked_add(1).ok_or("paired prepared callback clock overflow")?;
    let cache=world.get_resource::<cached_actor_geometry::ActorFrameGeometry>().ok_or("paired prepared frame cache absent")?;
    if cache.stage()!=Some(&world.resource::<StageBlueprint>().stage_id)||cache.prepared_tick()!=Some(tick){
        return Err("paired callback requires current registered stage/tick geometry prefix".into());
    }
    let out=PairedCallbackOutcome{outer_exit_requested:world.resource::<PlayerRunTerminal>().emitted(),
        already_terminal:false,cache_passes:0,rows:std::array::from_fn(|_|RowOutcome::default())};
    advance_rows(world,state,actors,services,out)
}

fn advance_rows(world:&mut World,state:&mut PairedCallbackState,actors:&life::PairedLifeActors,
    services:&mut impl PairedCallbackServices,mut out:PairedCallbackOutcome,
)->Result<PairedCallbackOutcome,String>{
    //Geometry-dependent capability errors happen after the real shared prefix,
    //never via a fabricated cache or silent primary-player fallback.
    for (index, entity) in actors.entities().into_iter().enumerate() {
        combat_preflight(world, entity, PlayerSlot::new(index as u8)?, false)?;
    }
    for (index, entity) in actors.entities().into_iter().enumerate() {
        let owner = PlayerSlot::new(index as u8)?;
        let s = &mut state.inner;
        retain(world, entity, owner)?;
        {
            let p = s.audio.get_mut(world).map_err(|e| e.to_string())?;
            player_action_audio::prefix_for(Some(entity), owner, p);
        }
        s.audio.apply(world);
        advance_contact_grace_for(world, Some(entity), owner)?;
        
        let outcome = life::advance_actor(world, actors, owner, services)?;
        out.rows[index].life = outcome;
        
        let Some(outcome) = outcome else { continue };
        if outcome.continuation == CooperativeCallbackContinuation::SkipController {
            continue;
        }
        //44EABC follows cooperative life. Incoming-held does not suppress it.
        {
            let p = s.electrical.get_mut(world).map_err(|e| e.to_string())?;
            player_controller_prefix::electrical_for(Some(entity), owner, p);
        }
        s.electrical.apply(world);
        out.rows[index].electrical = true;
        let normal_tail = world
            .resource::<enemy_grab::EnemyGrab>()
            .links(ActorSlot(index as u8))
            .held_by
            .is_none();
        {
            let p = s.pickup.get_mut(world).map_err(|e| e.to_string())?;
            consumable_pickups::consumable_for(Some(entity), owner, p);
        }
        s.pickup.apply(world);
        {
            let p = s.boarding.get_mut(world).map_err(|e| e.to_string())?;
            crate::stage41_host::boarding_for(owner, p);
        }
        s.boarding.apply(world);
        {
            let p = s.before.get_mut(world).map_err(|e| e.to_string())?;
            crate::modern_controls::before_for_owner(Some(entity), owner, p);
        }
        s.before.apply(world);
        {
            let mut intents = world.resource_mut::<PlayerIntents>();
            let intent = intents.get_mut(owner);
            intent.camera_distance_active = intent.camera_distance_held;
        }
        let prefix = {
            let p = s.controller.get_mut(world).map_err(|e| e.to_string())?;
            prefix_controller_for_owner(entity, owner, p)?
        };
        s.controller.apply(world);
        let admitted = prefix.is_some();
        out.rows[index].controller_prefix = admitted;
        
        let mut prepared = if let Some(prefix) = prefix {
            let p = s.controller.get_mut(world).map_err(|e| e.to_string())?;
            prepare_after_prefix_for_owner(entity, owner, p, prefix)?
        } else {
            None
        };
        s.controller.apply(world);
        if admitted {
            let rail = {
                let p = s.rail.get_mut(world).map_err(|e| e.to_string())?;
                rail_weapon::advance_for(Some(entity), owner, p)
            };
            s.rail.apply(world);
            if rail == rail_weapon::RailDisposition::ConsumedController {
                prepared = None;
            }
        }
        if let Some(prepared) = prepared {
            out.rows[index].controller_prepared = true;
            let events = prepared.events;
            combat_preflight(world, entity, owner, true)?;
            {
                let p = s.firearm.get_mut(world).map_err(|e| e.to_string())?;
                held_item_actions::firearm_for_owner(entity, owner, p)?;
            }
            s.firearm.apply(world);
            {
                let p = s.rocket.get_mut(world).map_err(|e| e.to_string())?;
                held_item_actions::rocket_for_owner(entity, owner, p)?;
            }
            s.rocket.apply(world);
            {
                let p = s.melee.get_mut(world).map_err(|e| e.to_string())?;
                melee_events_for_owner(entity, owner, events, prepared.contact_action, p)?;
            }
            s.melee.apply(world);
            {
                let p = s.held.get_mut(world).map_err(|e| e.to_string())?;
                held_item_actions::held_melee_events_for_owner(entity, owner, Some(events), p)?;
            }
            s.held.apply(world);
            out.rows[index].contacts = true;
            
            let dead_fall = {
                let p = s.controller.get_mut(world).map_err(|e| e.to_string())?;
                resume_controller_for_owner(entity, owner, p, prepared)?
            };
            s.controller.apply(world);
            if dead_fall {
                services.complete_dead_fall(world, actors)?;
            }
        }
        {
            let p = s.after.get_mut(world).map_err(|e| e.to_string())?;
            crate::modern_controls::after_for_owner(Some(entity), owner, p);
        }
        s.after.apply(world);
        let tick = world.resource::<StageRun>().ticks + 1;
        world
            .resource_mut::<PlayerGrapple>()
            .finish_release_for(owner, tick);
        if normal_tail {
            world
                .resource_mut::<PlayerTargetSelections>()
                .get_mut(owner)
                .tick();
            player_jump::decay_speed(
                &mut world
                    .get_mut::<PlayerStride>(entity)
                    .ok_or("paired tail stride vanished")?
                    .special_speed,
            );
        }
        
    }
    //One victim-slot-ordered released pass, never twice over shared callbacks.
    preflight_released(world)?;
    {
        let p = state
            .inner
            .released
            .get_mut(world)
            .map_err(|e| e.to_string())?;
        forward_throw::released_for_pair(p);
    }
    state.inner.released.apply(world);
    Ok(out)
}




