//! PC40EE10 firebox fragments. The111-row effect pool and shared RNG remain
//! owned by the caller. A full pool consumes no words.
pub fn spawn(records:&mut[[u8;36];111],position:[i32;3],heading:i16,
    mut random_word:impl FnMut()->u32)->Option<usize>{
    let slot=records.iter().position(|row|i32::from_le_bytes(row[..4].try_into().unwrap()) == -1)?;
    let row=&mut records[slot];*row=[0;36];
    row[..4].copy_from_slice(&0x247i32.to_le_bytes());
    for(axis,value)in position.into_iter().enumerate(){row[4+axis*4..8+axis*4].copy_from_slice(&value.to_le_bytes());}
    let angle=((random_word()&0x1ff).wrapping_sub(0x100).wrapping_add(heading as u32)&0x7ff)as i16;
    row[0x10..0x12].copy_from_slice(&angle.to_le_bytes());
    row[0x18..0x1a].copy_from_slice(&((random_word()&0x1f)as i16+0x20).to_le_bytes());
    row[0x20..0x22].copy_from_slice(&(0x20i16-(random_word()&0x1f)as i16).to_le_bytes());
    Some(slot)
}
