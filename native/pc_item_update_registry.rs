//! Shared static-object/free-item update registry after normal PC startup.
//! `00418f00` clears/installs C71900; unconditional `00406690` and
//! `004206c0` add later registrations before the menu loop. This is NOT the separate
//! C778A0 effect registry.
//!
//! Callback addresses are retained only at this source boundary. Game code
//! asks whether a model has a translated update path, while this registry
//! preserves the original selection for investigation and diagnostics.

pub const ITEM_CALLBACK_SLOTS: usize = 0x399;
pub const GENERIC_FORWARDER: u32 = 0x0040_ab10;

/// `None` means a null C71900 entry. Static `0043b000` skips it;
/// free-item `0043c090` instead calls generic `0040aaf0`.
/// The effect-pool `0043c0d0` uses a different table and is not queried here.
pub fn callback_address(model: i32) -> Result<Option<u32>, String> {
    let index = usize::try_from(model).map_err(|_| format!("PC item model {model} is negative"))?;
    if index >= ITEM_CALLBACK_SLOTS {
        return Err(format!(
            "PC item model {model} exceeds the {ITEM_CALLBACK_SLOTS}-slot callback table"
        ));
    }
    #[cfg(feature = "owner-data")]
    let registered = crate::pc_local_catalog::get()?.rules.items.as_slice();
    
    Ok(registered
        .binary_search_by_key(&(index as u16), |(model, _)| *model)
        .ok()
        .map(|position| registered[position].1))
}

pub fn needs_specific_callback(model: i32) -> Result<bool, String> {
    Ok(callback_address(model)?.is_some_and(|address| address != GENERIC_FORWARDER))
}
