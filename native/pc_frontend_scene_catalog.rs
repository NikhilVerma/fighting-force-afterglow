//! MODELSFE resource binding at PC `0041c5d0` for Stage FE map objects.
//!
//! `00443580` places only six map models in `00c5a6f8`.
//! STGFE.MPD also names model 55, whose pointer remains null after this
//! loader, so `00443990` skips those rows before callback dispatch.

use crate::pc_asset_repository::AssetRepository;
use crate::pc_stage_scene_resources::{SceneModelCatalog, SceneModelSpec};

#[cfg(feature = "owner-data")]
#[path = "pc_local_frontend.rs"]
mod installed;



/// Model ID, record in MODELSFE.WAD and texture group.
pub type ModelLoad = (i32, &'static str, u8);

/// ACH and ADT records for one selectable fighter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MenuFighterLoad {
    pub ach: &'static str,
    pub adt: &'static str,
    pub group: u8,
}

/// Every load in PC `0041c5d0`, in source order. `00443820` used by HELISHAD
/// and CARSHAD1 is a direct wrapper around `00443580`.
/// TARGET and TARGETG have line faces and must use the line render path.
#[derive(Debug, Eq, PartialEq)]
pub struct FrontendLoads {
    pub models: Vec<ModelLoad>,
    /// The loaded models that STGFE.MPD can place.
    pub map_models: Vec<ModelLoad>,
    pub fighters: [MenuFighterLoad; 4],
}

pub fn frontend_loads() -> Result<&'static FrontendLoads, String> {
    static LOADS: std::sync::OnceLock<Result<FrontendLoads, String>> = std::sync::OnceLock::new();
    #[cfg(feature = "owner-data")]
    let loads = {
        // A missing installation is not cached, so a later install can work.
        let image = crate::pc_local_catalog::image()?;
        LOADS.get_or_init(|| installed::read(image))
    };
    
    loads.as_ref().map_err(Clone::clone)
}

pub fn load_map_models(
    repository: &AssetRepository,
    group_bases: &[(u8, usize)],
) -> Result<SceneModelCatalog, String> {
    load_models(repository, group_bases, &frontend_loads()?.map_models)
}

pub fn load_frontend_models(
    repository: &AssetRepository,
    group_bases: &[(u8, usize)],
) -> Result<SceneModelCatalog, String> {
    load_models(repository, group_bases, &frontend_loads()?.models)
}

fn load_models(
    repository: &AssetRepository,
    group_bases: &[(u8, usize)],
    loads: &[ModelLoad],
) -> Result<SceneModelCatalog, String> {
    let specs: Vec<_> = loads
        .iter()
        .map(|&(model_id, record, group)| {
            let base = group_bases
                .iter()
                .find(|(id, _)| *id == group)
                .ok_or_else(|| format!("missing Stage FE PDT group {group}"))?
                .1;
            Ok(SceneModelSpec {
                model_id,
                archive: "MODELSFE.WAD",
                record,
                descriptor_group_base: i16::try_from(base)
                    .map_err(|_| "Stage FE descriptor base exceeds i16")?,
            })
        })
        .collect::<Result<_, String>>()?;
    SceneModelCatalog::load(repository, &specs)
}
