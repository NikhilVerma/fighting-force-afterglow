//! Optional modern interaction feedback using the current committed action.
use super::{
    ActorSlot, Body, CharacterAssets, CharacterId, Fighter, GamePhase, Player, PlayerEquipment,
    PlayerGrapple, PlayerHeading, PlayerLives, PlayerStride, WorldCollision, WorldItems,
    enemy_grab::EnemyGrab, player_action_selection, player_ground_action, rail_weapon,
};
use crate::modern_controls::ModernControlsSettings;
use crate::user_settings::controls::Action;
use bevy::prelude::*;

#[path = "pickup_labels.rs"]
mod labels;

/// The visible player choice. A queued press must still pass the PC selector
/// when it reaches the controller, even if this slot has since been reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) enum InteractionTarget {
    Item { slot: usize, model: i32 },
    Rail(usize),
}

#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct InteractionTargets(pub [Option<InteractionTarget>; 2]);

#[derive(Component)]
struct PickupPrompt;

pub(crate) fn install(app: &mut App) {
    app.init_resource::<InteractionTargets>();
    app.add_systems(Startup, |mut commands: Commands| {
        commands.spawn((
            crate::cinematic_view_isolation::GameplayHudRoot,
            PickupPrompt,
            Text::new(""),
            TextFont {
                font_size: 18.0.into(),
                ..default()
            },
            TextColor(Color::srgb(1.0, 0.9, 0.55)),
            // Keep the same visible key label readable against bright ground
            // reflections and impacts. Empty text takes no screen space.
            BackgroundColor(Color::srgba(0.018, 0.024, 0.055, 0.84)),
            Node {
                position_type: PositionType::Absolute,
                bottom: px(100),
                left: percent(40),
                ..default()
            },
        ));
    })
    .add_systems(Update, update);
}

fn hint(
    legend: &super::InputLegend,
    owner: super::PlayerSlot,
    paired: bool,
    separate: bool,
    action: &str,
) -> String {
    let interact = legend.label(owner, Action::Interact);
    let punch = legend.label(owner, Action::Punch);
    let who = if paired {
        format!("P{}  ", owner.index() + 1)
    } else {
        String::new()
    };
    // Keep the familiar one-key cue on shared keyboard layouts. Spell out
    // the dedicated button alone for long controller names and split input.
    if !separate && !paired && punch.len() == 1 && interact.len() == 1 {
        format!("{punch}: {action} (or {interact})")
    } else {
        format!("{who}{interact}: {action}")
    }
}

fn update(
    settings: Res<ModernControlsSettings>,
    phase: Res<State<GamePhase>>,
    items: Res<WorldItems>,
    collision: Res<WorldCollision>,
    art: Res<CharacterAssets>,
    lives: Res<PlayerLives>,
    grapple: Res<PlayerGrapple>,
    enemy_grab: Res<EnemyGrab>,
    legend: Option<Res<super::InputLegend>>,
    rails: Option<Res<rail_weapon::ExtractedRails>>,
    mut targets: Option<ResMut<InteractionTargets>>,
    player: Query<
        (
            &ActorSlot,
            &Fighter,
            &Body,
            &PlayerHeading,
            &PlayerEquipment,
            &CharacterId,
            &PlayerStride,
        ),
        With<Player>,
    >,
    mut prompt: Query<&mut Text, With<PickupPrompt>>,
) {
    if let Some(targets) = targets.as_deref_mut() {
        targets.0 = [None; 2];
    }
    let Ok(mut text) = prompt.single_mut() else {
        return;
    };
    text.clear();
    if !settings.enabled || *phase.get() != GamePhase::Playing {
        return;
    }
    let default = super::InputLegend::default();
    let legend = legend.as_deref().unwrap_or(&default);
    let paired = player.iter().len() > 1;
    let mut prompts = [String::new(), String::new()];
    for (slot, fighter, body, heading, equipment, character, stride) in &player {
        let Ok(owner) = super::PlayerSlot::new(slot.0) else {
            continue;
        };
        if lives.get(owner).is_dying()
            || grapple.links(*slot).is_linked()
            || enemy_grab.links(*slot).is_linked()
            || enemy_grab
                .pair_for_victim(owner)
                .is_some_and(|pair| pair.victim_action.is_some())
            || fighter.health <= 0
            || fighter.stagger > 0.0
            || fighter.attack.is_some()
            || equipment.animation.is_some()
            || equipment.held_action.is_some()
            || equipment.wrench.is_some()
            || stride.jump.is_some()
            || stride.reaction.is_some()
            || stride.turn_frame.is_some()
        {
            continue;
        }
        let Ok(raw) = player_action_selection::current_for_request_for_owner(
            owner, *character, fighter, stride, equipment, &grapple, &art, &items,
        ) else {
            continue;
        };
        if !player_ground_action::allows_pickup(raw) {
            continue;
        }
        // 0044FB26 checks the directional link before selecting a loose
        // item. WRENCH1 can also start with a weapon already in hand.
        if let Some(rails) = rails.as_deref()
            && let Some((index, _)) =
                rail_weapon::facing_rail(&collision, rails, body.source_position, heading.index)
            && art.bound_action_clip(*character, 0x82).is_some()
        {
            prompts[owner.index()] = hint(
                legend,
                owner,
                paired,
                settings.separate_interact,
                "PULL RAIL",
            );
            if let Some(targets) = targets.as_deref_mut() {
                targets.0[owner.index()] = Some(InteractionTarget::Rail(index));
            }
            continue;
        }
        let Ok(Some(item)) = items.nearby_for_character(
            collision.executable(),
            body.source_position,
            heading.index,
            equipment.left,
            equipment.right,
            *character,
        ) else {
            continue;
        };
        if equipment.pickup_action(&items, item).is_err() {
            continue;
        }
        let model = items.slots[item].model_id;
        let Some(name) = labels::name(model) else {
            continue;
        };
        prompts[owner.index()] = hint(
            legend,
            owner,
            paired,
            settings.separate_interact,
            &format!("PICK UP {name}"),
        );
        if let Some(targets) = targets.as_deref_mut() {
            targets.0[owner.index()] = Some(InteractionTarget::Item { slot: item, model });
        }
    }
    **text = prompts
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
}


