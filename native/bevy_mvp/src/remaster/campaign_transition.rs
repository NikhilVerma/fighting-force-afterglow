//! PC 441C60 carry across prepared in-process stage entries.
//! Final success delegates441720(6/7)+44D820 to the native finale owner.
use crate::{
    campaign_state::CampaignState,
    stage_catalog::StageId,
    stage_entry::{LoadedStageEntry, StageEntry, StageEntryLifecycle},
};
use bevy::{ecs::message::MessageCursor, prelude::*};

pub(crate) struct CampaignTransitionPlugin;
impl Plugin for CampaignTransitionPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, observe_publication);
    }
}
#[derive(Resource)]
pub(crate) struct CampaignEntryStore(pub crate::level_entries::EntryStore);
#[derive(Resource)]
struct PendingCampaignRecord {
    target: StageId,
    state: CampaignState,
    cursor: MessageCursor<StageEntryLifecycle>,
}
///Exact former process-handoff payload. Inventory is intentionally not carried.
pub(crate) fn capture(world: &mut World) -> Result<CampaignState, String> {
    let cooperative = crate::local_coop::Carry::capture(world)?;
    let fighter = {
        let mut q = world.query_filtered::<(&crate::game::Fighter,&crate::player_contact_grace::PlayerContactGrace), With<crate::game::Player>>();
        let (f,grace) = if let Some(roster) = world.get_resource::<crate::game::player_session::SessionPlayers>() {
            q.get(world, roster.entities()[0]).map_err(|e|format!("P1 campaign player missing: {e}"))?
        } else {
            q.single(world).map_err(|e|format!("campaign player missing: {e}"))?
        };
        (f.health, f.bonus_tokens,grace.remaining())
    };
    let lives = world.resource::<crate::player_life::PlayerLives>();
    let route = world
        .resource::<crate::campaign_route::CampaignRoute>()
        .source_byte();
    let mut subway = crate::game::scene_clock::export_carry(world)?;
    subway.selected_side = route as i8;
    Ok(CampaignState { cooperative,contact_grace:fighter.2,
        entry_weapon_reward: world.resource::<crate::stage_flow::StageRun>().pending_entry_weapon_reward(),
        difficulty: world.resource::<crate::damage::DamageRules>().difficulty(),
        selected_player: world.resource::<crate::content::SelectedPlayer>().0.index() as u8,
        health: fighter.0,
        bonus_tokens: fighter.1,
        lives: lives.get(crate::game::PlayerSlot::FIRST).remaining,
        score: lives.get(crate::game::PlayerSlot::FIRST).score,
        next_life_score: lives.get(crate::game::PlayerSlot::FIRST).next_life_score,
        name_cursors: world
            .resource::<crate::game::ActorNameRegistry>()
            .0
            .cursors(),
        route,
        source_rng: Some(
            world
                .resource::<crate::enemy_combat::CombatDirector>()
                .rng_state(),
        ),
        action_metadata: Some(
            world
                .resource::<crate::character_visual::CharacterAssets>()
                .saved_action_metadata(),
        ),
        subway: Some(subway),
    })
}
fn feedback(world: &mut World, text: String) {
    info!("{text}");
    crate::modern_menu::campaign_feedback(world, text, None);
}
pub(crate) fn request(world: &mut World) {
    if world
        .get_resource::<crate::post_game_host::PendingCheckpointRestore>()
        .is_some_and(|c| c.targets(crate::game::GamePhase::Cleared))
    {
        return;
    }
    if let Err(error) = try_request(world) {
        error!("campaign transition preparation: {error}");
        feedback(world, format!("Could not enter the next level: {error}"));
    }
}
fn try_request(world: &mut World) -> Result<(), String> {
    let current = world.resource::<LoadedStageEntry>().stage().clone();
    let route = world
        .resource::<crate::campaign_route::CampaignRoute>()
        .source_byte();
    let destination=crate::finale_flow::CampaignDestination::from_successor(
        current.campaign_index().ok_or("campaign handoff requires a numbered stage")?,
        current.next_campaign_stage_with_route(route)?,
    )?;
    let target=match destination {
        crate::finale_flow::CampaignDestination::Stage(target)=>target,
        crate::finale_flow::CampaignDestination::Finale=>return crate::finale_host::request(world),
    };
    let state = capture(world)?;
    if let Some(scene)=crate::campaign_scene_host::scene_after_clear(
        current.campaign_index().ok_or("campaign source index absent")?,target.campaign_index().ok_or("campaign target index absent")?)?{
        return crate::campaign_scene_host::request_after_clear(world,scene,target,state);
    }
    let prepared=prepare_stage(world,target,state)?;
    accept_prepared_stage(world,prepared)
}
///Scene callers finalize the source RNG/context FIRST, then prepare through
///this read-only boundary while the outgoing scene still owns its view.
pub(crate) fn prepare_stage(world:&World,target:StageId,state:CampaignState)->Result<crate::stage_entry::PreparedTargetEntry,String>{
    crate::stage_entry::prepare_target_entry(world,target,StageEntry::Recorded{state})
}
///Only actual campaign carry enters EntryStore after the Published receipt.
///A synthetic NewCampaign postintro recipe must use ordinary stage acceptance,
///not this human-progression recording path.
pub(crate) fn accept_prepared_stage(world:&mut World,prepared:crate::stage_entry::PreparedTargetEntry)->Result<(),String>{
    let target=prepared.target().clone();
    let StageEntry::Recorded{state}=prepared.recipe() else{return Err("campaign transition needs actual carried entry state".into())};
    crate::stage_entry::accept_prepared_target(world,prepared)?;
    //Skip cancellation messages from replacing the preceding request. Subsequent
    //accepted restore/menu cancellation must still cancel this exact intent.
    let cursor = world
        .resource::<Messages<StageEntryLifecycle>>()
        .get_cursor_current();
    world.insert_resource(PendingCampaignRecord {
        target: target.clone(),
        state,
        cursor,
    });
    feedback(world, format!("Entering level {}…", target.as_str()));
    Ok(())
}
fn observe_publication(world: &mut World) {
    let Some(mut pending) = world.remove_resource::<PendingCampaignRecord>() else {
        return;
    };
    let mut published = false;
    let mut cancelled = false;
    for event in pending
        .cursor
        .read(world.resource::<Messages<StageEntryLifecycle>>())
    {
        match event {
            StageEntryLifecycle::Cancelled { target, recipe }
                if target == &pending.target
                    && *recipe
                        == StageEntry::Recorded {
                            state: pending.state,
                        } =>
            {
                cancelled = true;
                break;
            }
            StageEntryLifecycle::Published { target, recipe }
                if target == &pending.target
                    && *recipe
                        == StageEntry::Recorded {
                            state: pending.state,
                        } =>
            {
                published = true;
                break;
            }
            _ => {}
        }
    }
    if cancelled {
        return;
    }
    if !published {
        world.insert_resource(pending);
        return;
    }
    let matches = world
        .get_resource::<LoadedStageEntry>()
        .is_some_and(|loaded| {
            loaded.stage() == &pending.target
                && loaded.recipe()
                    == StageEntry::Recorded {
                        state: pending.state,
                    }
        });
    if !matches {
        return;
    }
    let result = (|| {
        let Some(store) = world.get_resource::<CampaignEntryStore>() else {
            return Ok(None);
        };
        let store = if pending.state.cooperative.is_some() { store.0.local_coop() } else { store.0.clone() };
        store.record(&pending.target, pending.state)?;
        store.load(&pending.target)
    })();
    match result {
        Ok(entry) => crate::modern_menu::campaign_feedback(
            world,
            format!("Entered level {}", pending.target.as_str()),
            entry,
        ),
        Err(error) => {
            error!("campaign entry recording: {error}");
            feedback(
                world,
                format!("Level entered; could not save its entry: {error}"),
            );
        }
    }
}

