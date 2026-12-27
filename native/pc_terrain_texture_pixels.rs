//! Stage PBL palette expansion from PC 00429d40.
//!
//! The resulting 256x256 words feed the same 00428f60 upload conversion as
//! PDT pages. The loader forces palette entry zero to zero before expanding.

pub fn expand_pbl_words(pbl: &[u8]) -> Result<Vec<u16>, &'static str> {
    if pbl.len() != 512 + 256 * 256 {
        return Err("PC stage PBL must contain 256 colors and 256x256 indices");
    }
    let mut palette = [0u16; 256];
    for (index, pair) in pbl[..512].chunks_exact(2).enumerate() {
        palette[index] = u16::from_le_bytes([pair[0], pair[1]]);
    }
    palette[0] = 0;
    Ok(pbl[512..].iter().map(|&index| palette[usize::from(index)]).collect())
}
