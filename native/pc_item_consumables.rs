//! Immediate item effects from PC player update 0044ecbe..0044ee2c.
//!
//! This runs after 00432430 selects a nearby slot, before input is polled.
//! Animation-based acquisition of ordinary items is a separate subsystem.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerConsumableState {
    /// Actor fields +0x42 and +0x48.
    pub health: i16,
    pub maximum_health: i16,
    /// Actor byte +0x7e; -1 means an empty right hand.
    pub right_item: i8,
    /// Player score at 00c6bf10 + player*4.
    pub score: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConsumableItem {
    /// Item record fields +0 and +0x16.
    pub model_id: i32,
    pub use_count: i16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConsumableEffect {
    pub consumed: bool,
    /// Sound requested through PC 00442600, when one is requested.
    pub sound_id: Option<u32>,
    /// PC 0044a930 is called after a score item changes the score.
    pub refresh_score_display: bool,
}

/// Apply the executable's immediate item branch to a selected world slot.
/// The caller owns the selector, all item records, and the audio/display sinks.
pub fn apply_selected_consumable(
    player: &mut PlayerConsumableState,
    items: &mut [ConsumableItem],
    selected_slot: Option<usize>,
) -> Result<ConsumableEffect, String> {
    let Some(slot) = selected_slot else { return Ok(ConsumableEffect::default()); };
    let model_id = items.get(slot).ok_or("selected item outside item table")?.model_id;
    if model_id == 0x256 {
        let Some(right_slot) = usize::try_from(player.right_item).ok() else {
            return Ok(ConsumableEffect::default());
        };
        let Some(right) = items.get_mut(right_slot) else {
            return Err("right-hand item outside item table".into());
        };
        if !(0x1f3..=0x1f7).contains(&right.model_id) || right.use_count >= 5 {
            return Ok(ConsumableEffect::default());
        }
        right.use_count = 5;
        items[slot].model_id = -1;
        return Ok(ConsumableEffect {
            consumed: true,
            sound_id: Some(0x1d),
            refresh_score_display: false,
        });
    }
    if !(0x24b..=0x254).contains(&model_id) || player.health <= 0 {
        return Ok(ConsumableEffect::default());
    }
    let health_gain = match model_id {
        0x24b => 0xa0,
        0x24c => 0x80,
        0x24d => 0x60,
        0x24e | 0x24f => 0x40,
        _ => 0,
    };
    player.health = player.health.wrapping_add(health_gain);
    let refresh_score_display = (0x251..=0x254).contains(&model_id);
    if refresh_score_display {
        player.score = player.score.wrapping_add((model_id - 0x250) * 500);
    }
    items[slot].model_id = -1;
    if player.health >= player.maximum_health {
        player.health = player.maximum_health.wrapping_sub(4);
    }
    Ok(ConsumableEffect {
        consumed: true,
        sound_id: Some(0x2f),
        refresh_score_display,
    })
}
