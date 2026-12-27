//! The second seat shares the stage, actor table and run-terminal service with
//! the first. Its controller history, prior pose, HUD and lives are independent.
//! Device entity IDs belong to this machine's current session and never go to disk.
use super::*;
use crate::game::{InputAssignments, PlayerTargetSelections, player_session::SessionPlayers};
use crate::player_life::PartnerLifeCheckpoint;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Partner {
    life: PartnerLifeCheckpoint,
    intent: PlayerIntent,
    modern_input: ModernInputMemory,
    target_selection: TargetSelection,
    displayed_health: i16,
    pose: PlayerPoseBeforeUpdate,
}

pub(super) fn devices(world: &World) -> Result<InputAssignments, String> {
    world
        .get_resource::<InputAssignments>()
        .filter(|a| a.devices().is_some())
        .cloned()
        .ok_or_else(|| {
            "Open Local co-op and assign both devices before loading a co-op snapshot".to_owned()
        })
}

impl Partner {
    pub(super) fn capture(world: &World) -> Result<Option<Self>, String> {
        let session = world.get_resource::<SessionPlayers>();
        let paired = session.is_some_and(|s| s.count() == 2);
        let secondary = world.contains_resource::<crate::player_motion::SecondaryPlayerMotion>();
        let selection = world
            .get_resource::<crate::stage_entry::LoadedStageEntry>()
            .map(|s| s.recipe().pair())
            .transpose()?
            .flatten();
        if !paired {
            if secondary || selection.is_some() {
                return Err("two-player motion content requires a paired session roster".into());
            }
            if let Some(session) = session {
                session.validate(world)?;
            }
            return Ok(None);
        }
        let session = session.unwrap();
        let (characters, _) =
            selection.ok_or("paired session roster requires a two-player stage recipe")?;
        session.validate(world)?;
        if !secondary {
            return Err("paired session roster requires two-player motion content".into());
        }
        for (actor, selected) in session.entities().iter().copied().zip(characters) {
            let character =
                crate::player_configuration::PlayerConfiguration::from_selection(selected)?
                    .character();
            if world.get::<CharacterId>(actor) != Some(&character) {
                return Err("paired session roster disagrees with the selected characters".into());
            }
        }
        devices(world)?;
        let p2 = PlayerSlot::new(1)?;
        Ok(Some(Self {
            life: PartnerLifeCheckpoint::capture(world.resource::<PlayerLives>().get(p2)),
            intent: *world.resource::<PlayerIntents>().get(p2),
            modern_input: *world.resource::<PlayerModernInputMemories>().get(p2),
            target_selection: *world.resource::<PlayerTargetSelections>().get(p2),
            displayed_health: world
                .resource::<SourceHudState>()
                .displayed_health_for(p2)
                .ok_or("paired checkpoint requires player two's displayed health")?,
            pose: *world.resource::<PlayerPosesBeforeUpdate>().get(p2),
        }))
    }

    pub(super) fn install(&self, world: &mut World, first_displayed: i16) {
        let p2 = PlayerSlot::new(1).unwrap();
        self.life
            .restore(world.resource_mut::<PlayerLives>().get_mut(p2));
        *world.resource_mut::<PlayerIntents>().get_mut(p2) = self.intent;
        *world
            .resource_mut::<PlayerModernInputMemories>()
            .get_mut(p2) = self.modern_input;
        *world.resource_mut::<PlayerTargetSelections>().get_mut(p2) = self.target_selection;
        *world.resource_mut::<PlayerPosesBeforeUpdate>().get_mut(p2) = self.pose;
        crate::presentation::paired_hud::initialize_entry(
            world,
            [first_displayed, self.displayed_health],
        );
        // Snapshot actors already own their start/reward state. Never spawn a fresh pair on restore.
        world.remove_resource::<crate::local_coop::ReadyPlayers>();
    }
}

impl GameSnapshot {
    pub(super) fn roster(&self, remap: impl Fn(Entity) -> Entity) -> SessionPlayers {
        let seat = |slot| {
            remap(
                self.actors
                    .iter()
                    .find(|a| a.player.is_some() && a.slot == ActorSlot(slot))
                    .expect("player slots admitted during checkpoint validation")
                    .original,
            )
        };
        if self.partner.is_some() {
            SessionPlayers::paired([seat(0), seat(1)])
        } else {
            SessionPlayers::solo(seat(0))
        }
    }
}

/// Slot identity is checked independently of the entity iteration order.
pub(super) fn validate_players(
    entry: Option<&crate::stage_entry::LoadedStageEntry>,
    paired: bool,
    players: impl Iterator<Item = (ActorSlot, CharacterId)>,
) -> Result<(), String> {
    let selection = entry.map(|e| e.recipe().pair()).transpose()?.flatten();
    if paired != selection.is_some() {
        return Err("co-op checkpoint and stage recipe disagree on player count".into());
    }
    let mut seats = [false; 2];
    for (slot, character) in players {
        let index = PlayerSlot::new(slot.0)?.index();
        if std::mem::replace(&mut seats[index], true) {
            return Err("checkpoint contains duplicate player seats".into());
        }
        if let Some((fighters, _)) = &selection {
            let expected =
                crate::player_configuration::PlayerConfiguration::from_selection(fighters[index])?
                    .character();
            if character != expected {
                return Err("co-op checkpoint fighter differs from its stage recipe".into());
            }
        }
    }
    if seats != [true, paired] {
        return Err("checkpoint player seats differ from its roster".into());
    }
    Ok(())
}
