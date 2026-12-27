//!44EABC electrical prefix, before held/death admission, using427BC0 cache.
use super::*;
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct ElectricalPrefixParams<'w, 's> {
    player: Query<'w, 's,
        (
            Entity,
            &'static ActorSlot,
            &'static CharacterId,
            &'static mut crate::actor_contact_effect::ActorContactEffect,
        ),
        With<Player>,
    >,
    lives: Res<'w, PlayerLives>,
    geometry: Res<'w, cached_actor_geometry::ActorFrameGeometry>,
    art: Res<'w, CharacterAssets>,
    camera: Res<'w, CameraHeading>,
    run: Res<'w, StageRun>,
    effects: ResMut<'w, world_effects::WorldEffects>,
    combat: ResMut<'w, CombatDirector>,
}
pub(crate) fn advance(params:ElectricalPrefixParams<'_, '_>) {
    let mut actors=params.player.iter().map(|(entity,..)|entity);
    let subject=actors.next().filter(|_|actors.next().is_none());
    drop(actors);
    electrical_for(subject,crate::game::PlayerSlot::FIRST,params);
}

pub(crate) fn electrical_for(subject:Option<Entity>, owner:crate::game::PlayerSlot,params:ElectricalPrefixParams<'_, '_>) {
    let ElectricalPrefixParams { mut player, lives, geometry, art, camera, run, mut effects, mut combat } = params;
    let Some(subject)=subject else{return};
    let Ok((entity, slot, character, mut state)) = player.get_mut(subject) else {
        return;
    };
    let Some(kind)=character.player_source_kind()else{error!("player prefix source identity absent");return};
    match actor_presence::project(*slot,true,kind,Some(&lives)){Ok(Some(_))=>{},Ok(None)=>return,Err(error)=>{error!("player prefix presence: {error}");return}}
    if state.flags & 1 == 0 {
        return;
    }
    let Ok(tick) = i32::try_from(run.ticks + 1) else {
        error!("player effect clock exceeds source integer");
        return;
    };
    if let Err(error) = state.advance(tick, |flags, mask| {
        effects
            .electrical_contact_effect(art.executable(), flags, mask, &mut combat, |joint| {
                geometry.view(entity, *slot).joint(
                    &art,
                    u8::try_from(joint).map_err(|_| "invalid electrical joint")?,
                    camera.pose(),
                )
            })
            .map(|_| ())
    }) {
        error!("player electrical prefix: {error}");
    }

}


///Outer448A80 precedes427BC0/player callbacks and must continue after removal.
pub(super) fn advance_host(
    session:Option<Res<crate::game::player_session::SessionPlayers>>,
    lives: Res<PlayerLives>,
    mut terminal: ResMut<PlayerRunTerminal>,
    mut next: ResMut<NextState<GamePhase>>,
    run: Res<StageRun>,
    mut telemetry: ResMut<crate::telemetry::Telemetry>,
) {
    let exit=if session.as_deref().is_some_and(|session|session.count()==2){
        terminal.advance_cooperative(&lives)
    }else{terminal.advance_solo(lives.get(crate::game::PlayerSlot::FIRST))};
    if exit {
        telemetry.record_event(run.ticks + 1, "game_over", "player lives exhausted");
        next.set(GamePhase::Lost);
    }
}
