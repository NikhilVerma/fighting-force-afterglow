//! PC character resources in campaign callback order.

use crate::{
    pc_asset_repository::{AssetOrigin, AssetRepository},
    pc_assets,
};
use std::collections::HashMap;



#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActorModelBinding {
    pub actor_type: u16,
    /// Types 8, 9, and 10 reuse models 5, 6, and 7 in PC `004401c0`.
    pub source_type: u16,
    pub ach_record: &'static str,
    pub texture_group: u16,
    pub pdt_record: &'static str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AnimationBankBinding {
    /// Raw second argument to PC `00431ad0`.
    pub selector: u32,
    pub adt_record: &'static str,
}

pub struct StageCharacterConfig {
    pub stage: &'static str,
    pub callback_va: u32,
    pub actors: Vec<ActorModelBinding>,
    pub animation_banks: Vec<AnimationBankBinding>,
}

pub struct DecodedCharacterModel {
    pub source_type: u16,
    pub ach_record: &'static str,
    pub texture_group: u16,
    pub model: pc_assets::CharacterModel,
    pub origin: AssetOrigin,
}

pub struct LoadedAnimationBank {
    pub selector: u32,
    pub adt_record: &'static str,
    /// Keep the post-record region: PC ADT clips may read past the declared
    /// record boundary during animation decode.
    pub region: Vec<u8>,
    pub declared_len: usize,
    pub origin: AssetOrigin,
}

pub struct LoadedStageCharacters {
    /// One decoded model per distinct source type. Alias actor types resolve
    /// through `StageCharacterConfig::actors` rather than duplicating meshes.
    pub models: HashMap<u16, DecodedCharacterModel>,
    pub animation_banks: Vec<LoadedAnimationBank>,
    /// Raw source groups. Alias descriptors require the complete stage-wide
    /// PDT loading order before a renderable atlas can be built.
    pub texture_groups: HashMap<u16, LoadedTextureGroup>,
}

pub struct LoadedTextureGroup {
    pub group: u16,
    pub pdt_record: &'static str,
    pub region: Vec<u8>,
    pub declared_len: usize,
    pub origin: AssetOrigin,
}

fn model_alias(actor_type: u16) -> u16 {
    match actor_type {
        8 => 5,
        9 => 6,
        10 => 7,
        _ => actor_type,
    }
}

impl StageCharacterConfig {
    #[cfg(feature = "owner-data")]
    pub fn from_stage(stage: &str) -> Result<Self, String> {
        let catalog = crate::pc_local_catalog::get()?;
        let (stage, entry) = catalog.stage(stage)?;
        let mut actors = Vec::with_capacity(entry.actors.len());
        for &actor_type in &entry.actors {
            let source_type = model_alias(actor_type);
            let &(ach_record, texture_group) = catalog.characters.ach.get(&source_type)
                .ok_or_else(|| format!("No model for actor {actor_type} in stage {stage}"))?;
            let group = u8::try_from(texture_group).map_err(|_| "Invalid texture group")?;
            let &pdt_record = catalog.resources.textures.get(&group)
                .ok_or_else(|| format!("Missing texture group {group} in stage {stage}"))?;
            actors.push(ActorModelBinding {actor_type, source_type, ach_record, texture_group, pdt_record});
        }
        let animation_banks = crate::pc_animation_bank_registry::ordered_banks(stage)?;
        if actors.is_empty() || animation_banks.is_empty() {
            return Err(format!("Stage {stage} has no actor or animation records"));
        }
        Ok(Self { stage, callback_va: entry.callback_va, actors, animation_banks })
    }

    /// Preserve source load order, including intentional repeated overlays.
    pub fn load_animation_banks(
        &self,
        repository: &AssetRepository,
    ) -> Result<Vec<LoadedAnimationBank>, String> {
        let archive = format!("CHARS{}.WAD", self.stage);
        self.animation_banks
            .iter()
            .map(|binding| {
                let record = repository.read_record(&archive, binding.adt_record)?;
                Ok(LoadedAnimationBank {
                    selector: binding.selector,
                    adt_record: binding.adt_record,
                    region: record.region,
                    declared_len: record.declared_len,
                    origin: record.origin,
                })
            })
            .collect()
    }

    pub fn load(&self, repository: &AssetRepository) -> Result<LoadedStageCharacters, String> {
        let archive = format!("CHARS{}.WAD", self.stage);
        let mut models = HashMap::new();
        for binding in &self.actors {
            if models.contains_key(&binding.source_type) {
                continue;
            }
            let record = repository.read_record(&archive, binding.ach_record)?;
            let model = pc_assets::character(&record.region[..record.declared_len])
                .map_err(|error| format!("{archive}/{}: {error}", binding.ach_record))?;
            models.insert(
                binding.source_type,
                DecodedCharacterModel {
                    source_type: binding.source_type,
                    ach_record: binding.ach_record,
                    texture_group: binding.texture_group,
                    model,
                    origin: record.origin,
                },
            );
        }
        let animation_banks = self.load_animation_banks(repository)?;
        let stage_archive = format!("STAGE{}.WAD", self.stage);
        let mut texture_groups = HashMap::new();
        for binding in &self.actors {
            if texture_groups.contains_key(&binding.texture_group) {
                continue;
            }
            let record = repository.read_record(&stage_archive, binding.pdt_record)?;
            texture_groups.insert(
                binding.texture_group,
                LoadedTextureGroup {
                    group: binding.texture_group,
                    pdt_record: binding.pdt_record,
                    region: record.region,
                    declared_len: record.declared_len,
                    origin: record.origin,
                },
            );
        }
        Ok(LoadedStageCharacters {
            models,
            animation_banks,
            texture_groups,
        })
    }
}
