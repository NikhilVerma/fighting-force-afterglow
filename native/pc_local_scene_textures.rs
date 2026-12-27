//! Texture groups for one stage archive in an installed game.

use crate::{pc_asset_repository::AssetRepository, pc_local_catalog};

/// 004292b0 visits groups in ascending order and loads each record that the
/// stage archive holds. The original archive fixes the page order, so a mod
/// changes the pixels without moving later groups.
pub(crate) fn groups(
    repository: &AssetRepository,
    archive: &str,
) -> Result<Vec<(u8, &'static str)>, String> {
    let records = repository.installed_record_names(archive)?;
    let groups: Vec<_> = pc_local_catalog::get()?
        .resources
        .textures
        .iter()
        .filter(|(_, name)| records.contains(**name))
        .map(|(&group, &name)| (group, name))
        .collect();
    if groups.is_empty() {
        return Err(format!("{archive} has no PC texture records"));
    }
    Ok(groups)
}
