//!Source418D20/418D80 over one canonical actor action owner. The wrapper
//!either completes its own callback or delegates433780 in this same stack.
use super::*;
use fighting_force_pc_core::pc_actor_controller_wrappers::{self as source, Selection, Wrapper};
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct WrapperInputs<'w, 's> {
    art: Res<'w, CharacterAssets>,
    stage: Res<'w, StageBlueprint>,
    run: Res<'w, StageRun>,
    items: Res<'w, WorldItems>,
    commands: Commands<'w, 's>,
    slots: ResMut<'w, ActorSlots>,
    actors: Query<
        'w,
        's,
        (
            Entity,
            &'static ActorSlot,
            &'static mut Body,
            &'static mut Fighter,
            &'static mut EnemyBrain,
            &'static mut EnemyEquipment,
            &'static mut ComboState,
            &'static mut crate::actor_elevation::ActorElevation,
            &'static mut ScriptedActorPlayback,
            &'static mut ActorContactHistory,
        ),
        With<Enemy>,
    >,
}
///Returns true ONLY for the source's real433780 continuation.
pub(super) fn try_advance_slot(In(slot): In<u8>, mut i: WrapperInputs) -> Result<bool, String> {
    let (
        entity,
        actual_slot,
        mut body,
        mut fighter,
        mut brain,
        mut equipment,
        mut combo,
        mut elevation,
        mut animation,
        mut contacts,
    ) = i
        .actors
        .iter_mut()
        .find(|(_, at, ..)| at.0 == slot)
        .ok_or("special wrapper canonical actor absent")?;
    let kind = brain.source_type;
    let wrapper = Wrapper::for_kind(kind).ok_or("actor has no418D20/418D80 wrapper")?;
    let stage = i
        .stage
        .stage_id
        .campaign_index()
        .ok_or("special wrapper source stage absent")? as i32;
    if animation.source_identity() != (kind, stage) {
        return Err("special wrapper canonical identity mismatch".into());
    }
    let tick = i32::try_from(
        i.run
            .ticks
            .checked_add(1)
            .ok_or("special wrapper clock overflow")?,
    )
    .map_err(|_| "special wrapper source tick exceeds signed range")?;
    let decision = source::advance(
        i.art.executable(),
        wrapper,
        stage,
        tick,
        [body.source_position.x, body.source_position.z],
        brain.heading_index,
        animation.action(),
        animation.next_frame(),
    )?;
    if decision.delegate {
        return Ok(true);
    }
    if let Some(grace) = decision.grace {
        brain.spawn_grace_remaining =
            u16::try_from(grace).map_err(|_| "special wrapper negative grace")?;
    }
    if let Some(heading) = decision.heading {
        brain.heading_index = heading;
        fighter.facing = enemy_steering::facing(heading);
    }
    if let Some(selection) = decision.selection {
        match selection {
            Selection::Direct(raw) => {
                animation.select_source_action(&i.art, &mut contacts, raw)?;
            }
            Selection::RequestDefault => {
                let [base, _] = fighting_force_pc_core::pc_actor_spawn::default_action_slots(
                    i.art.executable(),
                    kind,
                )?;
                let mut actor = scripted_recovery::RecoveryActor {
                    slot: *actual_slot,
                    body: &mut body,
                    fighter: &mut fighter,
                    brain: &mut brain,
                    equipment: &mut equipment,
                    combo: &mut combo,
                    elevation: &mut elevation,
                    animation: &mut animation,
                    contacts: &mut contacts,
                };
                scripted_npc_planner::request(
                    &mut actor,
                    &scripted_npc_planner::SelectionInputs {
                        art: &i.art,
                        executable: i.art.executable(),
                        items: &i.items,
                        tick,
                    },
                    base,
                )?;
            }
        }
    }
    if decision.retire {
        //418D80 removes the allocated slot, not a scored/dead combat actor.
        i.slots.release(*actual_slot);
        i.commands.entity(entity).despawn();
    }
    Ok(false)
}


