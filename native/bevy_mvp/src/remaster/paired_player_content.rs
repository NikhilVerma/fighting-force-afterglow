use super::*;
use crate::{character_visual::PairedCharacterContentError, content_receipts::ReceiptSnapshot};
use fighting_force_pc_core::pc_campaign_texture_pages::CampaignTexturePages;

/// Identity of the detached source-atlas recipe and its observed dependencies.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PairedPlayerContentIdentity {
    stage: StageId,
    selected: [PcPlayerCharacter; 2],
    resident_kind_mask: u8,
    revision: ContentRevision,
}

impl PairedPlayerContentIdentity {
    pub(crate) fn stage(&self) -> &StageId {
        &self.stage
    }

    pub(crate) fn selected(&self) -> [PcPlayerCharacter; 2] {
        self.selected
    }

    pub(crate) fn resident_kind_mask(&self) -> u8 {
        self.resident_kind_mask
    }

    pub(crate) fn revision(&self) -> ContentRevision {
        self.revision
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum PairedPlayerContentError {
    InvalidSelection {
        player: PcPlayerCharacter,
        reason: String,
    },
    DuplicateSelection,
    MissingResidentKind(PcPlayerCharacter),
    Character(PairedCharacterContentError),
    Source(String),
}

pub(crate) struct PreparedPairedPlayerContent {
    pub(crate) characters: CharacterAssets,
    pub(crate) motions: [MotionProfile; 2],
    pub(crate) damage: DamageRules,
    pub(crate) identity: PairedPlayerContentIdentity,
    pub(crate) pages: CampaignTexturePages,
    pub(crate) page_sources: ReceiptSnapshot,
    pub(crate) content_sources: ReceiptSnapshot,
}

impl PlayerContentSource {
    /// Prepare two ordered ADT banks and one resident PDT context. The caller
    /// supplies the retained source-kind inputs separately from active choices.
    pub(crate) fn prepare_paired(
        &self,
        stage: &StageId,
        selected: [PcPlayerCharacter; 2],
        retained_kinds: [Option<PcPlayerCharacter>; 2],
        metadata: ActionMetadata,
    ) -> Result<PreparedPairedPlayerContent, PairedPlayerContentError> {
        use PairedPlayerContentError as Error;

        if selected[0] == selected[1] {
            return Err(Error::DuplicateSelection);
        }
        for player in selected {
            PlayerConfiguration::from_selection(player)
                .map_err(|reason| Error::InvalidSelection { player, reason })?;
            if !retained_kinds.contains(&Some(player)) {
                return Err(Error::MissingResidentKind(player));
            }
        }
        CharacterAssets::validate_paired_stage(stage)
            .map_err(Error::Character)?;

        let page_receipt = ContentReceipts::default();
        let page_repository = AssetRepository::new(&self.root, self.mods.clone())
            .with_read_observer(page_receipt.observer());
        let pages = CampaignTexturePages::load_for_player_kinds(
            &page_repository,
            stage.as_str(),
            retained_kinds,
        )
        .map_err(Error::Source)?;
        let page_sources = page_receipt.snapshot().map_err(Error::Source)?;

        let receipt = ContentReceipts::default();
        receipt
            .include_snapshot(&page_sources)
            .map_err(Error::Source)?;
        let repository = AssetRepository::new(&self.root, self.mods.clone())
            .with_read_observer(receipt.observer());
        let characters = CharacterAssets::from_paired_stage(
            &repository,
            &self.root,
            stage,
            selected,
            &pages,
            self.pack_outfits,
            metadata,
        )
        .map_err(Error::Character)?;
        let load_motion = |player| {
            MotionProfile::from_stage_for_player(
                &repository,
                stage,
                characters.executable(),
                player,
            )
            .map_err(Error::Source)
        };
        let motions = [load_motion(selected[0])?, load_motion(selected[1])?];
        let damage = DamageRules::from_character_assets(&characters).map_err(Error::Source)?;

        // Numeric PDT groups depend on membership, independent of slot order.
        let resident_kind_mask = retained_kinds
            .into_iter()
            .flatten()
            .fold(0u8, |mask, player| mask | (1 << player.index()));
        let mut hash = blake3::Hasher::new();
        field(&mut hash, b"fighting-force-paired-player-content-v1");
        field(&mut hash, stage.as_str().as_bytes());
        field(&mut hash, &selected.map(|player| player.index() as u8));
        field(&mut hash, &[resident_kind_mask]);
        field(&mut hash, if self.pack_outfits {
            b"repacked-actor-atlas-v1"
        } else {
            b"source-rgb555-actor-atlas-v1"
        });
        field(&mut hash, characters.executable());
        receipt.append_to(&mut hash).map_err(Error::Source)?;
        let identity = PairedPlayerContentIdentity {
            stage: stage.clone(),
            selected,
            resident_kind_mask,
            revision: ContentRevision(*hash.finalize().as_bytes()),
        };
        let content_sources = receipt.snapshot().map_err(Error::Source)?;
        Ok(PreparedPairedPlayerContent {
            characters,
            motions,
            damage,
            identity,
            pages,
            page_sources,
            content_sources,
        })
    }
}


