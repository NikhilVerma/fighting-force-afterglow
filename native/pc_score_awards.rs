//! Score values initialized by the PC executable's 0041c180.



/// 00438ef0/00439440 credit the last player attacker stored at actor +0x81.
/// A non-player or absent attacker earns no player score.
pub fn credited_kill_points(actor_type: i16, last_attacker_slot: Option<u8>) -> Option<i32> {
    if !matches!(last_attacker_slot, Some(0 | 1)) {
        return None;
    }
    #[cfg(feature = "owner-data")]
    let points = &crate::pc_local_catalog::get().ok()?.rules.scores;
    
    usize::try_from(actor_type)
        .ok()
        .and_then(|index| points.get(index).copied())
}
