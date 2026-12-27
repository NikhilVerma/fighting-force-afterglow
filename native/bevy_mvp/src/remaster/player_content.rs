//!CPU player-content transaction. Stage/world owners and GPU caches remain separate.
use crate::content_receipts::{ContentReceipts, field};
use crate::{
    character_visual::{CharacterAssets, action_metadata::ActionMetadata},
    content::{MotionProfile, SelectedPlayer},
    damage::DamageRules,
    player_configuration::PlayerConfiguration,
    stage_catalog::StageId,
};
use bevy::prelude::*;
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository, pc_player_character::PcPlayerCharacter,
};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ContentRevision(pub [u8; 32]);
#[derive(Resource, Clone, Debug, Eq, PartialEq)]
pub(crate) struct LoadedPlayerContent {
    stage: StageId,
    player: PcPlayerCharacter,
    revision: ContentRevision,
}
impl LoadedPlayerContent {
    pub(crate) fn for_pair(pair: &PairedPlayerContentIdentity) -> Self {
        Self { stage: pair.stage().clone(), player: pair.selected()[0], revision: pair.revision() }
    }
    pub(crate) fn stage(&self) -> &StageId {
        &self.stage
    }
    pub(crate) fn player(&self) -> PcPlayerCharacter {
        self.player
    }
    pub(crate) fn revision(&self) -> ContentRevision {
        self.revision
    }
}
#[derive(Resource, Clone, Debug)]
pub(crate) struct PlayerContentSource {
    root: PathBuf,
    mods: Vec<PathBuf>,
    modern_atlases: bool,
    pack_outfits: bool,
}
#[derive(Clone, Copy)]
pub(crate) enum MetadataLoad {
    StageEntry(ActionMetadata),
    Snapshot(ActionMetadata),
}
pub(crate) struct PreparedPlayerContent {
    characters: CharacterAssets,
    motion: MotionProfile,
    damage: DamageRules,
    loaded: LoadedPlayerContent,
}
impl PreparedPlayerContent {
    pub(crate) fn characters(&self) -> &CharacterAssets {
        &self.characters
    }
    pub(crate) fn identity(&self) -> &LoadedPlayerContent {
        &self.loaded
    }
    pub(crate) fn into_parts(
        self,
    ) -> (
        CharacterAssets,
        MotionProfile,
        DamageRules,
        LoadedPlayerContent,
    ) {
        (self.characters, self.motion, self.damage, self.loaded)
    }
    pub(crate) fn install(self, world: &mut World) {
        let (characters, motion, mut damage, loaded) = self.into_parts();
        if let Some(active) = world.get_resource::<DamageRules>() {
            damage.set_difficulty(active.difficulty());
        }
        world.remove_resource::<crate::player_motion::SecondaryPlayerMotion>();
        world.insert_resource(SelectedPlayer(loaded.player));
        world.insert_resource(characters);
        world.insert_resource(motion);
        world.insert_resource(damage);
        world.insert_resource(loaded);
    }
}
impl PlayerContentSource {
    pub(crate) fn new(root: PathBuf, mods: Vec<PathBuf>, modern_atlases: bool) -> Self {
        Self {
            root,
            mods,
            modern_atlases,
            pack_outfits: modern_atlases,
        }
    }
    pub(crate) fn enable_wardrobe(&mut self) {
        self.pack_outfits = true;
    }

    pub(crate) fn modern_atlases(&self) -> bool {
        self.modern_atlases
    }
    pub(crate) fn prepare(
        &self,
        stage: &StageId,
        player: PcPlayerCharacter,
        metadata: MetadataLoad,
    ) -> Result<PreparedPlayerContent, String> {
        self.prepare_with_receipts(stage, player, metadata, &ContentReceipts::default())
    }
    pub(crate) fn prepare_with_receipts(
        &self,
        stage: &StageId,
        player: PcPlayerCharacter,
        metadata: MetadataLoad,
        outer_receipt: &ContentReceipts,
    ) -> Result<PreparedPlayerContent, String> {
        self.prepare_recording(stage, player, metadata, outer_receipt, &ContentReceipts::default())
    }
    fn prepare_recording(
        &self, stage: &StageId, player: PcPlayerCharacter, metadata: MetadataLoad,
        outer_receipt: &ContentReceipts, receipt: &ContentReceipts,
    ) -> Result<PreparedPlayerContent, String> {
        //Reject unsupported identity BEFORE loading or changing any world state.
        PlayerConfiguration::from_selection(player)?;
        // Player revision includes only this factory's reads, as before.
        // Also forward each read to the enclosing stage transaction receipt.
        let player_observer = receipt.observer();
        let stage_observer = outer_receipt.observer();
        let observer: std::sync::Arc<
            fighting_force_pc_core::pc_asset_repository::AssetReadObserver,
        > = std::sync::Arc::new(move |archive, record, bytes, declared| {
            player_observer(archive, record, bytes, declared)?;
            stage_observer(archive, record, bytes, declared)
        });
        let repository =
            AssetRepository::new(&self.root, self.mods.clone()).with_read_observer(observer);
        let initial = match metadata {
            MetadataLoad::StageEntry(m) | MetadataLoad::Snapshot(m) => m,
        };
        let mut characters = CharacterAssets::from_stage_for_player_with_metadata(
            &repository,
            &self.root,
            stage,
            player,
            initial,
        )?;
        let motion = MotionProfile::from_stage_for_player(
            &repository,
            stage,
            characters.executable(),
            player,
        )?;
        if self.pack_outfits {
            characters = characters.with_modern_atlases()?;
        }
        //Checkpoint words are FINAL state, not merely input to a fresh431AD0 overlay.
        if let MetadataLoad::Snapshot(exact) = metadata {
            characters.restore_action_metadata(exact);
        }
        let damage = DamageRules::from_character_assets(&characters)?;
        let loaded = LoadedPlayerContent {
            stage: stage.clone(),
            player,
            revision: Self::player_revision(stage, player, self.modern_atlases, &characters, receipt)?,
        };
        Ok(PreparedPlayerContent {
            characters,
            motion,
            damage,
            loaded,
        })
    }
    fn player_revision(
        stage: &StageId, player: PcPlayerCharacter, modern: bool, characters: &CharacterAssets,
        receipt: &ContentReceipts,
    ) -> Result<ContentRevision, String> {
        let mut hash = blake3::Hasher::new();
        field(&mut hash, b"fighting-force-player-content-v1");
        field(&mut hash, stage.as_str().as_bytes());
        field(
            &mut hash,
            &[player.index() as u8, modern as u8],
        );
        field(&mut hash, characters.executable());
        receipt.append_to(&mut hash)?;
        Ok(ContentRevision(*hash.finalize().as_bytes()))
    }
    pub(crate) fn prepare_snapshot(
        &self,
        saved: &LoadedPlayerContent,
        metadata: ActionMetadata,
    ) -> Result<PreparedPlayerContent, String> {
        let prepared = self.prepare(
            saved.stage(),
            saved.player(),
            MetadataLoad::Snapshot(metadata),
        )?;
        if prepared.identity().revision() != saved.revision() {
            return Err("saved player content source bytes changed; current world retained".into());
        }
        Ok(prepared)
    }
}


#[path = "player_content_checkpoint.rs"]
mod checkpoint;
pub(crate) use checkpoint::SavedPlayerContent;

#[path = "paired_player_content.rs"]
mod paired;
pub(crate) use paired::{PairedPlayerContentError, PairedPlayerContentIdentity, PreparedPairedPlayerContent};

#[path="paired_attempt.rs"]
pub(crate) mod paired_attempt;
