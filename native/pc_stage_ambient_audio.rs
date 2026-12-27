//! Stage startup ambience from00440750; playback stays in the native mixer.
use crate::{pc_audio::SoundRequest, pc_collision_math::sin};
pub fn startup(stage: usize) -> Vec<SoundRequest> {
    let rows: &[(u32, u32, u32)] = match stage {
        8 | 9 => &[(0x8e, 0x40, 0x1800)],
        0 | 5 | 10 | 11 | 15 => &[(0x8e, 0xaa, 0x1800)],
        6 => &[
            (0x9b, 0x80, 0x1800),
            (0x9d, 0xff, 0x1800),
            (0x9c, 0xff, 0x1800),
            (0x9f, 0x50, 0x1800),
            (0x8e, 0x60, 0x1800),
        ],
        19 => &[(0x77, 0xff, 0x1800), (0xec, 0x50, 0x1800)],
        1 | 3 | 7 | 12 | 13 | 24 => &[(0x77, 0xff, 0x1800)],
        2 => &[(0x7f, 0x60, 0x1400)],
        14 => &[(0xd8, 0x50, 0x1800), (0xb9, 0, 0x1800)],
        16 | 21 => &[(0xec, 0x80, 0x1800)],
        17 => &[(0xd7, 0xff, 0x1800)],
        18 => &[(0xec, 0x80, 0x1800), (0xed, 0x40, 0x1800)],
        20 => &[(0x8e, 0xaa, 0x1800), (0xbd, 0, 0x1400)],
        22 => &[(0xf0, 0x5a, 0x1400), (0xf1, 0x5a, 0xf00)],
        23 => &[(0x7f, 0x60, 0x1400), (0xec, 0x40, 0x1800)],
        _ => &[],
    };
    rows.iter()
        .map(|&(id, volume, pitch)| SoundRequest { id, volume, pitch })
        .collect()
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AmbientModulation {
    pub sound_id: i32,
    pub volume: i32,
    pub frequency: i32,
}
///00408410 modulates the stage's fixed ambient buffer from current focus.
pub fn stage63_modulation(
    exe: &[u8],
    focus_z: i32,
    clock: u32,
) -> Result<AmbientModulation, String> {
    Ok(AmbientModulation {
        sound_id: 0xd7,
        volume: (-0x1000_0000i32)
            .wrapping_sub(focus_z)
            .wrapping_shr(18)
            .clamp(0x48, 0xc0),
        frequency: (sin(exe, ((clock & 255) * 8) as usize)? >> 9) + 0x1800,
    })
}
