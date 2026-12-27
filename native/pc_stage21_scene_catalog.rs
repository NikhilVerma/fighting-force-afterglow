//! Stage-index-five MOD bindings from PC 00412f50.

use crate::pc_asset_repository::AssetRepository;
use crate::pc_stage21_source_pages::Stage21GroupBase;
use crate::pc_stage_scene_resources::{SceneModelCatalog, SceneModelSpec};

pub struct Stage21SceneCatalog {
    pub models: SceneModelCatalog,
}

/// Object mutations from PC 0041c330 after 00431ba0 loads STG21.MPD.
/// Kept at the content boundary so collision and drawing see the same pose.
pub fn initial_object_pose(model_id: i16, z_fixed: i32) -> (u16, i32) {
    match model_id {
        0xa6 => (0x7c00, z_fixed),       // UPSTRUCK
        0xa0 | 0xaf => (0xc000, z_fixed), // DAYCAR1 / DAYCAR3
        0x2af => (0, 0x4000_0000),       // HELCOP2
        _ => (0, z_fixed),
    }
}

fn bindings() -> Result<&'static [(i32, &'static str, u8)], String> {
    #[cfg(feature = "owner-data")]
    {
        crate::pc_local_catalog::get()?.models.scene_loads("21")
    }
    
}

impl Stage21SceneCatalog {
    pub fn model_record(model_id: i16) -> Option<&'static str> {
        bindings().ok()?
            .iter()
            .find(|row| row.0 == i32::from(model_id))
            .map(|row| row.1)
    }

    pub fn load(repository: &AssetRepository, groups: &[Stage21GroupBase]) -> Result<Self, String> {
        let specs = bindings()?
            .iter()
            .map(|&(model_id, record, group)| {
                let base = groups
                    .iter()
                    .find(|row| row.group == group)
                    .ok_or_else(|| format!("missing Stage 21 PDT group {group}"))?
                    .descriptor_base;
                Ok(SceneModelSpec {
                    model_id,
                    archive: "MODELS21.WAD",
                    record,
                    descriptor_group_base: i16::try_from(base)
                        .map_err(|_| "Stage 21 descriptor base exceeds i16")?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Self {
            models: SceneModelCatalog::load(repository, &specs)?,
        })
    }
}
