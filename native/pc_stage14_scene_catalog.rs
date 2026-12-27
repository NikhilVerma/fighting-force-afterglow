//! Stage-index-three MOD bindings from PC 00412c00.

use crate::pc_asset_repository::AssetRepository;
use crate::pc_stage14_source_pages::Stage14GroupBase;
use crate::pc_stage_scene_resources::{SceneModelCatalog, SceneModelSpec};

pub struct Stage14SceneCatalog {
    pub models: SceneModelCatalog,
}

fn bindings() -> Result<&'static [(i32, &'static str, u8)], String> {
    #[cfg(feature = "owner-data")]
    {
        crate::pc_local_catalog::get()?.models.scene_loads("14")
    }
    
}

impl Stage14SceneCatalog {
    pub fn model_record(model_id: i16) -> Option<&'static str> {
        bindings().ok()?
            .iter()
            .find(|row| row.0 == i32::from(model_id))
            .map(|row| row.1)
    }

    pub fn load(repository: &AssetRepository, groups: &[Stage14GroupBase]) -> Result<Self, String> {
        let specs = bindings()?
            .iter()
            .map(|&(model_id, record, group)| {
                let base = groups
                    .iter()
                    .find(|row| row.group == group)
                    .ok_or_else(|| format!("missing Stage 14 PDT group {group}"))?
                    .descriptor_base;
                Ok(SceneModelSpec {
                    model_id,
                    archive: "MODELS14.WAD",
                    record,
                    descriptor_group_base: i16::try_from(base)
                        .map_err(|_| "Stage 14 descriptor base exceeds i16")?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Self {
            models: SceneModelCatalog::load(repository, &specs)?,
        })
    }
}
