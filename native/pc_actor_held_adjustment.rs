//! Common held-model adjustment rows at PC 00c61fc0.
//! The main host 00441c60 clears the table, then 0041a590 and 004206c0 fill
//! it. Rows without a store stay zero.

use crate::pc_actor_held_model::HeldModelAdjustment;

const FIRST_MODEL: i32 = 0x1dc;





/// Six signed words at 00c61fc0 + (model_id - 0x1dc) * 12.
/// None also covers an installation that has not been loaded.
pub fn for_model(model_id: i32) -> Option<HeldModelAdjustment> {
    let row = usize::try_from(model_id.checked_sub(FIRST_MODEL)?).ok()?;
    #[cfg(feature = "owner-data")]
    let rows = &crate::pc_local_catalog::get().ok()?.rules.held;
    
    rows.get(row).map(|&words| HeldModelAdjustment { words })
}
