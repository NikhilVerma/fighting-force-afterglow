//! Ordinary first-level enemy action table initialized by PC `00420110`.
//!
//! Stage spawn `0042cce0` gives suit, type 6, and type 7 actors the
//! `00c713c0` table. `00433780` dispatches its current slot through it.



pub fn handler_for_slot(slot: i32) -> Option<u32> {
    #[cfg(feature = "owner-data")]
    let handlers = &crate::pc_local_catalog::get().ok()?.rules.actions;
    
    handlers.get(usize::try_from(slot).ok()?).copied()
}

/// Ordinary action-table callbacks that resume target/navigation planning
/// when an attack is exhausted. Four actor families use different tables;
/// their completion rules must be recovered separately.
pub fn ordinary_navigation_completion(actor_type: i16, slot: u16) -> bool {
    if matches!(actor_type, 0x1c | 0x20 | 0x30 | 0x32) {
        return false;
    }
    matches!(
        handler_for_slot(i32::from(slot)),
        Some(0x00435b00 | 0x00434220 | 0x00434030)
    )
}
