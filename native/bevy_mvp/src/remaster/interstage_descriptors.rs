//! Interstage resource descriptors for PC 00441720.
use super::interstage_timeline::InterstageScene;
use fighting_force_pc_core::pc_asset_repository::AssetRepository;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct InterstageDescriptor {
    pub scene: InterstageScene,
    pub source_index: u8,
    pub stage_index: u8,
    pub model_archive: &'static str,
    pub stage_archive: &'static str,
    pub model_table: u32,
    pub terrain: (&'static str, &'static str, &'static str),
    /// Shared EXE candidates in owner builds. The private fixture is already filtered.
    groups: &'static [(u8, &'static str)],
    ///292B0 groups36..40 are admitted iff either source player kind equals(group-36).
    player_groups: &'static [(u8, &'static str)],
    /// Explicit resource alias (destination model, loaded source model).
    pub aliases: &'static [(i32, i32)],
    pub duration: usize,
    pub camera_limit: usize,
    pub music: u8,
    pub models: &'static [(i32, &'static str, u8)],
    pub tracks: &'static [&'static str],
}


#[cfg(feature = "owner-data")]
#[path = "interstage_reader.rs"]
mod reader;

#[cfg(feature = "owner-data")]
pub(crate) use reader::INTERSTAGE;

// 004292b0 probes the current stage directory via 004432a0. Resolve only
// this transition, leaving pixel overrides to the resource loader.
fn scene_groups(
    repo: &AssetRepository,
    d: &InterstageDescriptor,
) -> Result<Vec<(u8, &'static str)>, String> {
    let mut groups = d.groups.to_vec();
    groups.extend_from_slice(d.player_groups);
    #[cfg(feature = "owner-data")]
    {
        let records = repo.installed_record_names(d.stage_archive)?;
        groups.retain(|(_, name)| records.contains(*name));
    }
    
    if groups.is_empty() {
        return Err(format!("{} has no PC texture records", d.stage_archive));
    }
    groups.sort_by_key(|(group, _)| *group);
    Ok(groups)
}

/// 00443810(0) uses both source player kinds even if slot 1 is inactive.
pub(crate) fn admitted_groups(
    repo: &AssetRepository,
    d: &InterstageDescriptor,
    player_kinds: [i16; 2],
) -> Result<Vec<(u8, &'static str)>, String> {
    let mut groups = scene_groups(repo, d)?;
    groups.retain(|(g, _)| !(36..=40).contains(g) || player_kinds.contains(&(i16::from(*g) - 36)));
    Ok(groups)
}






