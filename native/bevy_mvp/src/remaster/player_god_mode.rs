//! Native cheat policy, deliberately separate from PC44E970 life rules.
//! Enabling God during a still-Playing terminal countdown cancels that pending
//! defeat. Once Lost, Retry owns the new attempt instead.
use super::*;
use crate::game::{PlayerIntents, PlayerSlot};
pub(super) fn advance(
    phase: Res<State<GamePhase>>,
    dev: Res<DevStart>,
    stage: Res<StageBlueprint>,
    life_owners: (ResMut<PlayerLives>, ResMut<PlayerRunTerminal>),
    mut next: ResMut<NextState<GamePhase>>,
    motion: crate::character_pose::PoseMotionParams,
    items: Res<WorldItems>,
    mut intents: ResMut<PlayerIntents>,
    run: Res<StageRun>,
    mut telemetry: ResMut<crate::telemetry::Telemetry>,
    mut players: Query<
        (
            &ActorSlot,
            &CharacterId,
            &mut Fighter,
            &mut Body,
            &mut PlayerStride,
            &mut PlayerEquipment,
            &mut ActorContactHistory,
            Option<&mut Visibility>,
        ),
        With<Player>,
    >,
) {
    let (mut lives, mut terminal) = life_owners;
    if *phase.get() != GamePhase::Playing || !dev.god_mode {
        return;
    }
    for (
        slot,
        character,
        mut fighter,
        mut body,
        mut stride,
        mut equipment,
        mut contacts,
        visibility,
    ) in &mut players
    {
        let Ok(owner) = PlayerSlot::new(slot.0) else {
            continue;
        };
        let intent = intents.get_mut(owner);
        let selected_motion = match motion.for_actor(true, *slot, *character) {
            Ok(profile) => profile,
            Err(error) => {
                error!("god recovery selected motion: {error:?}");
                return;
            }
        };
        let idle_root = match selected_motion.equipped_idle_steps(&equipment, &items) {
            Ok(idle) => idle[0],
            Err(error) => {
                error!("god recovery equipped idle: {error}");
                return;
            }
        };
        if !terminal.cancel_pending_defeat_for_god_mode(lives.get_mut(owner)) {
            continue;
        }
        telemetry.record_event(
            run.ticks + 1,
            "god_mode_recovery",
            "native policy cancelled pending defeat before outer host",
        );
        fighter.health = stage.player_health;
        fighter.stagger = 0.;
        fighter.attack = None;
        body.velocity = Vec2::ZERO;
        equipment.held_action = None;
        equipment.animation = None;
        equipment.pending = None;
        stride.reaction = None;
        stride.jump = None;
        stride.completed_attack = None;
        stride.turn_frame = None;
        stride.moving = false;
        stride.frame = 12;
        stride.stand_frame = Some(1);
        stride.last_root = idle_root;
        contacts.clear();
        *intent = PlayerIntent::default();
        if let Some(mut visibility) = visibility {
            *visibility = Visibility::Inherited;
        }
        if matches!(&*next, NextState::Pending(GamePhase::Lost)) {
            *next = NextState::Unchanged;
        }
    }
}
