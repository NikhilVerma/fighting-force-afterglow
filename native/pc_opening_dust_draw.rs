//!44C1B0's untextured one-pixel quad; palette is signed SHORT->DWORD.
use crate::pc_level_data::pe_offset;
pub fn palette(exe: &[u8]) -> Result<[[u8; 3]; 16], String> {
    let at = pe_offset(exe, 0x46e930)?;
    let bytes = exe.get(at..at + 32).ok_or("short opening dust palette")?;
    Ok(std::array::from_fn(|i| {
        let packed = i32::from(i16::from_le_bytes([bytes[i * 2], bytes[i * 2 + 1]])) as u32;
        [(packed >> 16) as u8, (packed >> 8) as u8, packed as u8]
    }))
}
pub fn palette_index(age: i16) -> Result<usize, String> {
    let index = age >> 2;
    if (0..16).contains(&index) {
        Ok(index as usize)
    } else {
        Err(format!(
            "opening dust age outside live source lifetime: {age}"
        ))
    }
}
