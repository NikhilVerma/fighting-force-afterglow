//! Session-selected player interval. Cached query metadata
//! is system-local; game state stays in its existing ECS/component owners.
use super::*;
use bevy::ecs::system::SystemState;

#[derive(Default)]
pub(super) struct CallbackLocal { cached: Option<CallbackState>, paired:Option<paired::PairedCallbackState> }
struct CallbackState {
    audio: SystemState<player_action_audio::ActionAudioPrefixParams<'static,'static>>,
    electrical: SystemState<player_controller_prefix::ElectricalPrefixParams<'static,'static>>,
    life: SystemState<PlayerLifeParams<'static,'static>>,
    pickup: SystemState<consumable_pickups::ConsumableParams<'static,'static>>,
    rail: SystemState<rail_weapon::RailParams<'static,'static>>,
    prepare: SystemState<ArmedGrabPrepareParams<'static,'static>>,
    boarding: SystemState<crate::stage41_host::BoardingParams<'static>>,
    before: SystemState<crate::modern_controls::ModernBeforeParams<'static,'static>>,
    controller: SystemState<PlayerControllerParams<'static,'static>>,
    after: SystemState<crate::modern_controls::ModernAfterParams<'static,'static>>,
    diagnostic: SystemState<ArmedGrabCheckParams<'static>>,
    released: SystemState<forward_throw::ReleasedThrowParams<'static,'static>>,
    melee: SystemState<AttackContext<'static,'static>>,
    held: SystemState<held_item_actions::HeldMeleeParams<'static,'static>>,
    firearm: SystemState<held_item_actions::FirearmParams<'static,'static>>,
    rocket: SystemState<held_item_actions::RocketParams<'static,'static>>,
}
impl CallbackState {
    fn new(world:&mut World)->Self {Self {
        audio:SystemState::new(world),electrical:SystemState::new(world),life:SystemState::new(world),pickup:SystemState::new(world),
        rail:SystemState::new(world),prepare:SystemState::new(world),boarding:SystemState::new(world),
        before:SystemState::new(world),controller:SystemState::new(world),after:SystemState::new(world),
        diagnostic:SystemState::new(world),released:SystemState::new(world),melee:SystemState::new(world),
        held:SystemState::new(world),firearm:SystemState::new(world),rocket:SystemState::new(world),
    }}
}
fn subject(world:&World)->Option<Entity>{
    let mut rows=world.iter_entities().filter(|row|row.contains::<Player>());
    let row=rows.next()?;
    if rows.next().is_some()||row.get::<ActorSlot>()!=Some(&ActorSlot(0)){return None}
    Some(row.id())
}
fn retained(world:&World,entity:Option<Entity>)->Option<Entity>{entity.filter(|&e|world.get::<ActorSlot>(e)==Some(&ActorSlot(0))&&world.get::<Player>(e).is_some())}
///44E9E2 active-kind test then44E9ED word countdown; before life/electrical.
fn advance_contact_grace_for(world:&mut World,subject:Option<Entity>,owner:PlayerSlot)->Result<(),String>{
    let Some(entity)=subject else{return Ok(())};
    if world.get::<ActorSlot>(entity)!=Some(&ActorSlot(owner.index()as u8)){return Err("contact grace owner/actor mismatch".into())}
    let removed = world.resource::<PlayerLives>().get(owner).actor_removed();
    let alive = !removed && world.get::<Fighter>(entity).is_some_and(|f| f.health > 0);
    let settings = world.get_resource::<crate::modern_controls::ModernControlsSettings>()
        .filter(|_| !world.get_resource::<DevStart>().is_some_and(|dev| dev.god_mode))
        .copied();
    let tick = world.resource::<StageRun>().ticks + 1;
    if !alive && settings.is_some_and(|s| s.enabled) {
        if let Some(mut intents) = world.get_resource_mut::<PlayerIntents>() {
            *intents.get_mut(owner) = default();
        }
        if let Some(mut memories) = world.get_resource_mut::<crate::modern_controls::PlayerModernInputMemories>() {
            *memories.get_mut(owner) = default();
        }
    }
    if let Some(mut combat) = world.get_resource_mut::<CombatDirector>() {
        combat.begin_player_hit_grace(owner, tick, settings.as_ref(), alive);
    }
    if removed { return Ok(()) }
    world.get_mut::<crate::player_contact_grace::PlayerContactGrace>(entity)
        .ok_or("player contact grace owner absent")?.advance_callback_prefix();Ok(())
}
pub(super) fn advance(world:&mut World,mut local:Local<CallbackLocal>){
    if world.get_resource::<player_session::SessionPlayers>().is_some_and(|session|session.count()==2){
        if let Err(error)=advance_registered_pair(world,&mut local){
            error!("paired player callback: {error}");
            let tick=world.resource::<StageRun>().ticks+1;
            if let Some(mut telemetry)=world.get_resource_mut::<crate::telemetry::Telemetry>(){
                telemetry.record_event(tick,"player_frame_error",&error);
            }
            world.write_message(bevy::app::AppExit::error());
        }
        return;
    }
    let state=local.cached.get_or_insert_with(||CallbackState::new(world));
    let selected=subject(world);
    {let e=retained(world,selected);let p=state.audio.get_mut(world).expect("player action audio prefix parameters");player_action_audio::prefix_for(e,PlayerSlot::FIRST,p);}
    state.audio.apply(world);
    if let Err(error)=advance_contact_grace_for(world,selected,PlayerSlot::FIRST){error!("player contact grace: {error}");}
    {let e=retained(world,selected);let p=state.electrical.get_mut(world).expect("player electrical parameters");player_controller_prefix::electrical_for(e,PlayerSlot::FIRST,p);}
    state.electrical.apply(world);
    //Life invalidates its callback even without a player; respawn commands
    //are applied before pickup selection exactly as in the old chain.
    {let e=retained(world,selected);let p=state.life.get_mut(world).expect("player life parameters");life_for(e,PlayerSlot::FIRST,p);}
    state.life.apply(world);
    //44E9E2/44EAF0/44EBE3 bypass451EFF for removed, incoming-held,
    //and entered-dying rows. Capture admission before controller/contact
    //mutations: a new hit or release cannot change this callback's branch.
    let normal_tail = retained(world,selected).is_some()
        && !world.resource::<PlayerLives>().get(PlayerSlot::FIRST).actor_removed()
        //God mode restores HP and intentionally bypasses the life transition.
        && (world.resource::<DevStart>().god_mode
            || world.resource::<PlayerLives>().get(PlayerSlot::FIRST).continues_controller_at(world.resource::<StageRun>().ticks+1))
        && world.resource::<enemy_grab::EnemyGrab>().links(ActorSlot(0)).held_by.is_none();
    {let e=retained(world,selected);let p=state.pickup.get_mut(world).expect("player pickup parameters");consumable_pickups::consumable_for(e,PlayerSlot::FIRST,p);}
    state.pickup.apply(world);
    {let e=retained(world,selected);let p=state.prepare.get_mut(world).expect("player diagnostic parameters");prepare_armed_for(e,PlayerSlot::FIRST,p);}
    state.prepare.apply(world);
    //Boarding suppression is an input-owner phase and still runs without a body.
    {let p=state.boarding.get_mut(world).expect("player boarding parameters");crate::stage41_host::boarding_for(PlayerSlot::FIRST,p);}
    state.boarding.apply(world);
    {let p=state.before.get_mut(world).expect("player callback phase parameters");crate::modern_controls::before_for(selected,p);}
    state.before.apply(world);
    //42B9A0 scan/input expiry observe the pre-rail pose and action. Keep this
    //prefix even when rail callbacks own the remaining controller interval.
    let prefix={let e=retained(world,selected);let p=state.controller.get_mut(world).expect("player controller prefix parameters");prefix_controller_for(e,p)};
    state.controller.apply(world);
    let controller_admitted=prefix.is_some();
    let mut prepared=if let Some(prefix)=prefix {
        let e=retained(world,selected);let p=state.controller.get_mut(world).expect("player controller prepare parameters");prepare_after_prefix_for(e,p,prefix)
    } else {None};
    state.controller.apply(world);
    if controller_admitted {
        let disposition={let e=retained(world,selected);let p=state.rail.get_mut(world).expect("player rail parameters");rail_weapon::advance_for(e,PlayerSlot::FIRST,p)};
        state.rail.apply(world);
        if disposition==rail_weapon::RailDisposition::ConsumedController{prepared=None;}
    }
    if let Some(prepared)=prepared {
        //Source43A720/43A8F0 are nested inside44E970, before live1000.
        //No ECS references cross the barrier; only this invocation's decisions.
        let events=prepared.events;
        {let e=retained(world,selected);let p=state.firearm.get_mut(world).expect("player firearm parameters");held_item_actions::firearm_for(e,p);}
        state.firearm.apply(world);
        {let e=retained(world,selected);let p=state.rocket.get_mut(world).expect("player rocket parameters");held_item_actions::rocket_for(e,p);}
        state.rocket.apply(world);
        {let e=retained(world,selected);let p=state.melee.get_mut(world).expect("player contact parameters");melee_events_for(e,events,prepared.contact_action,p);}
        state.melee.apply(world);
        {let e=retained(world,selected);let p=state.held.get_mut(world).expect("player held contact parameters");held_item_actions::held_melee_events_for(e,Some(events),p);}
        state.held.apply(world);
        {let e=retained(world,selected);let p=state.controller.get_mut(world).expect("player controller resume parameters");resume_controller_for(e,p,prepared);}
        state.controller.apply(world);
    }
    {let e=retained(world,selected);let p=state.after.get_mut(world).expect("player callback phase parameters");crate::modern_controls::after_for(e,p);}
    state.after.apply(world);
    {let p=state.diagnostic.get_mut(world).expect("player callback phase parameters");check_armed_for(p);}
    state.diagnostic.apply(world);
    {let e=retained(world,selected);let p=state.released.get_mut(world).expect("player callback phase parameters");forward_throw::released_for(e,p);}
    state.released.apply(world);
    //These two old tail operations preserve their current global/actor admission.
    let tick=world.resource::<StageRun>().ticks+1;
    world.resource_mut::<PlayerGrapple>().finish_release_for(PlayerSlot::FIRST,tick);
    if !normal_tail {return;}
    //451F11 follows normal in-row contacts. A contact's show(60) becomes59
    //here; incoming-held and already-dying branches preserve the old byte.
    world.resource_mut::<PlayerTargetSelections>().get_mut(PlayerSlot::FIRST).tick();
    if let Some(e)=retained(world,selected)&&let Some(mut stride)=world.get_mut::<PlayerStride>(e){player_jump::decay_speed(&mut stride.special_speed);}
}

fn advance_registered_pair(world:&mut World,local:&mut CallbackLocal)->Result<paired::PairedCallbackOutcome,String>{
    let session=world.get_resource::<player_session::SessionPlayers>().ok_or("paired callback session absent")?;
    session.validate(world)?;
    let entities:[Entity;2]=session.entities().try_into().map_err(|_|"paired callback requires two admitted actors")?;
    let actors=paired_life_interval::PairedLifeActors::new(world,entities)?;
    let state=local.paired.get_or_insert_with(||paired::PairedCallbackState::new(world));
    let mut services=paired_life_services::NativePairedLifeServices;
    paired::advance_after_shared_prefix(world,state,&actors,&mut services)
}

#[path="paired_player_callback.rs"]
pub(crate) mod paired;
