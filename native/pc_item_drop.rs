//! Held-item release from PC FFORCE.EXE FUN_00432330.
//!
//! The caller supplies the two hand positions computed by FUN_00438fb0.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldItem {
    pub x_fixed_16_16: i32,
    pub y_fixed_16_16: i32,
    pub z_fixed_16_16: i32,
    pub state: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldItems {
    pub left: i8,
    pub right: i8,
}

/// The PC processes the right hand (bone 3) before the left (bone 2).
/// Returns the bone indices whose positions were requested, in call order.
pub fn drop_held_items(
    held: &mut HeldItems,
    items: &mut [WorldItem],
    right_hand: [i32; 3],
    left_hand: [i32; 3],
) -> Result<Vec<u8>, String> {
    let mut requested_bones = Vec::with_capacity(2);
    for (item_index, hand, bone) in [
        (&mut held.right, right_hand, 3_u8),
        (&mut held.left, left_hand, 2_u8),
    ] {
        if *item_index == -1 {
            continue;
        }
        let index = usize::try_from(*item_index).map_err(|_| "negative item index")?;
        let item = items.get_mut(index).ok_or("held item outside item table")?;
        requested_bones.push(bone);
        *item_index = -1;
        item.x_fixed_16_16 = hand[0];
        item.y_fixed_16_16 = hand[1];
        item.z_fixed_16_16 = hand[2];
        item.state = 4;
    }
    Ok(requested_bones)
}
