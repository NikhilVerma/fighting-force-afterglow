//! Portable complete stage-entry recipe, not live mutable gameplay state.
use super::*;
use serde::{Deserialize, Serialize};
use crate::content_receipts::CheckpointSource;
use crate::character_visual::action_metadata::ActionMetadata;

fn required_option<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where D: serde::Deserializer<'de>, T: Deserialize<'de> {
    Option::<T>::deserialize(d)
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SavedStageEntry {
    version: u32,
    stage: String,
    recipe: SavedRecipe,
    revision: [u8; 32],
    presentation_revision: [u8; 32],
    presentation_sources: Vec<CheckpointSource>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum SavedRecipe {
    Fresh { player: u8 },
    FreshPair { players: [u8;2] },
    Recorded { state: SavedCampaignState },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SavedCampaignState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cooperative: Option<crate::local_coop::Carry>,
    selected_player: u8,
    #[serde(default, skip_serializing_if = "crate::campaign_state::difficulty_is_normal")]
    difficulty: crate::damage::Difficulty,
    #[serde(default, skip_serializing_if = "crate::campaign_state::no_entry_weapon_reward")]
    entry_weapon_reward: bool,
    health: i32,
    bonus_tokens: i16,
    #[serde(default,skip_serializing_if="crate::campaign_state::zero_contact_grace")]
    contact_grace:u16,
    lives: i32,
    score: i32,
    next_life_score: i32,
    name_cursors: [u32; 2],
    route: u8,
    #[serde(deserialize_with = "required_option")]
    source_rng: Option<u32>,
    #[serde(deserialize_with = "required_option")]
    subway: Option<SavedSubwayCarry>,
    #[serde(deserialize_with = "required_option")]
    action_metadata: Option<ActionMetadata>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedSubwayCarry {
    countdown: i32,
    acceleration: [i16; 2],
    selected_side: i8,
    #[serde(deserialize_with = "required_option")]
    map_slot_two: Option<u32>,
}
impl SavedCampaignState {
    pub(crate) fn from_runtime(state: CampaignState) -> Result<Self, String> {
        Ok(Self {
            cooperative:state.cooperative,
            entry_weapon_reward: state.entry_weapon_reward,
            selected_player: state.selected_player, difficulty: state.difficulty, health: state.health,
            contact_grace:state.contact_grace,bonus_tokens: state.bonus_tokens, lives: state.lives,
            score: state.score, next_life_score: state.next_life_score,
            name_cursors: [
                u32::try_from(state.name_cursors[0]).map_err(|_| "first name cursor exceeds disk field")?,
                u32::try_from(state.name_cursors[1]).map_err(|_| "second name cursor exceeds disk field")?,
            ],
            route: state.route, source_rng: state.source_rng,
            subway: state.subway.map(|carry| -> Result<_, String> { Ok(SavedSubwayCarry {
                countdown: carry.countdown, acceleration: carry.acceleration,
                selected_side: carry.selected_side,
                map_slot_two: carry.map_slot_two.map(u32::try_from).transpose()
                    .map_err(|_| "retained subway map slot exceeds disk field")?,
            }) }).transpose()?,
            action_metadata: state.action_metadata,
        })
    }
    pub(crate) fn to_runtime(&self) -> Result<CampaignState, String> {
        let state = CampaignState { cooperative:self.cooperative,contact_grace:self.contact_grace,
        entry_weapon_reward: self.entry_weapon_reward,
            selected_player: self.selected_player, difficulty: self.difficulty, health: self.health,
            bonus_tokens: self.bonus_tokens, lives: self.lives,
            score: self.score, next_life_score: self.next_life_score,
            name_cursors: [
                usize::try_from(self.name_cursors[0]).map_err(|_| "first name cursor exceeds host index")?,
                usize::try_from(self.name_cursors[1]).map_err(|_| "second name cursor exceeds host index")?,
            ],
            route: self.route, source_rng: self.source_rng,
            subway: self.subway.as_ref().map(|carry| -> Result<_, String> { Ok(crate::stage41_host::SubwayCarry {
                countdown: carry.countdown, acceleration: carry.acceleration,
                selected_side: carry.selected_side,
                map_slot_two: carry.map_slot_two.map(usize::try_from).transpose()
                    .map_err(|_| "retained subway map slot exceeds host index")?,
            }) }).transpose()?,
            action_metadata: self.action_metadata,
        };
        //Use the existing baseline factory for semantic validation. In particular,
        //do NOT impose CampaignState::to_env's stronger paired RNG/subway rule:
        //prepare_complete already accepts independently optional recipe inputs.
        state.player_character()?;
        Ok(state)
    }
}
impl SavedRecipe {
    fn from_runtime(entry: StageEntry) -> Result<Self, String> {
        Ok(match entry {
            StageEntry::Fresh { player } => Self::Fresh { player: player.index() as u8 },
            StageEntry::FreshPair { players } => Self::FreshPair { players: players.map(|p|p.index() as u8) },
            StageEntry::Recorded { state } => Self::Recorded { state: SavedCampaignState::from_runtime(state)? },
        })
    }
    fn to_runtime(&self) -> Result<StageEntry, String> {
        let entry = match self {
            Self::Fresh { player } => StageEntry::Fresh {
                player: PcPlayerCharacter::from_index(usize::from(*player))?,
            },
            Self::FreshPair { players } => StageEntry::FreshPair {
                players: [PcPlayerCharacter::from_index(players[0].into())?, PcPlayerCharacter::from_index(players[1].into())?],
            },
            Self::Recorded { state } => StageEntry::Recorded { state: state.to_runtime()? },
        };
        entry.player()?;
        entry.pair()?;
        Ok(entry)
    }
}
impl LoadedStageEntry {
    pub(crate) fn checkpoint_descriptor(&self) -> Result<SavedStageEntry, String> {
        Ok(SavedStageEntry {
            version: 1, stage: self.stage.as_str().to_owned(),
            recipe: SavedRecipe::from_runtime(self.recipe)?,
            revision: self.revision, presentation_revision: self.presentation_revision,
            presentation_sources: self.presentation_sources.checkpoint_sources()?,
        })
    }
}
impl StageEntrySource {
    ///Read the current effective content through the existing source/override
    ///configuration, compare ALL saved identities and receipts before publication.
    ///No saved path, receipt or GPU handle is installed as trusted runtime state.
    pub(crate) fn prepare_checkpoint_descriptor(
        &self, saved: &SavedStageEntry,
        allow_legacy_menu: bool,
    ) -> Result<(PreparedStageLoad, bool), String> {
        if saved.version != 1 {
            return Err(format!("unsupported stage content descriptor {}", saved.version));
        }
        let stage = StageId::parse(&saved.stage)?;
        let recipe = saved.recipe.to_runtime()?;
        let receipts = ContentReceipts::default();
        let prepared = self.prepare_complete_with_receipts(
            &stage, recipe, false, false, &receipts,
        )?;
        let mut expected = prepared.loaded.checkpoint_descriptor()?;
        if expected == *saved {
            return Ok((prepared, false));
        }
        // Old menus packed the same assets but hashed the startup filter choice.
        // Only the comparison copy may carry that bit, never the accepted load.
        if allow_legacy_menu && self.switchable_scenery && self.player_source.modern_atlases()
            && expected.revision != saved.revision
        {
            expected.revision = Self::stage_revision(&stage, recipe, false, &prepared.runtime, &receipts)?;
        }
        if expected != *saved {
            return Err("saved stage source identity or receipts changed; current world retained".into());
        }
        Ok((prepared, true))
    }
}


///CPU domain preparation only: no device, asset-store or live-world mutation.
impl PreparedStageLoad {
    pub(crate) fn into_checkpoint_domain(self) -> Result<(bevy::prelude::World, PreparedStageAssets),String> {
        let Self{runtime,assets,loaded}=self;
        let mut world=bevy::prelude::World::new();
        super::install::replace_baseline(&mut world,runtime,loaded)?;
        Ok((world,assets))
    }
}

impl SavedStageEntry{pub(crate) fn stage_name(&self)->&str{&self.stage}}
