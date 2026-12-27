//! Sound requests selected by PC0042cce0 arrival setup and00435790 landing.
use crate::pc_audio::SoundRequest;

pub fn spawn(stage_index: usize, action: u16) -> Vec<SoundRequest> {
    if action != 0xcb { return Vec::new(); }
    let rows: &[(u32,u32,u32)] = match stage_index {
        2 => &[(0x14,0xff,0x1800),(0x80,0x80,0x1b00)],
        8 => &[(0xe5,0xa0,0x1800)],
        _ => &[],
    };
    rows.iter().map(|&(id,volume,pitch)|SoundRequest{id,volume,pitch}).collect()
}

pub fn landing(stage_index: usize) -> Option<SoundRequest> {
    (stage_index == 8).then_some(SoundRequest{id:0xe6,volume:0xff,pitch:0x1800})
}
