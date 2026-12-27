//! Delayed right-hand drink completion from PC player update `0044e970`.
//!
//! The caller requests idle slot `0x45` first. Only then may this result be
//! applied: sound, clear item bounce counter, select DRINK, write health.

use crate::pc_audio::SoundRequest;

pub const DRINK_MODEL: i32 = 0x200;
pub const DRINK_SLOT: i32 = 0x84;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrinkCompletion {
    pub sound: SoundRequest,
    pub bounce_after: i16,
    pub animation_slot: i32,
    pub health_after: i16,
}

/// Returns the source effect for an equipped model `0x200` at the end of
/// PICK2. `right_model = None` covers an empty or invalid right-hand index.
/// The item use count and right-hand ownership do not change here.
pub fn pick2_drink_completion(
    right_model: Option<i32>,
    health: i16,
    maximum_health: i16,
) -> Option<DrinkCompletion> {
    (right_model == Some(DRINK_MODEL)).then(|| {
        let increased = health.wrapping_add(0x20);
        let health_after = if increased >= maximum_health {
            maximum_health.wrapping_sub(4)
        } else {
            increased
        };
        DrinkCompletion {
            sound: SoundRequest {
                id: 0x7b,
                volume: 0xff,
                pitch: 0x1800,
            },
            bounce_after: 0,
            animation_slot: DRINK_SLOT,
            health_after,
        }
    })
}

/// Slot `0x84` event callback `00411d60`. The animation event dispatcher
/// calls it only on frames carrying bit `0x1000`; bit `0x800` has priority
/// inside the callback. `release_all_held` is PC `00432330`, after the
/// right-hand item model is incremented. The callback itself does not
/// decrement the item's use count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrinkFrameEffect {
    None,
    Sound(SoundRequest),
    SpendAndRelease { right_model_after: i32 },
}

pub fn drink_frame_effect(event_word: u16, right_model: Option<i32>) -> DrinkFrameEffect {
    if event_word & 0x1000 == 0 {
        return DrinkFrameEffect::None;
    }
    if event_word & 0x800 != 0 {
        return right_model.map_or(DrinkFrameEffect::None, |model| {
            DrinkFrameEffect::SpendAndRelease {
                right_model_after: model.wrapping_add(1),
            }
        });
    }
    DrinkFrameEffect::Sound(SoundRequest {
        id: 0x7c,
        volume: 0xff,
        pitch: 0x1800,
    })
}
