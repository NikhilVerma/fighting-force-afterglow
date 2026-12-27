//! Borrow selected player motion without copying banks or replacing resources.
use bevy::prelude::Resource;
use crate::{
    content::{CharacterId, MotionProfile},
    game::{ActorSlot, PlayerSlot},
    player_configuration::PlayerConfiguration,
    player_content::PairedPlayerContentIdentity,
    stage_catalog::StageId,
};
use fighting_force_pc_core::pc_player_character::PcPlayerCharacter;

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum PlayerMotionError {
    ActorOwnerMismatch,
    UnsupportedCharacter,
    UnsupportedSelection,
    DuplicateSelection,
    MissingSecondary,
    StageMismatch,
    PrimaryMismatch,
    SecondaryMismatch,
    CharacterMismatch,
}

#[derive(Resource)]
pub(crate) struct SecondaryPlayerMotion {
    stage: StageId,
    selected: [PcPlayerCharacter; 2],
    secondary: MotionProfile,
}

impl SecondaryPlayerMotion {
    ///Stage identity admitted by the detached paired content factory.
    ///Callers still validate actual actors/characters through motion_for_player.
    pub(crate) fn prepared_stage(&self)->&StageId{&self.stage}

    pub(crate) fn from_prepared_pair(
        identity: &PairedPlayerContentIdentity,
        primary: &MotionProfile,
        secondary: MotionProfile,
    ) -> Result<Self, PlayerMotionError> {
        let selected = identity.selected();
        if selected[0] == selected[1] {
            return Err(PlayerMotionError::DuplicateSelection);
        }
        for player in selected {
            PlayerConfiguration::from_selection(player)
                .map_err(|_| PlayerMotionError::UnsupportedSelection)?;
        }
        if primary.player_character() != selected[0] {
            return Err(PlayerMotionError::PrimaryMismatch);
        }
        if secondary.player_character() != selected[1] {
            return Err(PlayerMotionError::SecondaryMismatch);
        }
        Ok(Self { stage: identity.stage().clone(), selected, secondary })
    }
}

pub(crate) fn motion_for_player<'a>(
    primary: &'a MotionProfile,
    secondary: Option<&'a SecondaryPlayerMotion>,
    stage: &StageId,
    owner: PlayerSlot,
    actor: ActorSlot,
    character: CharacterId,
) -> Result<&'a MotionProfile, PlayerMotionError> {
    if usize::from(actor.0) != owner.index() {
        return Err(PlayerMotionError::ActorOwnerMismatch);
    }
    if character.player_source_kind().is_none() {
        return Err(PlayerMotionError::UnsupportedCharacter);
    }
    let primary_configuration = PlayerConfiguration::from_selection(primary.player_character())
        .map_err(|_| PlayerMotionError::UnsupportedSelection)?;
    let Some(secondary) = secondary else {
        if owner.index() != 0 {
            return Err(PlayerMotionError::MissingSecondary);
        }
        if character != primary_configuration.character() {
            return Err(PlayerMotionError::CharacterMismatch);
        }
        return Ok(primary);
    };
    if &secondary.stage != stage {
        return Err(PlayerMotionError::StageMismatch);
    }
    if secondary.selected[0] == secondary.selected[1] {
        return Err(PlayerMotionError::DuplicateSelection);
    }
    if primary.player_character() != secondary.selected[0] {
        return Err(PlayerMotionError::PrimaryMismatch);
    }
    if secondary.secondary.player_character() != secondary.selected[1] {
        return Err(PlayerMotionError::SecondaryMismatch);
    }
    let selected = PlayerConfiguration::from_selection(secondary.selected[owner.index()])
        .map_err(|_| PlayerMotionError::UnsupportedSelection)?;
    // Validate both selections even when resolving the primary slot.
    PlayerConfiguration::from_selection(secondary.selected[1])
        .map_err(|_| PlayerMotionError::UnsupportedSelection)?;
    if selected.character() != character {
        return Err(PlayerMotionError::CharacterMismatch);
    }
    Ok(if owner.index() == 0 { primary } else { &secondary.secondary })
}


