//!Menu-selected player data, derived from existing verified PC initializers.
//!This is an immutable value derived from SelectedPlayer, not another choice
//!resource. Current health stays owned by Fighter/campaign entry state.
use crate::{content::CharacterId, damage::FighterStats};
use fighting_force_pc_core::{
    pc_menu_actor_init as source, pc_player_character::PcPlayerCharacter,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PlayerEntryHealth {
    FreshGame,
    Preserve(i16),
}
impl PlayerEntryHealth {
    pub(crate) fn carried(value: i32) -> Result<Self, String> {
        Ok(Self::Preserve(i16::try_from(value).map_err(
            |_| "carried player health exceeds the source signed short",
        )?))
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PlayerConfiguration {
    selected: PcPlayerCharacter,
    character: CharacterId,
    stats: FighterStats,
    fresh_health: i16,
    maximum_health: i16,
}
impl PlayerConfiguration {
    pub(crate) fn from_selection(selected: PcPlayerCharacter) -> Result<Self, String> {
        if selected == PcPlayerCharacter::Hawk2 {
            return Err("Hawk2 has no joined native player configuration".into());
        }
        let kind = u16::try_from(selected.index())
            .map_err(|_| "player selection exceeds actor identity")?;
        let character = CharacterId::from_pc_actor_type(kind)
            .ok_or("selected player has no native character identity")?;
        let stats = FighterStats {
            attack: *source::STARTING_STAT_A
                .get(selected.index())
                .ok_or("selected player attack profile absent")?,
            defense: *source::STARTING_STAT_B
                .get(selected.index())
                .ok_or("selected player defense profile absent")?,
        };
        // Immutable source configuration uses named verified constants; it does
        // not allocate legacy actor memory to discover two known health values.
        Ok(Self {
            selected,
            character,
            stats,
            fresh_health: fighting_force_pc_core::pc_player_life::PC_NEW_GAME_HEALTH as i16,
            maximum_health: fighting_force_pc_core::pc_player_life::PC_NEW_GAME_MAX_HEALTH as i16,
        })
    }
    pub(crate) fn selection(self) -> PcPlayerCharacter {
        self.selected
    }
    pub(crate) fn character(self) -> CharacterId {
        self.character
    }
    pub(crate) fn actor_kind(self) -> i16 {
        self.selected.index() as i16
    }
    pub(crate) fn stats(self) -> FighterStats {
        self.stats
    }
    pub(crate) fn maximum_health(self) -> i32 {
        i32::from(self.maximum_health)
    }
    pub(crate) fn entry_health(self, origin: PlayerEntryHealth) -> i32 {
        match origin {
            PlayerEntryHealth::FreshGame => i32::from(self.fresh_health),
            PlayerEntryHealth::Preserve(health) => i32::from(health),
        }
    }
}

