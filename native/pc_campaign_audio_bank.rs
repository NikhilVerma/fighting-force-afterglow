//! Campaign sample archive names extracted from the PC executable's table.



#[cfg(feature = "owner-data")]
pub fn archive_for_stage(stage: &str) -> Result<&'static str, String> {
    let catalog = crate::pc_local_catalog::get()?;
    let (_, entry) = catalog.stage(stage)?;
    Ok(catalog.resources.samples[entry.slot].as_str())
}
