//! PC 0040c4c0 motion for the three item and two effect models registered at
//! 00418f00. The 36-byte source row stays at this boundary.

use crate::pc_audio::SoundRequest;
use crate::pc_collision_math::{cos, sin};
use crate::pc_spawn_item::ITEM_BYTES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RandomBottleBounceSound {
    pub volume: u32,
    pub pitch: u32,
}

impl RandomBottleBounceSound {
    /// The caller draws one shared PC RNG word at this effect's position in
    /// the item update order, then resolves the 0x78..0x7a sound variant.
    pub fn resolve(self, random_word: u32) -> SoundRequest {
        SoundRequest {
            id: 0x78 + random_word % 3,
            volume: self.volume,
            pitch: self.pitch,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BouncingItemEffects {
    pub sound: Option<SoundRequest>,
    pub random_bottle_sound: Option<RandomBottleBounceSound>,
}

fn short(row: &[u8; ITEM_BYTES], at: usize) -> i16 {
    i16::from_le_bytes(row[at..at + 2].try_into().unwrap())
}

fn int(row: &[u8; ITEM_BYTES], at: usize) -> i32 {
    i32::from_le_bytes(row[at..at + 4].try_into().unwrap())
}

fn put_short(row: &mut [u8; ITEM_BYTES], at: usize, value: i16) {
    row[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

fn put_int(row: &mut [u8; ITEM_BYTES], at: usize, value: i32) {
    row[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// Advance one source item/effect row. The ordinary item callback table
/// registers 0x200..0x202; the separate effect table registers 0x241/0x242.
/// The caller owns pool dispatch, RNG and audio queue ordering.
pub fn tick_bouncer(
    exe: &[u8],
    row: &mut [u8; ITEM_BYTES],
) -> Result<BouncingItemEffects, String> {
    let model = int(row, 0);
    if !matches!(model, 0x200 | 0x201 | 0x202 | 0x241 | 0x242) {
        return Err(format!("0040c4c0 is not registered for model {model:#x}"));
    }

    let angle_index = usize::from((short(row, 16) as u16 >> 5) & 0x7ff);
    let horizontal_speed = i32::from(short(row, 24));
    let dx = sin(exe, angle_index)?.wrapping_mul(horizontal_speed) >> 1;
    let dz = cos(exe, angle_index)?.wrapping_mul(horizontal_speed) >> 1;
    put_int(row, 4, int(row, 4).wrapping_add(dx));
    put_int(row, 12, int(row, 12).wrapping_sub(dz));
    let speed = short(row, 24).wrapping_sub(1);
    put_short(row, 24, speed.max(0));

    let gravity = if matches!(model, 0x200 | 0x201) { 0x10 } else { 5 };
    let vertical = short(row, 32).wrapping_sub(gravity);
    put_short(row, 32, vertical);
    let height = int(row, 8).wrapping_sub(i32::from(vertical).wrapping_shl(15));
    put_int(row, 8, height);

    let mut effects = BouncingItemEffects::default();
    if height > 0 {
        let bounced = (i32::from(vertical).wrapping_neg() >> 1) as i16;
        put_int(row, 8, 0);
        put_short(row, 32, bounced);
        if bounced > 0x10 {
            let bounce_count = short(row, 30).wrapping_add(1);
            put_short(row, 30, bounce_count);
            let volume = (0xff_i32 - i32::from(bounce_count).wrapping_shl(6)).max(0) as u32;
            let pitch = match model {
                0x241 => Some(0x1c00),
                0x202 => Some(0x1800),
                0x242 => Some(0x1600),
                _ => None,
            };
            if let Some(pitch) = pitch {
                effects.sound = Some(SoundRequest { id: 0x1e, volume, pitch });
            } else {
                effects.random_bottle_sound = Some(RandomBottleBounceSound {
                    volume,
                    pitch: 0x1800,
                });
                if model == 0x201 && short(row, 22) == 0 {
                    put_short(row, 22, -1);
                }
            }
        }
    }

    let uses = short(row, 22);
    if uses < 0 {
        let next = uses.wrapping_sub(1);
        put_short(row, 22, next);
        if next < -0x3c {
            put_int(row, 0, -1);
        }
    }
    Ok(effects)
}
