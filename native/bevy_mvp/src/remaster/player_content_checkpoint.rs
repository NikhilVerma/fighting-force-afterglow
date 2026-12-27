//! Disk identity only. Effective bytes are reloaded by the configured source.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SavedPlayerContent {
    version: u32,
    stage: String,
    player: u8,
    revision: [u8; 32],
}
impl LoadedPlayerContent {
    pub(crate) fn checkpoint_descriptor(&self) -> SavedPlayerContent {
        SavedPlayerContent {
            version: 1,
            stage: self.stage.as_str().to_owned(),
            player: self.player.index() as u8,
            revision: self.revision.0,
        }
    }
}
impl PlayerContentSource {
    /// Prepare before mutating the live World. The returned identity is generated
    /// from the effective current bytes, never trusted directly from disk.
    pub(crate) fn prepare_checkpoint_descriptor(
        &self,
        saved: &SavedPlayerContent,
        metadata: ActionMetadata,
        legacy_menu: bool,
    ) -> Result<PreparedPlayerContent, String> {
        if saved.version != 1 {
            return Err(format!("unsupported player content descriptor {}", saved.version));
        }
        let stage = StageId::parse(&saved.stage)?;
        let player = PcPlayerCharacter::from_index(usize::from(saved.player))?;
        PlayerConfiguration::from_selection(player)?;
        let receipt = ContentReceipts::default();
        let prepared = self.prepare_recording(
            &stage, player, MetadataLoad::Snapshot(metadata), &ContentReceipts::default(), &receipt,
        )?;
        let mut expected = prepared.identity().checkpoint_descriptor();
        // The stage selected the only acceptable bit for this solo bank.
        if legacy_menu {
            expected.revision = Self::player_revision(&stage, player, false, &prepared.characters, &receipt)?.0;
        }
        if expected != *saved {
            return Err("saved player content source bytes changed; current world retained".into());
        }
        Ok(prepared)
    }
}


