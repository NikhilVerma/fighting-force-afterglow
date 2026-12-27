//! Stage 31 MOD bindings recovered from PC 00413660 -> 00443580.

use crate::pc_asset_repository::AssetRepository;
use crate::pc_stage31_source_pages::Stage31GroupBase;
use crate::pc_stage_scene_resources::{SceneModelCatalog, SceneModelSpec};

// 00431510 supplies the two bottles referenced by the map after the scene loads.
#[cfg(feature = "owner-data")]
fn common_bindings() -> Result<Vec<(i32, &'static str, u8)>, String> {
    let common = &crate::pc_local_catalog::get()?.models.common_loads;
    [480, 482]
        .into_iter()
        .map(|id| {
            common
                .iter()
                .copied()
                .find(|row| row.0 == id)
                .ok_or_else(|| format!("Missing common Stage 31 model {id}"))
        })
        .collect()
}

// Only the four sliding-door aliases from 00413660 belong to this static scene.
#[cfg(feature = "owner-data")]
fn door_aliases() -> Result<Vec<(i32, i32)>, String> {
    let aliases = crate::pc_local_catalog::get()?
        .models
        .stage_aliases("31")
        .ok_or("Missing Stage 31 model aliases")?;
    (245..=248)
        .map(|id| {
            aliases
                .iter()
                .copied()
                .find(|row| row.0 == id)
                .ok_or_else(|| format!("Missing Stage 31 door alias {id}"))
        })
        .collect()
}

pub struct Stage31SceneCatalog {
    pub models: SceneModelCatalog,
}



#[cfg(feature = "owner-data")]
fn bindings() -> Result<Vec<(i32, &'static str, u8)>, String> {
    Ok(crate::pc_local_catalog::get()?
        .models
        .scene_loads("31")?
        .to_vec())
}

impl Stage31SceneCatalog {
    /// PC 0041c330 turns the Stage 31 plant variant into PLANT2 and rotates it.
    pub fn initial_object(model_id: i16, z_fixed: i32) -> (i16, u16, i32) {
        if model_id == 702 {
            (701, 0x8000, z_fixed)
        } else if model_id == 0x2d0 {
            // 00411dc0 rotates both the body and appended wheel row.
            (model_id, 0xe000, z_fixed)
        } else {
            (model_id, 0, z_fixed)
        }
    }

    pub fn model_record(model_id: i16) -> Option<&'static str> {
        let model_id = i32::from(Self::initial_object(model_id, 0).0);
        let source_id = door_aliases()
            .ok()?
            .iter()
            .find(|(alias, _)| *alias == model_id)
            .map(|(_, source)| *source)
            .unwrap_or(model_id);
        bindings()
            .ok()?
            .into_iter()
            .find(|(id, _, _)| *id == source_id)
            .map(|(_, record, _)| record)
    }

    pub fn load(repository: &AssetRepository, groups: &[Stage31GroupBase]) -> Result<Self, String> {
        let rows = bindings()?;
        let specs = rows
            .iter()
            .map(|(model_id, record, group)| (*model_id, *record, *group))
            .chain(common_bindings()?)
            .map(|(model_id, record, group)| {
                let base = groups
                    .iter()
                    .find(|row| row.group == group)
                    .ok_or_else(|| format!("missing Stage 31 PDT group {group}"))?
                    .descriptor_base;
                Ok(SceneModelSpec {
                    model_id,
                    archive: "MODELS31.WAD",
                    record,
                    descriptor_group_base: i16::try_from(base)
                        .map_err(|_| "Stage 31 descriptor base exceeds i16")?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let mut models = SceneModelCatalog::load(repository, &specs)?;
        for (alias, source) in door_aliases()? {
            models.alias(alias, source)?;
        }
        Ok(Self { models })
    }
}
