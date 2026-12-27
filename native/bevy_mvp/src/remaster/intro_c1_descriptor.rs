//! Source4166F0/447F10 resource contract. File and address meanings stay here.
//! The model and texture rows come from the installed game.
use fighting_force_pc_core::pc_asset_repository::AssetRepository;
use std::sync::OnceLock;

#[path = "cinematic_catalog.rs"]
pub(crate) mod catalog;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IntroModel {
    pub id: i32,
    pub record: &'static str,
    pub texture_group: u8,
    pub callback: u32,
}
pub(crate) const STAGE_ARCHIVE: &str = "STAGEC1.WAD";
pub(crate) const MODEL_ARCHIVE: &str = "MODELSC1.WAD";
pub(crate) const SKY_RECORD: &str = "STG11.PDT";
pub(crate) const TERRAIN_RECORD: &str = "STG11.PBL";
pub(crate) const MAP_RECORD: &str = "STG11.MPD";
pub(crate) const MAP_MODEL_TABLE: u32 = 0x4600a0;
pub(crate) const SOURCE_STAGE_INDEX: i32 = 27;
pub(crate) const CAMERA_TRACK: &str = "C1_01.CCT";
pub(crate) const HELICOPTER_TRACK: &str = "C1_15.CCT";
pub(crate) const DURATION: usize = 550;
pub(crate) const MUSIC_TRACK: u8 = 6;
/// The scene's models in loader order.
pub(crate) fn models() -> Result<&'static [IntroModel], String> {
    static ROWS: OnceLock<Vec<IntroModel>> = OnceLock::new();
    let scene = catalog::scene(catalog::Scene::Introduction)?;
    Ok(ROWS.get_or_init(|| scene.models.iter()
        .map(|&(id, record, texture_group, callback)| IntroModel { id, record, texture_group, callback })
        .collect()))
}
///43810/4292B0 visits groups in numeric order, retaining only selected fighters.
///Group41 remains because its named resource exists, even with no enemy actor.
pub(crate) fn texture_groups(repo: &AssetRepository, player_kinds: [i16; 2]) -> Result<Vec<(u8, &'static str)>, String> {
    if player_kinds.iter().any(|kind| !(-1..=4).contains(kind)) {
        return Err("C1 source player kind outside retained slots".into());
    }
    //C1 contains no kind4 bank/PDT. Source normal portrait selection is0..3;
    //loading its city resources does not invent a Brohawk actor recipe.
    let mut groups = catalog::scene(catalog::Scene::Introduction)?.textures(repo, STAGE_ARCHIVE)?;
    groups.retain(|&(group, _)| !(36..=40).contains(&group) || player_kinds.contains(&(i16::from(group) - 36)));
    Ok(groups)
}

