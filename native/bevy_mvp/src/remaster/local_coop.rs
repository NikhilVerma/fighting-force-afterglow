//! One couch session uses the same physical reader, stage transaction, actor
//! schedule, camera and checkpoint boundaries as a solo game. A device belongs
//! to a seat for this process only. Save data never contains Bevy entity IDs.
use crate::{
    actor_elevation::ActorElevation,
    campaign_state::CampaignState,
    game::{
        ActorSlot, Fighter, InputAssignments, PlayerSlot,
        player_actor::{PlayerActorBundle, PreparedPairActorPublication},
        player_session::SessionPlayers,
    },
    player_contact_grace::PlayerContactGrace,
    player_content::{
        LoadedPlayerContent, PreparedPairedPlayerContent,
        paired_attempt::{CarriedPlayerEntry, PairEntry, PreparedPairActor, PreparedPairedAttempt},
    },
    player_life::PlayerLives,
    player_motion::SecondaryPlayerMotion,
    stage_catalog::StageId,
    stage_entry::{self, StageEntry},
};
use bevy::prelude::*;
use fighting_force_pc_core::{
    pc_campaign_texture_pages::CampaignTexturePages,
    pc_player_character::PcPlayerCharacter,
    pc_player_startup::{PlayerStartCamera, StagePlayerPose},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Device {
    Keyboard,
    Pad(Entity),
}

impl Device {
    pub fn available(self, world: &World) -> bool {
        match self {
            Self::Keyboard => true,
            Self::Pad(entity) => world.get::<Gamepad>(entity).is_some(),
        }
    }
}

pub(crate) fn assign(world: &World, devices: [Device; 2]) -> Result<InputAssignments, String> {
    for (index, device) in devices.into_iter().enumerate() {
        if !device.available(world) {
            return Err(format!("Reconnect player {}’s controller", index + 1));
        }
    }
    route_devices(devices)
}

pub(crate) fn route_devices(devices: [Device; 2]) -> Result<InputAssignments, String> {
    if devices[0] == devices[1] {
        return Err("Each player needs a different controller or keyboard".into());
    }
    let mut keyboard = None;
    let mut pads = Vec::new();
    for (index, device) in devices.into_iter().enumerate() {
        let owner = PlayerSlot::new(index as u8)?;
        match device {
            Device::Keyboard => keyboard = Some(owner),
            Device::Pad(entity) => pads.push((entity, owner)),
        }
    }
    InputAssignments::paired(keyboard, pads).map_err(str::to_owned)
}

pub(crate) fn start(
    world: &mut World,
    stage: StageId,
    players: [PcPlayerCharacter; 2],
    devices: [Device; 2],
) -> Result<(), String> {
    enter(world, stage, StageEntry::FreshPair { players }, devices)
}

pub(crate) fn enter(
    world: &mut World,
    stage: StageId,
    entry: StageEntry,
    devices: [Device; 2],
) -> Result<(), String> {
    let assignments = assign(world, devices)?;
    if entry.pair()?.is_none() {
        return Err("Select a two-player entry".into());
    }
    let mut prepared = stage_entry::prepare_target_entry(world, stage, entry)?;
    prepared.assign_devices(assignments)?;
    stage_entry::accept_prepared_target(world, prepared)
}

/// PC 43FE90 keeps both displayed HP words, contact grace and world Y on an
/// area change. P1's other scalar fields are already part of CampaignState.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Carry {
    pub second_character: u8,
    pub first_displayed_health: i16,
    pub first_y_fixed: i32,
    pub second: CarriedPlayerEntry,
}

impl Carry {
    pub fn capture(world: &World) -> Result<Option<Self>, String> {
        let Some(session) = world
            .get_resource::<SessionPlayers>()
            .filter(|s| s.count() == 2)
        else {
            return Ok(None);
        };
        session.validate(world)?;
        let [first, second] = *<&[Entity; 2]>::try_from(session.entities())
            .map_err(|_| "Two-player campaign requires two fighters")?;
        let p2 = PlayerSlot::new(1)?;
        let life = world.resource::<PlayerLives>().get(p2);
        let hud = world
            .get_resource::<crate::presentation::SourceHudState>()
            .ok_or("Campaign handoff requires both HUD health values")?;
        let elevation = |entity| {
            world
                .get::<ActorElevation>(entity)
                .map(ActorElevation::source_fixed)
                .ok_or("Player elevation missing")
        };
        let second_character = world
            .get::<crate::content::CharacterId>(second)
            .and_then(|id| id.player_source_kind())
            .ok_or("P2 fighter missing")? as u8;
        let fighter = world.get::<Fighter>(second).ok_or("P2 health missing")?;
        let grace = world
            .get::<PlayerContactGrace>(second)
            .ok_or("P2 contact grace missing")?;
        Ok(Some(Self {
            second_character,
            first_displayed_health: hud.displayed_health(),
            first_y_fixed: elevation(first)?,
            second: CarriedPlayerEntry {
                displayed_health: hud
                    .displayed_health_for(p2)
                    .ok_or("P2 displayed health missing")?,
                health: i16::try_from(fighter.health).map_err(|_| "P2 health outside PC range")?,
                remaining: life.remaining,
                score: life.score,
                next_life_score: life.next_life_score,
                y_fixed: elevation(second)?,
                contact_grace: grace.remaining(),
            },
        }))
    }

    pub fn entry(
        self,
        state: CampaignState,
    ) -> Result<([PcPlayerCharacter; 2], PairEntry), String> {
        let selected = [
            state.player_character()?,
            PcPlayerCharacter::from_index(self.second_character.into())?,
        ];
        validate_characters(selected)?;
        let first = CarriedPlayerEntry {
            displayed_health: self.first_displayed_health,
            health: i16::try_from(state.health).map_err(|_| "P1 health outside PC range")?,
            remaining: state.lives,
            score: state.score,
            next_life_score: state.next_life_score,
            y_fixed: self.first_y_fixed,
            contact_grace: state.contact_grace,
        };
        if [first, self.second]
            .iter()
            .any(|row| row.remaining < 0 || row.next_life_score <= 0)
            || (first.health <= 0 && self.second.health <= 0)
        {
            return Err(
                "Two-player campaign entry needs a surviving player and valid counters".into(),
            );
        }
        Ok((selected, PairEntry::Carry([first, self.second])))
    }
}

pub(crate) fn validate_characters(players: [PcPlayerCharacter; 2]) -> Result<(), String> {
    for player in players {
        crate::player_configuration::PlayerConfiguration::from_selection(player)?;
    }
    if players[0] == players[1] {
        return Err("Choose two different fighters".into());
    }
    Ok(())
}

/// Source-backed entry is validated before the menu relinquishes the previous
/// attempt. Only the shared item pool and the two equipment rewards need to wait
/// for the fresh-stage transaction, in PC 440D40 order.
pub(crate) struct PreparedPair {
    pub pages: CampaignTexturePages,
    pub secondary: SecondaryPlayerMotion,
    pub lives: PlayerLives,
    pub spawn: ReadyPlayers,
}

#[derive(Resource)]
pub(crate) struct ReadyPlayers(pub Option<Spawn>);

pub(crate) struct Spawn {
    pub camera: PlayerStartCamera,
    pub actors: [PreparedPairActor; 2],
    pub bundles: [PlayerActorBundle; 2],
    pub prior: crate::game::PlayerPosesBeforeUpdate,
}

impl PreparedPair {
    pub fn prepare(
        source: PreparedPairedPlayerContent,
        stage: &StageId,
        entry: PairEntry,
        receipts: &crate::content_receipts::ContentReceipts,
    ) -> Result<
        (
            crate::character_visual::CharacterAssets,
            crate::content::MotionProfile,
            crate::damage::DamageRules,
            LoadedPlayerContent,
            Self,
        ),
        String,
    > {
        let pose = stage.source_start_pose()?;
        let attempt = PreparedPairedAttempt::prepare(
            source,
            StagePlayerPose {
                x_units: pose.x_units,
                z_units: pose.z_units,
                heading_index: pose.heading_index as i16,
            },
            entry,
        )?;
        let (parts, bundles) = PreparedPairActorPublication::prepare(attempt)?.into_stage_parts();
        receipts.include_snapshot(&parts.content_sources)?;
        let loaded = LoadedPlayerContent::for_pair(&parts.identity);
        let spawn = Spawn {
            camera: parts.layout.camera,
            actors: parts.actors,
            bundles,
            prior: parts.prior,
        };
        Ok((
            parts.characters,
            parts.primary,
            parts.damage,
            loaded,
            Self {
                pages: parts.pages,
                secondary: parts.secondary,
                lives: parts.lives,
                spawn: ReadyPlayers(Some(spawn)),
            },
        ))
    }
}

impl Spawn {
    pub fn publish(
        mut self,
        commands: &mut Commands,
        entitled: bool,
        executable: &[u8],
        combat: &mut crate::enemy_combat::CombatDirector,
        items: &mut crate::game::world_items::WorldItems,
    ) {
        for (actor, bundle) in self.actors.iter().zip(&mut self.bundles) {
            crate::entry_weapon_reward::apply(
                entitled,
                actor.health > 0,
                actor.position,
                executable,
                combat,
                items,
                bundle.equipment_mut(),
            )
            .expect("validated PC entry weapon table");
        }
        let [first, second] = self.bundles;
        let members = [commands.spawn(first).id(), commands.spawn(second).id()];
        commands.insert_resource(SessionPlayers::paired(members));
        commands.insert_resource(self.prior);
        let displayed = self.actors.map(|a| a.displayed_health);
        commands.queue(move |world: &mut World| {
            crate::presentation::paired_hud::initialize_entry(world, displayed);
            let details = members.map(|e| {
                (
                    world.get::<ActorSlot>(e).copied(),
                    world.get::<crate::content::CharacterId>(e).copied(),
                )
            });
            info!("Local co-op started with {details:?}");
        });
        commands.remove_resource::<ReadyPlayers>();
    }
}


