//! Candidate PC stage-wide PDT allocation order from 004292b0.
//! Enumerate original resources in group order, then substitute selected
//! player groups before appending descriptors and pages.

use crate::{
    pc_asset_repository::AssetRepository, pc_character_texture_pages::TexturePages,
    pc_player_character::PcPlayerCharacter,
};

type StageTextures = (&'static str, usize, Vec<(u8, &'static str)>);



#[cfg(feature = "owner-data")]
fn stage_textures(repository: &AssetRepository, stage: &str) -> Result<StageTextures, String> {
    let catalog = crate::pc_local_catalog::get()?;
    let (stage, entry) = catalog.stage(stage)?;
    // Keep the base allocation stable when mods replace a WAD or a single
    // record. Overrides supply bytes in the regular read_record path below.
    let records = repository.installed_record_names(&format!("STAGE{stage}.WAD"))?;
    let groups = catalog.resources.textures.iter()
        .filter(|&(&group, &name)| !(37..=40).contains(&group) && records.contains(name))
        .map(|(&group, &name)| (group, name))
        .collect();
    Ok((stage, entry.slot, groups))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TextureGroupBase {
    pub group: u8,
    pub pdt_record: &'static str,
    /// Descriptor index within the shared PDT table, before the terrain's
    /// fixed 256 descriptors are prefixed by the source renderer.
    pub descriptor_base: usize,
}

pub struct CampaignTexturePages {
    pub stage: &'static str,
    pub groups: Vec<TextureGroupBase>,
    pub pages: TexturePages,
}

impl CampaignTexturePages {
    pub fn load(repository: &AssetRepository, stage: &str) -> Result<Self, String> {
        Self::load_for_player_kinds(repository, stage, [Some(PcPlayerCharacter::Hawk), None])
    }

    /// Pack campaign preload mode 0 groups selected by the two retained
    /// actor kind fields read by 004292B0. None means that the field contributes
    /// no retained player texture group. Player count and actor-slot order do
    /// not control PDT residency or order.
    pub fn load_for_player_kinds(
        repository: &AssetRepository,
        stage: &str,
        player_kinds: [Option<PcPlayerCharacter>; 2],
    ) -> Result<Self, String> {
        let (stage, stage_index, mut records) = stage_textures(repository, stage)?;
        let hawk_group = PcPlayerCharacter::Hawk.resources().texture_group;
        let player_entry = records.iter().position(|(group, _)| *group == hawk_group)
            .ok_or_else(|| format!("stage {stage} lacks its baseline player texture group"))?;
        // The inventory is numeric. Replace its Hawk-only entry with the
        // resident groups in that same order, including duplicates only once.
        let selected = PcPlayerCharacter::ALL.into_iter()
            .filter(|player| player_kinds.contains(&Some(*player)))
            .map(|player| {
                let resource = player.resources();
                (resource.texture_group, resource.pdt_name)
            });
        records.splice(player_entry..=player_entry, selected);

        let archive = format!("STAGE{stage}.WAD");
        let mut pages = TexturePages::default();
        let mut groups = Vec::with_capacity(records.len());
        for (group, pdt_record) in records {
            let record = repository.read_record(&archive, pdt_record)?;
            let descriptor_base = pages
                .append_normal_group_for_stage(
                    &record.region[..record.declared_len],
                    &[0; 128],
                    false,
                    group,
                    stage_index as i32,
                )
                .map_err(|error| format!("stage {stage} group {group} {pdt_record}: {error}"))?;
            groups.push(TextureGroupBase {
                group,
                pdt_record,
                descriptor_base,
            });
        }
        Ok(Self {
            stage,
            groups,
            pages,
        })
    }

    pub fn group(&self, group: u8) -> Option<TextureGroupBase> {
        self.groups
            .iter()
            .copied()
            .find(|entry| entry.group == group)
    }

    /// Resolve ACH-local texture ordinals against the shared stage allocation.
    /// Keeping preceding groups matters when a PDT descriptor aliases their pixels.
    pub fn character_atlas(
        &self, group: u8, records: usize,
    ) -> Result<crate::pc_assets::CharacterTextureAtlas, String> {
        let base = self.group(group)
            .ok_or_else(|| format!("stage {} has no character group {group}", self.stage))?
            .descriptor_base;
        let end = records.checked_mul(2).and_then(|n| base.checked_add(n))
            .ok_or("character descriptor span overflow")?;
        let descriptors = self.pages.descriptors.get(base..end)
            .ok_or("character descriptor span exceeds stage allocation")?;
        self.project_character_atlas(descriptors)
    }

    /// Project one shared actor sheet, with descriptors retaining global indices.
    pub fn shared_character_atlas(&self) -> Result<crate::pc_assets::CharacterTextureAtlas, String> {
        self.project_character_atlas(&self.pages.descriptors)
    }

    fn project_character_atlas(
        &self,
        descriptors: &[crate::pc_character_texture_pages::Descriptor],
    ) -> Result<crate::pc_assets::CharacterTextureAtlas, String> {
        let descriptors = descriptors
            .iter().map(|row| crate::pc_assets::pc_character_texture_pages::Descriptor {
                bounds:row.bounds,size:row.size,flags:row.flags,page:row.page,
            }).collect();
        let mut pixels = vec![0; 1024 * 1024 * 4];
        for page in 0..14 {
            let source = self.pages.source_page(page).ok_or("character source page missing")?;
            for (index, &word) in source.iter().enumerate() {
                let x = (page % 4) * 256 + index % 256;
                let y = (page / 4) * 256 + index / 256;
                pixels[(y * 1024 + x) * 4..(y * 1024 + x) * 4 + 4]
                    .copy_from_slice(&crate::pc_assets::pc_rgb555_rgba(word));
            }
        }
        Ok(crate::pc_assets::CharacterTextureAtlas {
            sheet: crate::pc_assets::RgbaSheet { width:1024,height:1024,pixels },
            descriptors,
        })
    }
}
