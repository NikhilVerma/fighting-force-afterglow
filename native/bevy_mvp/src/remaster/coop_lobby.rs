//! Local couch setup. A physical pad can be selected by name or identified
//! by pressing one of its buttons. Device IDs live only for this session.
use super::{Action, LevelEntry, MenuState, Page, StageId, campaign_stages, egui};
use crate::{
    game::InputAssignments,
    local_coop::{self, Device},
};
use bevy::prelude::*;
use fighting_force_pc_core::pc_player_character::PcPlayerCharacter as Fighter;
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub(super) struct Lobby {
    players: [Fighter; 2],
    devices: [Option<Device>; 2],
    stage: usize,
    saved: bool,
    pub entries: BTreeMap<String, LevelEntry>,
}
impl Default for Lobby {
    fn default() -> Self {
        Self {
            players: [Fighter::Hawk, Fighter::Mace],
            devices: [Some(Device::Keyboard), None],
            stage: 0,
            saved: false,
            entries: BTreeMap::new(),
        }
    }
}

impl Lobby {
    pub fn with_entries(entries: BTreeMap<String, LevelEntry>) -> Self {
        Self {
            entries,
            ..default()
        }
    }
    fn choose(&mut self, seat: usize, device: Device) {
        if self.devices[1 - seat] == Some(device) {
            self.devices.swap(0, 1);
        } else {
            self.devices[seat] = Some(device);
        }
    }

    fn fighter(&mut self, seat: usize, player: Fighter) {
        if self.players[1 - seat] == player {
            self.players.swap(0, 1);
        } else {
            self.players[seat] = player;
        }
    }

    fn open_seats(&mut self, devices: &[Choice]) {
        for seat in 0..2 {
            if self.devices[seat].is_none_or(|device| !devices.iter().any(|c| c.device == device)) {
                self.devices[seat] = devices
                    .iter()
                    .map(|c| c.device)
                    .find(|device| Some(*device) != self.devices[1 - seat]);
            }
        }
    }

    fn target(&self) -> StageId {
        campaign_stages()[self.stage].clone()
    }

    fn recorded(&self, stage: &StageId) -> Option<crate::campaign_state::CampaignState> {
        self.entries
            .get(stage.as_str())
            .map(|e| e.state)
            .filter(|state| state.cooperative.is_some())
    }

    pub fn start(&self, world: &mut World) -> Result<(), String> {
        let [Some(first), Some(second)] = self.devices else {
            return Err("Connect a controller for the second player".into());
        };
        let stage = self.target();
        if self.saved {
            let state = self
                .recorded(&stage)
                .ok_or("The saved co-op entry is unavailable")?;
            local_coop::enter(
                world,
                stage,
                crate::stage_entry::StageEntry::Recorded { state },
                [first, second],
            )
        } else {
            local_coop::start(world, stage, self.players, [first, second])
        }
    }
}

#[derive(Debug)]
struct Choice {
    device: Device,
    name: String,
    active: bool,
}

fn connected(pads: &Query<(Entity, &Gamepad, Option<&Name>)>) -> Vec<Choice> {
    let mut rows: Vec<_> = pads.iter().collect();
    rows.sort_by_key(|(id, _, _)| id.to_bits());
    let mut choices = vec![Choice {
        device: Device::Keyboard,
        name: "Keyboard".into(),
        active: false,
    }];
    for (index, (entity, pad, name)) in rows.into_iter().enumerate() {
        let name = name.map(Name::as_str).unwrap_or("Controller");
        choices.push(Choice {
            device: Device::Pad(entity),
            name: format!("{}   {name}", index + 1),
            active: pad.get_pressed().next().is_some() || pad.left_stick().length() > 0.55,
        });
    }
    choices
}

pub(super) fn draw(
    ui: &mut egui::Ui,
    lobby: &mut Lobby,
    pads: &Query<(Entity, &Gamepad, Option<&Name>)>,
    focus: &mut bool,
    actions: &mut MessageWriter<Action>,
) {
    let choices = connected(pads);
    lobby.open_seats(&choices);
    let ready = lobby.devices.iter().all(Option::is_some);
    ui.heading("Local co-op");
    ui.label("Use a keyboard and controller, or connect two controllers.");
    ui.add_space(8.);
    let levels = campaign_stages();
    ui.horizontal_wrapped(|ui| {
        let prev = ui.button("Previous");
        if *focus && !ready {
            prev.request_focus();
            *focus = false;
        }
        if prev.clicked() {
            lobby.stage = (lobby.stage + levels.len() - 1) % levels.len();
            lobby.saved = false;
        }
        ui.strong(levels[lobby.stage].menu_title());
        if ui.button("Next").clicked() {
            lobby.stage = (lobby.stage + 1) % levels.len();
            lobby.saved = false;
        }
        if lobby.recorded(&levels[lobby.stage]).is_some() {
            ui.checkbox(&mut lobby.saved, "Use saved co-op entry");
        }
    });
    let recorded = if lobby.saved {
        lobby.recorded(&levels[lobby.stage])
    } else {
        None
    };
    let fighters = recorded
        .and_then(|state| state.cooperative?.entry(state).ok().map(|p| p.0))
        .unwrap_or(lobby.players);
    ui.add_space(10.);
    ui.columns(2, |columns| {
        for (seat, ui) in columns.iter_mut().enumerate() {
            let accent = [
                egui::Color32::from_rgb(251, 192, 92),
                egui::Color32::from_rgb(109, 212, 222),
            ][seat];
            egui::Frame::group(ui.style())
                .fill(egui::Color32::from_rgb(24, 32, 55))
                .stroke(egui::Stroke::new(1., accent.gamma_multiply(0.55)))
                .corner_radius(14)
                .inner_margin(15.)
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!("P{}    {:?}", seat + 1, fighters[seat]))
                            .strong()
                            .size(22.)
                            .color(accent),
                    );
                    if let Some(state) = recorded {
                        let second = state.cooperative.unwrap().second;
                        let (hp, lives, score) = if seat == 0 {
                            (state.health, state.lives, state.score)
                        } else {
                            (i32::from(second.health), second.remaining, second.score)
                        };
                        ui.label(format!("HP {hp}   ·   Lives {lives}   ·   Score {score}"));
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            for fighter in [
                                Fighter::Hawk,
                                Fighter::Mace,
                                Fighter::Smasher,
                                Fighter::Alana,
                            ] {
                                if ui
                                    .selectable_label(
                                        lobby.players[seat] == fighter,
                                        format!("{fighter:?}"),
                                    )
                                    .clicked()
                                {
                                    lobby.fighter(seat, fighter);
                                }
                            }
                        });
                    }
                    ui.separator();
                    for c in &choices {
                        let mut label = egui::RichText::new(&c.name);
                        if c.active {
                            label = label.color(accent).strong();
                        }
                        if ui
                            .selectable_label(lobby.devices[seat] == Some(c.device), label)
                            .clicked()
                        {
                            lobby.choose(seat, c.device);
                        }
                    }
                    if lobby.devices[seat].is_none() {
                        ui.colored_label(accent, "Waiting for a controller…");
                    }
                });
        }
    });
    ui.add_space(8.);
    ui.small("Press a button to identify a controller. Choose an occupied fighter or device to swap seats.");
    ui.small("Your solo saves stay separate.");
    ui.add_space(15.);
    ui.horizontal_wrapped(|ui| {
        let launch = ui.add_enabled(
            ready,
            egui::Button::new("Start together").min_size(egui::vec2(180., 38.)).corner_radius(20),
        );
        if *focus && ready {
            launch.request_focus();
            *focus = false;
        }
        if launch.clicked() {
            actions.write(Action::Join);
        }
        if ui.button("Back").clicked() {
            actions.write(Action::Open(Page::Home));
        }
    });
}

pub(super) fn disconnected(assignments: Option<&InputAssignments>, pads: &Query<&Gamepad>) -> bool {
    assignments
        .and_then(InputAssignments::devices)
        .is_some_and(|devices| {
            devices
                .iter()
                .any(|d| matches!(d, Device::Pad(id) if pads.get(*id).is_err()))
        })
}

pub(super) fn recovery(
    ui: &mut egui::Ui,
    assignments: Option<&InputAssignments>,
    pads: &Query<(Entity, &Gamepad, Option<&Name>)>,
    focus: &mut bool,
    actions: &mut MessageWriter<Action>,
) -> bool {
    let Some(devices) = assignments.and_then(InputAssignments::devices) else {
        return false;
    };
    let choices = connected(pads);
    let mut missing = false;
    for (seat, device) in devices.into_iter().enumerate() {
        if choices.iter().any(|c| c.device == device) {
            continue;
        }
        missing = true;
        ui.strong(format!("Player {} disconnected", seat + 1));
        ui.label("Reconnect the controller or choose a replacement.");
        for choice in choices.iter().filter(|c| !devices.contains(&c.device)) {
            if super::button(ui, &format!("Use {}", choice.name), focus).clicked() {
                actions.write(Action::Reconnect(seat, choice.device));
            }
        }
    }
    missing
}

pub(super) fn reconnect(world: &mut World, seat: usize, device: Device) -> Result<(), String> {
    let mut devices = world
        .get_resource::<InputAssignments>()
        .and_then(InputAssignments::devices)
        .ok_or("No local co-op game to reconnect")?;
    if devices[seat].available(world) || devices.contains(&device) || !device.available(world) {
        return Err("Check both controllers and try again".into());
    }
    devices[seat] = device;
    // Preserve the other seat even when both controllers are missing.
    let assignments = local_coop::route_devices(devices)?;
    world.insert_resource(assignments);
    world.resource_mut::<MenuState>().focus_first = true;
    Ok(())
}


