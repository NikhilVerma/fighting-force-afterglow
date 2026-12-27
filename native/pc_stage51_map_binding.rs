//! Stage51 control-pointer ownership from ordered PC00431ba0 collision rows.
//! Later rows of the same source type replace earlier bindings.
pub fn control_slots(types: impl IntoIterator<Item = u8>) -> Result<Vec<(usize, usize)>, String> {
    let mut records = [None; 9];
    for (index, kind) in types.into_iter().enumerate() {
        let slot = match kind {
            0x1e..=0x23 => usize::from(kind - 0x1e),
            0x28..=0x2a => usize::from(kind - 0x28) + 6,
            _ => continue,
        };
        records[slot] = Some(index);
    }
    records
        .into_iter()
        .enumerate()
        .map(|(index, record)| {
            record
                .map(|record| (index + 2, record))
                .ok_or_else(|| format!("Stage51 control slot {} is unbound", index + 2))
        })
        .collect()
}
