//! Original four Stage FE ACH fighter loads from PC `0041c5d0`.
//!
//! The PC loads ACH bytes from `MODELSFE.WAD` into slots 0..3 and relocates
//! face descriptors using PDT groups 36..39. The source ACH and loaded faces
//! are kept together for the shared pose/skinning renderer.

use crate::pc_asset_repository::AssetRepository;
use crate::pc_assets::pc_character_materials::{faces, LoadedFace};
use crate::pc_frontend_scene_catalog::frontend_loads;

pub struct MenuFighterModel {
    pub ach: Vec<u8>,
    pub faces: Vec<LoadedFace>,
}

pub fn load_menu_fighters(
    repository: &AssetRepository,
    group_bases: &[(u8, usize)],
) -> Result<[MenuFighterModel; 4], String> {
    let mut fighters = Vec::with_capacity(4);
    for load in &frontend_loads()?.fighters {
        let (name, group) = (load.ach, load.group);
        let base = group_bases
            .iter()
            .find(|(id, _)| *id == group)
            .ok_or_else(|| format!("missing PC Stage FE actor PDT group {group}"))?
            .1;
        let base = i16::try_from(base).map_err(|_| "actor PDT group base exceeds i16")?;
        let record = repository.read_record("MODELSFE.WAD", name)?;
        let ach = record
            .region
            .get(..record.declared_len)
            .ok_or("short Stage FE ACH record")?
            .to_vec();
        let loaded = faces(&ach)?
            .into_iter()
            .map(|face| face.load(base))
            .collect::<Result<Vec<_>, _>>()?;
        fighters.push(MenuFighterModel { ach, faces: loaded });
    }
    fighters
        .try_into()
        .map_err(|_| "expected four PC Stage FE fighters".into())
}
