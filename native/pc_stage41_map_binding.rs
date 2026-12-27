//! Stage 41 map-control slot binding from ordered PC MPD collision records.
//!
//! In `00431ba0`, source type `0x1d` writes pointer `00c6f988` to the
//! current collision row. The Stage 41 map's other observed types leave
//! that pointer unchanged. Repeated writes take the final row.

pub const SLOT_TWO_SOURCE_TYPE: u8 = 0x1d;

/// 00431ba0 clears slot zero on entry. The first type14 row fills it;
/// subsequent type14 rows overwrite slot one. These are the train exits in
/// both supplied subway maps. Other observed subway row types leave them.
pub fn exit_slot_records(source_types: impl IntoIterator<Item = u8>) -> Result<[Option<usize>;2], String> {
    let mut slots = [None;2];
    for (index, kind) in source_types.into_iter().enumerate() {
        match kind {
            14 => { let slot=usize::from(slots[0].is_some()); slots[slot]=Some(index); }
            0 | 3 | 25 | 29 | 38 => {}
            other => return Err(format!("untraced subway exit collision type {other:#x} at row {index}")),
        }
    }
    if slots[1].is_none() { return Err("subway map needs inherited slot-one provenance when fewer than two exit rows exist".into()); }
    Ok(slots)
}

/// Return the collision-record index used by Stage 41 gate slot two.
/// `source_types` must retain the MPD's collision order.
pub fn slot_two_record(source_types: impl IntoIterator<Item = u8>) -> Result<usize, String> {
    slot_two_after_load(None, source_types)?
        .ok_or_else(|| "Stage 41 map has no slot-two source type 0x1d".into())
}

/// Slot two is retained across `00432680` and the next `00431ba0` load.
/// The source reuses the collision array, so this is a row identity, not a
/// pointer to an object from the old stage. A cold Stage42 has no binding;
/// the ordinary Stage41 -> Stage42 route retains row zero.
pub fn slot_two_after_load(
    inherited: Option<usize>, source_types: impl IntoIterator<Item = u8>,
) -> Result<Option<usize>, String> {
    let mut slot_two = inherited;
    for (index, source_type) in source_types.into_iter().enumerate() {
        match source_type {
            SLOT_TWO_SOURCE_TYPE => slot_two = Some(index),
            // The only other source types in supplied STG41.MPD. `00431ba0`
            // does not assign slot two for any of them.
            0 | 3 | 14 | 25 | 38 => {}
            other => return Err(format!(
                "untraced subway collision type {other:#x} at row {index}"
            )),
        }
    }
    Ok(slot_two)
}
