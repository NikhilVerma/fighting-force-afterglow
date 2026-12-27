//! PC411BB0 rail snap from the existing actor's cached438FB0 hand point.
//! File tables/fixed positions end here; no pose selection or actor clock.
use crate::{pc_collision_math, pc_player_character::PcPlayerCharacter};
pub fn snapped_position(
    exe: &[u8],
    character: PcPlayerCharacter,
    heading: u16,
    actor: [i32; 2],
    rail: [i32; 2],
    hand: [i32; 3],
) -> Result<[i32; 2], String> {
    let mut target = [
        rail[0].wrapping_sub(hand[0]).wrapping_add(actor[0]),
        rail[1].wrapping_sub(hand[2]).wrapping_add(actor[1]),
    ];
    //411CE1..411D09: actor types1/2 subtract signed467F50<<4 from X
    //and add signed468350<<4 to Z. These are sine and cosine respectively.
    if matches!(
        character,
        PcPlayerCharacter::Mace | PcPlayerCharacter::Smasher
    ) {
        target[0] = target[0]
            .wrapping_sub(pc_collision_math::sin(exe, usize::from(heading))?.wrapping_shl(4));
        target[1] = target[1]
            .wrapping_add(pc_collision_math::cos(exe, usize::from(heading))?.wrapping_shl(4));
    }
    //Only the facing axis changes, including the original noncardinal no-snap.
    Ok([
        if matches!(heading, 0x200 | 0x600) {
            target[0]
        } else {
            actor[0]
        },
        if matches!(heading, 0 | 0x400) {
            target[1]
        } else {
            actor[1]
        },
    ])
}
