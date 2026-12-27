//! Modal input capture. Changes are made to the settings draft. One captured
//! edge cannot activate menu buttons, change tabs or leak into gameplay.
use super::{MenuState, egui};
use crate::user_settings::controls::{Action, Bindings, Key, Pad};
use bevy::prelude::*;

#[derive(Clone, Copy, Debug)]
enum Device {
    Keyboard,
    Pad(usize),
}
impl Device {
    const COLUMNS: [Self; 3] = [Self::Keyboard, Self::Pad(0), Self::Pad(1)];

    fn name(self) -> &'static str {
        match self {
            Self::Keyboard => "Keyboard",
            Self::Pad(0) => "P1 controller",
            Self::Pad(_) => "P2 controller",
        }
    }

    fn label(self, bindings: &Bindings, action: Action) -> &'static str {
        match self {
            Self::Keyboard => bindings.keyboard.get(action).label(),
            Self::Pad(index) => bindings.pads[index].get(action).label(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Capture {
    device: Device,
    action: Action,
    separate_interact: bool,
}

impl Capture {
    pub(super) fn prompt(self, ui: &mut egui::Ui) -> bool {
        ui.add_space(25.);
        ui.heading(self.action.display_label(self.separate_interact));
        ui.label(self.device.name());
        ui.add_space(20.);
        ui.label(match self.device {
            Device::Keyboard => {
                "Press a new key. G, Enter, Tab and the function keys are reserved."
            }
            Device::Pad(_) => "Press a button on a controller. Start is reserved for the menu.",
        });
        ui.label("If the button is already in use, the two actions will swap.");
        ui.add_space(20.);
        ui.button("Cancel    Esc / Start").clicked()
    }

    pub(super) fn read(
        self,
        menu: &mut MenuState,
        keys: &ButtonInput<KeyCode>,
        pads: &Query<&Gamepad>,
    ) {
        if keys.just_pressed(KeyCode::Escape)
            || pads.iter().any(|p| p.just_pressed(GamepadButton::Start))
        {
            menu.binding = None;
            menu.status.clear();
            return;
        }
        let modern = menu.draft.responsive_controls;
        let layout = &mut menu.draft.bindings;
        let other = match self.device {
            Device::Keyboard => {
                let Some(&code) = keys.get_just_pressed().next() else {
                    return;
                };
                let Some(key) = Key::from_code(code) else {
                    menu.status = "That key is reserved or unavailable. Try another key.".into();
                    return;
                };
                layout.keyboard.assign(self.action, key)
            }
            Device::Pad(index) => {
                let Some(&button) = pads.iter().find_map(|p| p.get_just_pressed().next()) else {
                    return;
                };
                let Some(button) = Pad::capture(button) else {
                    menu.status = "That button is unavailable. Try another button.".into();
                    return;
                };
                layout.pads[index].assign(self.action, button)
            }
        };
        let selected = self.device.label(layout, self.action);
        let note = other
            .filter(|action| *action != Action::Interact || modern)
            .map(|action| {
                format!(
                    "   ·   {} moved to {}",
                    action.display_label(self.separate_interact),
                    self.device.label(layout, action)
                )
            })
            .unwrap_or_default();
        menu.status = format!(
            "{}   ·   {} on {selected}{note}",
            self.device.name(),
            self.action.display_label(self.separate_interact)
        );
        menu.binding = None;
    }
}

fn interaction_help(modern: bool, separate: bool) -> &'static str {
    match (modern, separate) {
        (false, _) => "Use Punch to pick up items and pull rails.",
        (true, false) => "Use Interact or Punch to pick up items and pull rails.",
        (true, true) => "Use Interact to pick up items and pull rails. Punch stays an attack.",
    }
}

pub(super) fn draw(
    ui: &mut egui::Ui,
    bindings: &Bindings,
    modern: bool,
    separate: bool,
) -> Option<Capture> {
    let mut capture = None;
    let separate_interact = modern && separate;
    ui.horizontal_wrapped(|ui| {
        ui.small(interaction_help(modern, separate));
        ui.small("Choose a binding and press a key or button. Used bindings swap.");
    });
    // Leave space for all twelve actions, including Interact, above Apply.
    ui.spacing_mut().interact_size.y = 22.;
    ui.spacing_mut().button_padding.y = 2.;
    let binding_width = ((ui.available_width() - 206.) / 3.).clamp(82., 192.);
    egui::Grid::new("bindings")
        .striped(true)
        .spacing([10., 2.])
        .show(ui, |ui| {
            ui.strong("Action");
            for device in Device::COLUMNS {
                ui.strong(device.name());
            }
            ui.end_row();
            for action in Action::ALL {
                if action == Action::Interact && !modern {
                    continue;
                }
                ui.label(action.display_label(separate_interact));
                for device in Device::COLUMNS {
                    let button = ui.add_sized(
                        [binding_width, 22.],
                        egui::Button::new(device.label(bindings, action)),
                    );
                    if button.has_focus() {
                        button.scroll_to_me(None);
                    }
                    if button.clicked() {
                        capture = Some(Capture {
                            device,
                            action,
                            separate_interact,
                        });
                    }
                }
                ui.end_row();
            }
        });
    capture
}

/// These are instructions for existing PC actions. Never turn a displayed
/// combination into a macro. The player still has to time each input.
pub(super) fn moves(ui: &mut egui::Ui, bindings: &Bindings, modern: bool, separate: bool) {
    use Action::*;
    ui.heading("Fighting moves");
    ui.label(interaction_help(modern, separate));
    ui.add_space(4.);
    egui::Grid::new("move_guide")
        .striped(true)
        .spacing([16., 5.])
        .show(ui, |ui| {
            ui.strong("Move");
            for device in Device::COLUMNS {
                ui.strong(device.name());
            }
            ui.strong("When");
            ui.end_row();
            ui.strong("Pick up / pull rail");
            for device in Device::COLUMNS {
                let interact = device.label(bindings, Interact);
                let punch = device.label(bindings, Punch);
                match (modern, separate) {
                    (false, _) => ui.label(punch),
                    (true, false) => ui.label(format!("{interact} or {punch}")),
                    (true, true) => ui.label(interact),
                };
            }
            ui.label("Face the item or rail.");
            ui.end_row();
            ui.strong("Walking grab");
            for device in Device::COLUMNS {
                ui.label(device.label(bindings, Special));
            }
            ui.label("Walk toward a nearby enemy.");
            ui.end_row();
            for (name, actions, timing) in [
                ("Low kick", [Punch, Kick], "Press together."),
                ("Jump kick", [Jump, Kick], "Kick as you leave the ground."),
                ("Flying kick", [Run, Kick], "Kick while running."),
                ("Slide kick", [Run, Punch], "Punch while running."),
                ("Special", [Jump, Punch], "Press together."),
            ] {
                ui.strong(name);
                for device in Device::COLUMNS {
                    let [first, second] = actions.map(|a| device.label(bindings, a));
                    ui.label(format!("{first} + {second}"));
                }
                ui.label(timing);
                ui.end_row();
            }
        });
    ui.separator();
    ui.label(format!(
        "Special costs {} HP. Pressing Grab while standing performs a rear attack.",
        crate::player_special::HEALTH_COST
    ));
    ui.small("The left stick always moves. Esc or Start pauses the game.");
}


