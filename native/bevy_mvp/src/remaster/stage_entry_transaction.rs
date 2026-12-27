//! Prepared stage-entry transaction. Preparation never changes live owners.
use super::{LoadedStageEntry, PreparedStageEntry, PreparedStageLoad, StageEntry, StageEntrySource};
use super::presentation_entry::{PreparedPresentation,RenderCommit};
use bevy::{
    prelude::*,
    state::state::{StateTransition, StateTransitionSystems},
};
use fighting_force_pc_core::pc_player_character::PcPlayerCharacter;
///Control-plane lease only: not gameplay state or a second scene clock.
///Accepted entry/checkpoint cancellation invalidates detached preparations,
///including a replacement that happens to load the exact same recipe.
#[derive(Resource,Default)]
struct EntryAuthority { generation:u64 }
fn authority(world:&World)->u64 {world.get_resource::<EntryAuthority>().map_or(0,|a|a.generation)}
fn invalidate_preparations(world:&mut World){
    let next=authority(world).checked_add(1).expect("stage-entry authority generation exhausted");
    world.insert_resource(EntryAuthority{generation:next});
}
///Owned CPU/assets/presentation preparation. No World mutation or scene
///cancellation occurs until this token is explicitly accepted.
pub(crate) struct PreparedTargetEntry {
    world:bevy::ecs::world::WorldId,
    authority:u64,
    pending:PendingStageEntry,
}
impl PreparedTargetEntry {
    pub(crate) fn assign_devices(&mut self, assignments: crate::game::InputAssignments) -> Result<(), String> {
        if self.pending.runtime.pair.is_none() || assignments.devices().is_none() {
            return Err("Local co-op requires two players and two devices".into());
        }
        self.pending.assignments = Some(assignments);
        Ok(())
    }
    pub(crate) fn target(&self)->&crate::stage_catalog::StageId {self.pending.loaded.stage()}
    pub(crate) fn recipe(&self)->StageEntry {self.pending.loaded.recipe()}
    ///Build a persisted one-entry context; this DOES NOT reseed this token's
    ///already initialized map. Prepare a new token with the returned recipe.
    pub(crate) fn recipe_with_source_rng(&self,rng:u32)->Result<StageEntry,String>{
        self.pending.runtime.entry_with_source_rng(rng)
    }
}
#[derive(Resource)]
struct PendingStageEntry {
    previous:LoadedStageEntry,runtime:Box<PreparedStageEntry>,loaded:LoadedStageEntry,
    presentation:PreparedPresentation,
    assignments:Option<crate::game::InputAssignments>,
}
#[derive(Message, Clone, Debug)]
pub(crate) enum StageEntryLifecycle {
    Published { target: crate::stage_catalog::StageId, recipe: StageEntry },
    Cancelled { target: crate::stage_catalog::StageId, recipe: StageEntry },
}
fn cancelled(world: &mut World, pending: &PendingStageEntry) {
    world.write_message(StageEntryLifecycle::Cancelled { target:pending.loaded.stage().clone(),recipe:pending.loaded.recipe() });
}
/// Accept one new request only after every CPU factory and render preflight has
/// succeeded. A failed preparation leaves both the attempt and prior request intact.
pub(crate) fn queue_fresh(world: &mut World, player: PcPlayerCharacter) -> Result<(), String> {
    queue_entry(world, StageEntry::Fresh { player })
}
pub(crate) fn queue_entry(world:&mut World,entry:StageEntry)->Result<(),String>{
    let target=world.get_resource::<LoadedStageEntry>().ok_or("fresh entry needs a loaded stage recipe")?.stage().clone();
    queue_target_entry(world,target,entry)
}
///Read-only detached preparation. The caller may retain the old cinematic
///view while constructing the destination from its final source RNG context.
pub(crate) fn prepare_target_entry(world:&World,target:crate::stage_catalog::StageId,entry:StageEntry)->Result<PreparedTargetEntry,String>{
    if !super::native_stage_admitted(&target) {return Err(format!("stage{} has no campaign entry factory",target.as_str()));}
    let previous=world.get_resource::<LoadedStageEntry>().cloned().ok_or("fresh entry needs a loaded stage recipe")?;
    let source=world.get_resource::<StageEntrySource>().cloned().ok_or("fresh entry needs its configured stage source")?;
    let PreparedStageLoad{mut runtime,assets,loaded}=source.prepare_complete(&target,entry,false,false)?;
    if entry.campaign_state().is_none() {
        if let Some(active) = world.get_resource::<crate::damage::DamageRules>() {
            runtime.damage.set_difficulty(active.difficulty());
        }
    }
    previous.validate_presentation_reuse(&loaded)?;
    let presentation=PreparedPresentation::prepare(world,&runtime,&loaded,assets)?;
    let assignments = runtime.pair.as_ref().and_then(|_| world.get_resource::<crate::game::InputAssignments>().cloned());
    Ok(PreparedTargetEntry{world:world.id(),authority:authority(world),
        pending:PendingStageEntry{previous,runtime,loaded,presentation,assignments}})
}
///Accept only in the same live authority that admitted this preparation.
///All input-driven checks precede existing outgoing-host cancellation.
///The later StateTransition commit retains its existing fallibility contract.
pub(crate) fn accept_prepared_target(world:&mut World,prepared:PreparedTargetEntry)->Result<(),String>{
    if prepared.pending.runtime.pair.is_some()
        && prepared.pending.assignments.as_ref().and_then(crate::game::InputAssignments::devices).is_none() {
        return Err("Choose both devices in Local co-op".into());
    }
    if prepared.world!=world.id(){return Err("prepared stage entry belongs to another world".into())}
    if prepared.authority!=authority(world)||world.get_resource::<LoadedStageEntry>()!=Some(&prepared.pending.previous){
        return Err("prepared stage entry was superseded by an accepted replacement".into())
    }
    //Check exhaustion before the outgoing host's admitted release can publish.
    authority(world).checked_add(1).ok_or("stage-entry authority generation exhausted")?;
    crate::finale_host::cancel_accepted_transition(world)?;
    crate::campaign_scene_host::cancel_accepted_transition(world)?;
    cancel_pending_entry(world);
    world.insert_resource(prepared.pending);
    Ok(())
}
///Explicit target identity; existing ordinary/F9/menu callers retain this
///prepare-then-accept behavior. No asset reload occurs after acceptance.
pub(crate) fn queue_target_entry(world:&mut World,target:crate::stage_catalog::StageId,entry:StageEntry)->Result<(),String>{
    let prepared=prepare_target_entry(world,target,entry)?;
    accept_prepared_target(world,prepared)
}
/// Called by the existing accepted-checkpoint boundary, before phase queuing.
/// A request accepted later is independent and will not be erased by finalizers.
pub(crate) fn cancel_pending_entry(world: &mut World) {
    invalidate_preparations(world);
    if let Some(pending)=world.remove_resource::<PendingStageEntry>() { cancelled(world,&pending); }
}
pub(crate) fn pending_target_stage(world:&World)->Option<&crate::stage_catalog::StageId>{
    world.get_resource::<PendingStageEntry>().map(|pending|pending.loaded.stage())
}
pub(crate) fn pending_entry(world: &World) -> Option<StageEntry> {
    world
        .get_resource::<PendingStageEntry>()
        .map(|pending| pending.loaded.recipe())
}

///A checkpoint cannot omit an accepted entry or a partially published view.
pub(crate) fn checkpoint_capture_ready(world: &World) -> Result<(), String> {
    if world.contains_resource::<PendingStageEntry>() || world.contains_resource::<RenderCommit>() {
        return Err("stage entry is still being published; retry checkpoint after the transition".into());
    }
    Ok(())
}

pub(crate) fn install_transactions(app: &mut App) {
    app.init_resource::<EntryAuthority>();
    app.add_message::<StageEntryLifecycle>();
    app.add_systems(
        StateTransition,
        commit.before(StateTransitionSystems::DependentTransitions),
    );
    app.add_systems(
        StateTransition,
        finish.after(StateTransitionSystems::EnterSchedules),
    );
}
fn commit(world: &mut World) {
    if let Err(error) = try_commit(world) {
        report_failure(world, error);
    }
}
fn report_failure(world: &mut World, error: String) {
    error!("stage entry transaction: {error}");
    // A failed post-validation commit cannot safely run the next gameplay tick.
    world.write_message(AppExit::error());
}
fn try_commit(world: &mut World) -> Result<(), String> {
    let Some(pending) = world.remove_resource::<PendingStageEntry>() else {
        return Ok(());
    };
    if world.contains_resource::<crate::post_game_host::PendingCheckpointRestore>() {
        //The accepted-restore boundary already removed every older request.
        //This request was made later: keep it until that phase commit finishes.
        world.insert_resource(pending);
        return Ok(());
    }
    if world.get_resource::<LoadedStageEntry>() != Some(&pending.previous) {
        cancelled(world,&pending);
        return Ok(()); //Another accepted entry/restore owns the current recipe.
    }
    let PendingStageEntry{runtime,loaded,presentation,assignments,..}=pending;
    let initial_hud=runtime.stage.player_health as i16;
    //Only outgoing queued cues are removed, before begin_stage can emit new ones.
    if let Some(mut cues)=world.get_resource_mut::<crate::game_audio::SoundCueQueue>(){cues.clear_pending();}
    let render=presentation.install(world)?;
    super::install::replace_baseline(world,runtime,loaded)?;
    if let Some(assignments) = assignments {
        world.insert_resource(assignments);
    }
    // These are exact startup-default transient owners not reset by begin_stage.
    // Keep settings, telemetry, stores, retained checkpoints and DevStart intact.
    world.insert_resource(crate::modern_controls::PlayerModernInputMemories::default());
    world.insert_resource(crate::player_jump::SpecialMotionContacts::default());
    world.insert_resource(crate::impact_effects::ImpactEffects::default());
    world.insert_resource(crate::game::PlayerPosesBeforeUpdate::default());
    world.insert_resource(crate::game::enemy_fire::PendingShots::default());
    world.insert_resource(crate::game::enemy_fire::FiringOrigins::default());
    world.insert_resource(crate::presentation::SourceHudState::new(initial_hud));
    world.insert_resource(render);
    world
        .resource_mut::<NextState<crate::game::GamePhase>>()
        .set(crate::game::GamePhase::Playing);
    Ok(())
}
fn finish(world: &mut World) {
    let Some(pending) = world.remove_resource::<RenderCommit>() else {
        return;
    };
    let result = (|| {
        if !world.resource::<crate::stage_flow::StageRun>().started {
            return Err("fresh entry did not complete its existing begin_stage allocation".into());
        }
        pending.apply(world)?;
        let loaded=world.resource::<LoadedStageEntry>();
        let detail=format!("stage={} recipe={:?}",loaded.stage().as_str(),loaded.recipe());
        let tick=world.resource::<crate::stage_flow::StageRun>().ticks;
        if let Some(mut telemetry)=world.get_resource_mut::<crate::telemetry::Telemetry>() {
            telemetry.record_event(tick,"stage_entry_committed",&detail);
        }
        let loaded=world.resource::<LoadedStageEntry>();
        let event=StageEntryLifecycle::Published{target:loaded.stage().clone(),recipe:loaded.recipe()};
        world.write_message(event);
        Ok(())
    })();
    if let Err(error) = result {
        report_failure(world, error);
    }
}
///Validated saved baseline prepared before actor teardown.
pub(crate) struct PreparedStageRestore{runtime:Box<PreparedStageEntry>,loaded:LoadedStageEntry,presentation:PreparedPresentation}
pub(crate) struct StageRestoreRender(RenderCommit);
pub(crate) fn prepare_snapshot_baseline(world:&World,saved:&LoadedStageEntry)->Result<PreparedStageRestore,String>{
    let current=world.get_resource::<LoadedStageEntry>().ok_or("saved stage recipe has no current loaded stage owner")?;
    let source=world.get_resource::<StageEntrySource>().ok_or("saved stage recipe has no configured source")?;
    let PreparedStageLoad{runtime,assets,loaded}=source.prepare_snapshot(saved,false,false)?;
    current.validate_presentation_reuse(&loaded)?;
    let presentation=PreparedPresentation::prepare(world,&runtime,&loaded,assets)?;
    Ok(PreparedStageRestore{runtime,loaded,presentation})
}
impl PreparedStageRestore{
    ///After old actors are removed, before mutable snapshot fields (including
    ///saved mixer state) are applied. Retains outgoing audio until owned stop.
    pub(crate) fn install(self,world:&mut World)->Result<StageRestoreRender,String>{
        let Self{runtime,loaded,presentation}=self;
        let render=presentation.install(world)?;
        super::install::replace_baseline(world,runtime,loaded)?;
        Ok(StageRestoreRender(render))
    }
}
impl StageRestoreRender{
    ///After saved Prop/Scene remapping and derived service reconstruction.
    pub(crate) fn apply(self,world:&mut World)->Result<(),String>{self.0.apply(world)}
}


///The existing presentation plan is kept separate from the disposable domain.
///Its current install/apply methods remain fallible and require the subsequent
///prepared-view refactor; this token alone is not a complete restore transaction.
pub(crate) struct PreparedSnapshotPresentation(PreparedPresentation);
impl PreparedStageRestore {
    pub(crate) fn into_staging(self) -> Result<(World, PreparedSnapshotPresentation), String> {
        let Self { runtime, loaded, presentation } = self;
        let mut staged = World::new();
        super::install::replace_baseline(&mut staged, runtime, loaded)?;
        Ok((staged, PreparedSnapshotPresentation(presentation)))
    }
}
impl PreparedSnapshotPresentation {
    ///Returns audio separately: mixer/backend admission is a distinct boundary.
    ///The caller must not publish a finale/terminal projection through this token.
    pub(crate) fn admit_renderer(self,backend:&World,domain:&mut World)->Result<(crate::game_audio::PreparedAudioBank,super::presentation_entry::AdmittedCheckpointRender),String>{
        self.0.admit_checkpoint(backend,domain)
    }

    pub(crate) fn install(self, world: &mut World) -> Result<StageRestoreRender, String> {
        self.0.install(world).map(StageRestoreRender)
    }
}

