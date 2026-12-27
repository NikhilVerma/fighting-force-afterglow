//! PC 00431290 item allocator and the 0042cce0 actor-spawn permission gate.

use crate::pc_level_data::pe_offset;

pub const ITEM_SLOTS: usize = 64;
pub const ITEM_BYTES: usize = 36;
const ITEM_MASK_TABLE: u32 = 0x0046_e8f0;
const PROFILE_CLASS_TABLE: u32 = 0x0046_bf54;
const ACTOR_PROFILE_POINTER_TABLE: u32 = 0x0046_bcc8;
const LOADED_LEV_INT_BASE: u32 = 0x00c7_3d00;

fn word(bytes: &[u8], at: usize) -> Result<u32, String> {
    let row = bytes.get(at..at + 4).ok_or("short PC word")?;
    Ok(u32::from_le_bytes(row.try_into().unwrap()))
}

fn exe_word(exe: &[u8], va: u32) -> Result<u32, String> {
    word(exe, pe_offset(exe, va)?)
}

/// 0042d820 reads LEV11.MVS as length-prefixed profile blocks and ORs
/// classification bits from the executable's 0046bf54 table.
pub fn load_profile_masks(exe: &[u8], mvs: &[u8]) -> Result<Vec<u32>, String> {
    let mut masks = Vec::new();
    let mut at = 0usize;
    while at < mvs.len() {
        let words = word(mvs, at)? as usize;
        let entries = word(mvs, at + 4)? as usize;
        if words == 0 {
            return Err("zero-length MVS profile".into());
        }
        let end = at
            .checked_add(words.checked_mul(4).ok_or("MVS size overflow")?)
            .ok_or("MVS size overflow")?;
        let table_bytes = entries.checked_mul(4).ok_or("MVS offset overflow")?;
        let first_class = at
            .checked_add(12)
            .and_then(|at| at.checked_add(table_bytes))
            .ok_or("MVS offset overflow")?;
        if end > mvs.len() || first_class > end || (end - first_class) % 12 != 0 {
            return Err("invalid MVS profile layout".into());
        }
        let mut mask = 0;
        for cursor in (first_class..end).step_by(12) {
            let class_id = word(mvs, cursor)?;
            mask |= exe_word(exe, PROFILE_CLASS_TABLE + class_id * 8)?;
        }
        masks.push(mask);
        at = end;
    }
    Ok(masks)
}

/// The actor type selects a fixed pointer into LEV11.INT, and the script's
/// profile selector chooses its eight-byte entry. The first byte is the MVS
/// profile index used at 0042d2e0.
pub fn actor_profile_index(
    exe: &[u8],
    lev_int: &[u8],
    actor_type: u16,
    profile_selector: usize,
) -> Result<usize, String> {
    let pointer = exe_word(exe, ACTOR_PROFILE_POINTER_TABLE + u32::from(actor_type) * 4)?;
    let offset = pointer
        .checked_sub(LOADED_LEV_INT_BASE)
        .ok_or("profile pointer before LEV.INT")? as usize;
    let entry = offset
        .checked_add(
            profile_selector
                .checked_mul(8)
                .ok_or("profile offset overflow")?,
        )
        .ok_or("profile offset overflow")?;
    Ok(*lev_int.get(entry).ok_or("profile outside LEV.INT")? as usize)
}

/// Runtime character descriptor at 0046bcc8[type], populated from LEV11.INT.
/// 0042cab0 reads byte +6 from the first eight-byte entry for initial health.
pub fn actor_descriptor_header(
    exe: &[u8],
    lev_int: &[u8],
    actor_type: u16,
) -> Result<(u32, u8), String> {
    let pointer = exe_word(exe, ACTOR_PROFILE_POINTER_TABLE + u32::from(actor_type) * 4)?;
    let offset = pointer
        .checked_sub(LOADED_LEV_INT_BASE)
        .ok_or("descriptor pointer before LEV.INT")? as usize;
    let stat = *lev_int
        .get(offset + 6)
        .ok_or("descriptor outside LEV.INT")?;
    Ok((pointer, stat))
}

pub fn item_permission_mask(exe: &[u8], model_id: u16) -> Result<u32, String> {
    exe_word(exe, ITEM_MASK_TABLE + u32::from(model_id) * 4)
}

/// The same gate is used for the two carried-item fields of 0042cce0.
pub fn spawn_item_allowed(profile_mask: u32, item_mask: u32) -> bool {
    (profile_mask & item_mask) == (item_mask & 0xffff)
}

#[derive(Clone)]
pub struct ItemPool {
    pub records: [[u8; ITEM_BYTES]; ITEM_SLOTS],
}

impl ItemPool {
    pub fn empty() -> Self {
        let mut records = [[0; ITEM_BYTES]; ITEM_SLOTS];
        for record in &mut records {
            record[0..4].copy_from_slice(&(-1i32).to_le_bytes());
        }
        Self { records }
    }

    /// Original 00431290; returns None when all 64 slots are occupied.
    /// `default_use_count` is the runtime byte at 00c6d0e4 + model_id.
    pub fn allocate(
        &mut self,
        model_id: i32,
        x_fixed: i32,
        y_fixed: i32,
        z_fixed: i32,
        heading: i16,
        default_use_count: i8,
    ) -> Option<usize> {
        let count = if (0x24b..=0x254).contains(&model_id) {
            300
        } else {
            default_use_count as i16
        };
        self.allocate_record(model_id, x_fixed, y_fixed, z_fixed, heading, count)
    }

    /// Original `00431370` visual effect allocator. The caller supplies the
    /// current `00c7888c` heading; unlike `00431290`, this leaves use count
    /// zero even if the requested model is in the consumable range.
    pub fn allocate_effect(
        &mut self,
        model_id: i32,
        x_fixed: i32,
        y_fixed: i32,
        z_fixed: i32,
        heading: i16,
    ) -> Option<usize> {
        self.allocate_record(model_id, x_fixed, y_fixed, z_fixed, heading, 0)
    }

    fn allocate_record(
        &mut self,
        model_id: i32,
        x_fixed: i32,
        y_fixed: i32,
        z_fixed: i32,
        heading: i16,
        use_count: i16,
    ) -> Option<usize> {
        let slot = self
            .records
            .iter()
            .position(|row| word(row, 0).unwrap() == u32::MAX)?;
        let record = &mut self.records[slot];
        *record = [0; ITEM_BYTES];
        record[0..4].copy_from_slice(&model_id.to_le_bytes());
        record[4..8].copy_from_slice(&x_fixed.to_le_bytes());
        record[8..12].copy_from_slice(&y_fixed.to_le_bytes());
        record[12..16].copy_from_slice(&z_fixed.to_le_bytes());
        record[16..18].copy_from_slice(&heading.to_le_bytes());
        record[22..24].copy_from_slice(&use_count.to_le_bytes());
        Some(slot)
    }
}

/// One right- or left-hand item field in the 0042cce0 script spawn record.
/// The caller invokes right first, then left, exactly as the PC interpreter.
pub fn allocate_actor_spawn_item(
    exe: &[u8],
    pool: &mut ItemPool,
    profile_mask: u32,
    model_id: i16,
    x_fixed: i32,
    z_fixed: i32,
    default_use_count: i8,
) -> Result<Option<usize>, String> {
    if model_id == -1 {
        return Ok(None);
    }
    let permission = item_permission_mask(exe, model_id as u16)?;
    if !spawn_item_allowed(profile_mask, permission) {
        return Ok(None);
    }
    Ok(pool.allocate(
        i32::from(model_id),
        x_fixed,
        1,
        z_fixed,
        0,
        default_use_count,
    ))
}
