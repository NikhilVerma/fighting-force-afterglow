//!Menu intent resolves against loaded authority; choice draft is only UI state.
use super::*;
use fighting_force_pc_core::pc_player_character::PcPlayerCharacter;
pub(super) fn loaded_player(world: &World) -> Result<PcPlayerCharacter, String> {
    world
        .get_resource::<crate::player_content::LoadedPlayerContent>()
        .map(|c| c.player())
        .ok_or("loaded fighter content is unavailable; current attempt retained".into())
}
pub(super) fn fresh_player(world: &World) -> Result<PcPlayerCharacter, String> {
    let player = world
        .resource::<MenuState>()
        .draft_player
        .map_or_else(|| loaded_player(world), Ok)?;
    crate::player_configuration::PlayerConfiguration::from_selection(player)?;
    Ok(player)
}
pub(super) fn accept(
    world: &mut World,
    entry: crate::stage_entry::StageEntry,
) -> Result<(), String> {
    let target = world
        .get_resource::<crate::stage_entry::LoadedStageEntry>()
        .map(|loaded| loaded.stage().clone())
        .ok_or("entry needs a loaded stage identity; current attempt retained")?;
    accept_target(world, target, entry)
}
pub(super) fn accept_target(
    world: &mut World,
    target: StageId,
    entry: crate::stage_entry::StageEntry,
) -> Result<(), String> {
    let prepared=crate::stage_entry::prepare_target_entry(world,target,entry)?;
    accept_prepared(world,prepared)
}
///UI completion remains separate from detached preparation: failed CPU or
///source admission does not close the menu or cancel the current attempt.
pub(super) fn accept_prepared(world:&mut World,prepared:crate::stage_entry::PreparedTargetEntry)->Result<(),String>{
    crate::stage_entry::accept_prepared_target(world,prepared)?;
    close_after_accepted(world);
    Ok(())
}
///Shared UI boundary for an accepted stage OR accepted scene transition.
pub(super) fn close_after_accepted(world:&mut World){
    //Do not cancel the newly accepted transition while closing its menu.
    super::cancel_validation(world);
    let mut menu = world.resource_mut::<MenuState>();
    menu.status.clear();
    menu.capture = false;
    menu.wait_for_release = true;
    menu.closing = true;
}
pub(super) fn retry(world: &mut World) -> Result<(), String> {
    let loaded = world
        .get_resource::<crate::stage_entry::LoadedStageEntry>()
        .cloned()
        .ok_or("retry needs the loaded entry recipe; current attempt retained")?;
    // Original ordinary retry retains the live stream before rebuilding the map.
    // Keep entry health/lives/carry; do not capture the injured outgoing player.
    let incoming_rng = world.resource::<crate::enemy_combat::CombatDirector>().rng_state();
    let baseline = crate::stage_entry::prepare_target_entry(
        world, loaded.stage().clone(), loaded.recipe(),
    )?;
    let mut recipe = baseline.recipe_with_source_rng(incoming_rng)?;
    if let crate::stage_entry::StageEntry::Recorded { state } = &mut recipe {
        if let Some(active) = world.get_resource::<crate::damage::DamageRules>() {
            state.difficulty = active.difficulty();
        }
    }
    accept(world, recipe)
}
pub(super) fn set_choice(menu: &mut MenuState, player: PcPlayerCharacter) -> Result<(), String> {
    crate::player_configuration::PlayerConfiguration::from_selection(player)?;
    menu.draft_player = Some(player);
    Ok(())
}
pub(super) fn choice(ui: &mut egui::Ui, menu: &mut MenuState, loaded: Option<PcPlayerCharacter>) {
    let selected = menu.draft_player.or(loaded);
    ui.add_space(3.);
    ui.small("CHOOSE YOUR FIGHTER");
    ui.horizontal_wrapped(|ui| {
        for player in [
            PcPlayerCharacter::Hawk,
            PcPlayerCharacter::Mace,
            PcPlayerCharacter::Smasher,
            PcPlayerCharacter::Alana,
        ] {
            let fighter = ui.selectable_label(selected == Some(player), format!("{player:?}"));
            if fighter.gained_focus() {
                fighter.scroll_to_me(None);
            }
            if fighter.clicked() {
                set_choice(menu, player).expect("four supported source selections");
            }
        }
    });
    ui.small("A new game resets your current run and equipment.");
    ui.add_space(8.);
}
