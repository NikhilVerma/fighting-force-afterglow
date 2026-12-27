//! Optional, player-local hints. Reading these can never affect admission.
use super::{ActorSlot, Fighter, GamePhase, Player, PlayerSlot, StageRun};
use crate::modern_controls::{ModernControlsSettings, steps_for_ms};
use bevy::prelude::*;

#[derive(Resource, Default)]
pub(crate) struct Feedback([Option<(u64, &'static str)>; 2]);

impl Feedback {
    pub(super) fn missed_grab(&mut self, owner: PlayerSlot, tick: u64, reason: &str) {
        let text = match reason.split_whitespace().next() {
            Some("running") => "Release run to grab",
            Some("requires_walk") => "Walk toward them to grab",
            Some("not_in_front" | "facing_away") => "Face an enemy to grab",
            Some("out_of_reach") => "Move closer to grab",
            Some("target_not_grabbable") => "Cannot grab this target now",
            _ => return,
        };
        self.0[owner.index()] = Some((tick, text));
    }

    pub(super) fn missed_interaction(&mut self, owner: PlayerSlot, tick: u64) {
        self.0[owner.index()] = Some((tick, "Move closer and face the item"));
    }

    pub(super) fn clear(&mut self, owner: PlayerSlot) {
        self.0[owner.index()] = None;
    }

    fn hint(&self, owner: PlayerSlot, now: u64) -> &'static str {
        self.0[owner.index()]
            .and_then(|(at, text)| {
                (now.checked_sub(at)? < steps_for_ms(crate::user_settings::CONTROL_HINT_MS))
                    .then_some(text)
            })
            .unwrap_or_default()
    }
}

#[derive(Component)]
struct Hint(PlayerSlot);

pub(crate) fn install(app: &mut App) {
    app.init_resource::<Feedback>()
        .add_systems(Startup, setup)
        .add_systems(Update, update);
}

fn setup(mut commands: Commands) {
    use crate::cinematic_view_isolation::GameplayHudRoot;
    for index in 0..2 {
        let owner = PlayerSlot::new(index).unwrap();
        let edge = if index == 0 {
            vw(5.)
        } else {
            vw(30. * 100. / 320.)
        };
        let at_edge = Node {
            position_type: PositionType::Absolute,
            left: if index == 0 { edge } else { Val::Auto },
            right: if index == 1 { edge } else { Val::Auto },
            ..default()
        };
        commands.spawn((
            GameplayHudRoot,
            Hint(owner),
            Text::new(""),
            TextFont {
                font_size: 16.0.into(),
                ..default()
            },
            TextColor(Color::srgb(0.97, 0.95, 0.84)),
            BackgroundColor(Color::srgba(0.018, 0.024, 0.055, 0.85)),
            Node {
                bottom: px(142),
                ..at_edge
            },
        ));
    }
}

fn update(
    settings: Res<ModernControlsSettings>,
    phase: Res<State<GamePhase>>,
    run: Res<StageRun>,
    fighters: Query<(&ActorSlot, &Fighter), With<Player>>,
    mut feedback: ResMut<Feedback>,
    mut hints: Query<(&Hint, &mut Text)>,
) {
    let mut active = [false; 2];
    if settings.enabled && *phase.get() == GamePhase::Playing {
        for (slot, fighter) in &fighters {
            let Ok(owner) = PlayerSlot::new(slot.0) else {
                continue;
            };
            if fighter.health <= 0 {
                continue;
            }
            active[owner.index()] = true;
        }
    }
    for (hint, mut text) in &mut hints {
        if !active[hint.0.index()] || !settings.action_hints {
            feedback.clear(hint.0);
        }
        let label = feedback.hint(hint.0, run.ticks);
        if **text != label {
            **text = label.to_owned();
        }
    }
}


