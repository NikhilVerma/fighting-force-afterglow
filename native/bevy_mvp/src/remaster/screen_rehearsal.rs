//! A second physical input stream for co-op calibration only. The desktop
//! backend stays disabled. Feed raw Bevy messages so the same deadzones,
//! bindings, edge detection and player assignment run as on a controller.
use std::{
    fs::File,
    io::{BufWriter, Write},
    path::Path,
};

use bevy::{
    input::gamepad::{
        GamepadConnection, GamepadConnectionEvent, RawGamepadButtonChangedEvent, RawGamepadEvent,
    },
    prelude::*,
};
use fighting_force_pc_core::pc_player_character::PcPlayerCharacter;
use serde_json::json;

use crate::{
    content::{CharacterId, StageBlueprint},
    game::{
        Body, Fighter, GamePhase, InputAssignments, PlayerIntents, PlayerSlot,
        player_session::SessionPlayers,
    },
    local_coop::{self, Device},
    player_life::PlayerLives,
};

// This is a wire format for physical buttons, independent of the current mapping.
const BUTTONS: [GamepadButton; 11] = [
    GamepadButton::DPadUp,
    GamepadButton::DPadLeft,
    GamepadButton::DPadDown,
    GamepadButton::DPadRight,
    GamepadButton::RightTrigger2,
    GamepadButton::West,
    GamepadButton::North,
    GamepadButton::East,
    GamepadButton::South,
    GamepadButton::LeftTrigger,
    GamepadButton::RightThumb,
];

pub(super) struct Pair {
    pad: Entity,
    held: u16,
    audit: BufWriter<File>,
}

impl Pair {
    pub(super) fn connect(world: &mut World, directory: &Path) -> Result<Self, String> {
        let file = File::create(directory.join("co-op.jsonl")).map_err(|e| e.to_string())?;
        let pad = world.spawn_empty().id();
        world.write_message(GamepadConnectionEvent::new(
            pad,
            GamepadConnection::Connected {
                name: "Offscreen calibration pad".to_owned(),
                vendor_id: None,
                product_id: None,
            },
        ));
        Ok(Self {
            pad,
            held: 0,
            audit: BufWriter::new(file),
        })
    }

    fn devices(&self) -> [Device; 2] {
        [Device::Keyboard, Device::Pad(self.pad)]
    }

    pub(super) fn start(&self, world: &mut World) -> Result<(), String> {
        if world.resource::<State<GamePhase>>().get() != &GamePhase::Title {
            return Err("Co-op must enter from the title before solo play".into());
        }
        let stage = world.resource::<StageBlueprint>().stage_id.clone();
        local_coop::start(
            world,
            stage,
            [PcPlayerCharacter::Hawk, PcPlayerCharacter::Mace],
            self.devices(),
        )
    }

    pub(super) fn press(&mut self, world: &mut World, buttons: u16) {
        for (index, button) in BUTTONS.into_iter().enumerate() {
            let bit = 1 << index;
            if (self.held ^ buttons) & bit != 0 {
                world.write_message(RawGamepadEvent::Button(RawGamepadButtonChangedEvent::new(
                    self.pad,
                    button,
                    if buttons & bit != 0 { 1. } else { 0. },
                )));
            }
        }
        self.held = buttons;
    }

    pub(super) fn record(&mut self, world: &World, frame: u64) -> Result<(), String> {
        let phase = world.resource::<State<GamePhase>>().get();
        if *phase != GamePhase::Playing {
            return Ok(());
        }
        let pad = world
            .get::<Gamepad>(self.pad)
            .ok_or("P2 controller disappeared")?;
        let received = BUTTONS.iter().enumerate().fold(0u16, |mask, (i, &button)| {
            mask | ((pad.pressed(button) as u16) << i)
        });
        if received != self.held {
            return Err(format!(
                "P2 pressed {} received {received} at {frame}",
                self.held
            ));
        }
        if world.resource::<InputAssignments>().devices() != Some(self.devices()) {
            return Err(format!("Input ownership changed at frame {frame}"));
        }
        let session = world
            .get_resource::<SessionPlayers>()
            .ok_or("Missing co-op session")?;
        session.validate(world)?;
        if session.count() != 2 {
            return Err("Missing second fighter".into());
        }
        let mut players = Vec::with_capacity(2);
        for (index, &id) in session.entities().iter().enumerate() {
            let slot = PlayerSlot::new(index as u8)?;
            let fighter = world.get::<Fighter>(id).ok_or("Missing fighter")?;
            let body = world.get::<Body>(id).ok_or("Missing fighter body")?;
            let kind = world
                .get::<CharacterId>(id)
                .ok_or("Missing fighter identity")?;
            let lives = world.resource::<PlayerLives>().get(slot);
            let intent = world.resource::<PlayerIntents>().get(slot);
            players.push(json!({
                "player": index+1, "character":format!("{kind:?}"), "hp":fighter.health,
                "lives":lives.remaining, "score":lives.score, "position": body.position.to_array(),
                "move":intent.movement.to_array(), "primary":intent.primary_held,
                "attack":fighter.attack.map(|attack|attack.kind),
                "action":fighter.attack.map(|attack|format!("{:?}",attack.clip)),
            }));
        }
        let row = json!({"frame":frame, "pad":received, "players":players});
        writeln!(self.audit, "{row}").map_err(|e| e.to_string())?;
        if frame % 150 == 0 {
            self.audit.flush().map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub(super) fn finish(mut self) -> Result<(), String> {
        self.audit.flush().map_err(|e| e.to_string())
    }
}


