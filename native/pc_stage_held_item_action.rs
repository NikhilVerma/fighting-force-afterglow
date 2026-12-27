//! Raw stage-item boundary for PC 0044e970 held-item actions and 00432330 release.
use crate::pc_first_level_item_use::HeldItemAction;
use crate::pc_item_drop::{drop_held_items, HeldItems, WorldItem};
use crate::pc_player_runtime::HeldItemControl;
use crate::pc_spawn_item::{ItemPool, ITEM_SLOTS};
fn index(value: i8) -> Result<Option<usize>, String> {
    if value == -1 { return Ok(None); }
    let slot=usize::try_from(value).map_err(|_|"negative held item slot")?;
    if slot >= ITEM_SLOTS { return Err("held item outside PC pool".into()); }
    Ok(Some(slot))
}
fn i32_at(row: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(row[offset..offset+4].try_into().unwrap())
}
fn put_i32(row: &mut [u8], offset: usize, value: i32) {
    row[offset..offset+4].copy_from_slice(&value.to_le_bytes());
}

pub fn read(actor: &[u8; 0xf4], items: &ItemPool) -> Result<HeldItemControl, String> {
    let right = index(actor[0x7e] as i8)?.map(|slot| {
        let row=&items.records[slot];
        HeldItemAction {
            model_id:i32_at(row,0),
            use_count:i16::from_le_bytes(row[22..24].try_into().unwrap()),
        }
    });
    let left = index(actor[0x7d] as i8)?.map(|slot| {
        let row=&items.records[slot];
        HeldItemAction {
            model_id:i32_at(row,0),
            use_count:i16::from_le_bytes(row[22..24].try_into().unwrap()),
        }
    });
    Ok(HeldItemControl {
        right,
        left,
        health:i16::from_le_bytes(actor[0x42..0x44].try_into().unwrap()),
        action:None,
        drop_requested:false,
        throw_requested:false,
        throw_left_requested:false,
        throw_speed:None,
    })
}

/// Commit control-only fields. Drop and throw positions are supplied by the
/// pre-input PC pose and handled separately below.
pub fn write_control(actor: &mut [u8; 0xf4], items: &mut ItemPool,
                     state: &HeldItemControl) -> Result<(), String> {
    actor[0x42..0x44].copy_from_slice(&state.health.to_le_bytes());
    if let Some(slot)=index(actor[0x7e] as i8)? {
        if let Some(action)=state.right {
            items.records[slot][22..24].copy_from_slice(&action.use_count.to_le_bytes());
        }
    }
    Ok(())
}

pub fn drop_at_hands(actor: &mut [u8; 0xf4], items: &mut ItemPool,
                     right_hand: [i32;3], left_hand: [i32;3]) -> Result<Vec<u8>,String> {
    let mut held=HeldItems{left:actor[0x7d] as i8,right:actor[0x7e] as i8};
    let mut world:Vec<WorldItem>=items.records.iter().map(|row|WorldItem{
        x_fixed_16_16:i32_at(row,4),y_fixed_16_16:i32_at(row,8),
        z_fixed_16_16:i32_at(row,12),state:i32_at(row,24),
    }).collect();
    let bones=drop_held_items(&mut held,&mut world,right_hand,left_hand)?;
    for (slot,record) in items.records.iter_mut().enumerate() {
        if (actor[0x7d] as i8)==slot as i8 || (actor[0x7e] as i8)==slot as i8 {
            let item=world[slot];
            put_i32(record,4,item.x_fixed_16_16);
            put_i32(record,8,item.y_fixed_16_16);
            put_i32(record,12,item.z_fixed_16_16);
            put_i32(record,24,item.state);
        }
    }
    actor[0x7d]=held.left as u8;
    actor[0x7e]=held.right as u8;
    Ok(bones)
}

/// `00432250`: a landed hit disarms only the source-selected item models.
/// The right hand includes model `0x200`; the left hand does not.
pub fn special_release_hands(
    actor: &[u8; 0xf4], items: &ItemPool,
) -> Result<(bool, bool), String> {
    let selected = |offset: usize| -> Result<bool, String> {
        let Some(slot) = index(actor[offset] as i8)? else { return Ok(false); };
        let model = i32_at(&items.records[slot], 0);
        Ok(model > 0x209 || (offset == 0x7e && model == 0x200))
    };
    Ok((selected(0x7e)?, selected(0x7d)?))
}

pub fn drop_special_at_hands(
    actor: &mut [u8; 0xf4], items: &mut ItemPool,
    right_hand: [i32; 3], left_hand: [i32; 3],
) -> Result<Vec<u8>, String> {
    let mut bones = Vec::new();
    let (release_right, release_left) = special_release_hands(actor, items)?;
    for (offset, point, bone, release) in [(0x7e, right_hand, 3_u8, release_right),
                                           (0x7d, left_hand, 2_u8, release_left)] {
        if !release { continue; }
        let Some(slot) = index(actor[offset] as i8)? else { continue; };
        let row = &mut items.records[slot];
        for (at, value) in [(4, point[0]), (8, point[1]), (12, point[2]),
                            (24, 4)] {
            put_i32(row, at, value);
        }
        actor[offset] = 0xff;
        bones.push(bone);
    }
    Ok(bones)
}

/// PC 0044e970's exhausted 0x9f/0xa1 branches write the thrown item record at
/// offsets +4/+8/+12, +0x10, +0x18, +0x1a, +0x1c, and +0x20.
pub fn throw_at_right_hand(actor: &mut [u8; 0xf4], items: &mut ItemPool,
                           hand: [i32; 3], speed: u16) -> Result<(), String> {
    throw_at_hand(actor, items, hand, speed, 0x7e, 0)
}

/// `004358b0` uses the same item row writes for an enemy-owned throw, with
/// its actor slot in item +0x1c and source speed 0x40.
pub fn throw_at_enemy_right_hand(actor: &mut [u8; 0xf4], items: &mut ItemPool,
                                 hand: [i32; 3], owner: usize) -> Result<(), String> {
    throw_at_hand(actor, items, hand, 0x40, 0x7e, owner as u16)
}

pub fn throw_at_left_hand(actor: &mut [u8; 0xf4], items: &mut ItemPool,
                          hand: [i32; 3], speed: u16) -> Result<(), String> {
    throw_at_hand(actor, items, hand, speed, 0x7d, 0)
}

fn throw_at_hand(actor: &mut [u8; 0xf4], items: &mut ItemPool,
                 hand: [i32; 3], speed: u16, held_offset: usize,
                 owner: u16) -> Result<(), String> {
    let slot=index(actor[held_offset] as i8)?.ok_or("PC throw has no held item")?;
    let row=&mut items.records[slot];
    actor[held_offset]=0xff;
    row[4..8].copy_from_slice(&hand[0].to_le_bytes());
    row[8..12].copy_from_slice(&hand[1].to_le_bytes());
    row[12..16].copy_from_slice(&hand[2].to_le_bytes());
    let heading=i16::from_le_bytes(actor[0x38..0x3a].try_into().unwrap());
    row[16..18].copy_from_slice(&heading.wrapping_shl(5).to_le_bytes());
    row[24]=0x80;
    row[26..28].copy_from_slice(&0x1980u16.to_le_bytes());
    row[28..30].copy_from_slice(&owner.to_le_bytes());
    row[32..34].copy_from_slice(&speed.to_le_bytes());
    Ok(())
}
