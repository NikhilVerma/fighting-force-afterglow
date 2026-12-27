//! First-level right-hand item action choice in PC 0044fc0d..0044ff1f.
//!
//! Entered only after the PC input/action gate admits an equipped right-hand
//! item. Projectile creation and the requested animation's later events live
//! behind separate boundaries.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldItemAction {
    pub model_id: i32,
    pub use_count: i16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeldItemActionEffect {
    /// Requested through PC 0044e320.
    pub animation_slot: Option<u32>,
    /// PC 0040e290 is called before requesting the animation.
    pub projectile_callback: bool,
    /// PC 0040e0d0 allocates a flying missile on the selection tick.
    pub missile_callback: bool,
    /// Requested through PC 00442600 when a counted item is exhausted.
    pub sound_id: Option<u32>,
    /// PC 00449600 follows both animation and exhausted-item branches.
    pub reset_input_latch: bool,
    /// Source44FCF9 suppresses411750 for model1F9 after selectingC0.
    pub initial_event_count: i16,
}

/// 0044e970's configured X counter is checked before the ordinary standing
/// attack choice. A right-hand item selects 0x9f, except raw standing slot
/// 0x46, which selects 0xa1. Item model does not enter this decision.
pub fn configured_x_right_hand(raw_slot: i32) -> HeldItemActionEffect {
    HeldItemActionEffect {
        animation_slot: Some(if raw_slot == 0x46 { 0xa1 } else { 0x9f }),
        reset_input_latch: true,
        ..Default::default()
    }
}

/// Verified melee openings in 0044fc0d's ordered model dispatch. Special
/// gun and throwable branches must not fall through to a generic melee use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeleeOpening { Bat, Knife }

pub fn melee_opening(model: i32) -> Option<MeleeOpening> {
    if !(0x1dd..0x20a).contains(&model)
        || matches!(model, 0x1f0 | 0x1f1 | 0x201 | 0x203 | 0x1f3..=0x1f7 | 0x1f9..=0x1fb)
    {
        return None;
    }
    Some(if matches!(model, 0x1e6..=0x1e8 | 0x1df | 0x1e1 | 0x1e3) {
        MeleeOpening::Knife
    } else {
        MeleeOpening::Bat
    })
}

/// Translate the counted and uncounted item branches reached in Stage 11.
/// PC 0044fc0d compares the item's signed model against 0x20a; every model
/// at or above that boundary requests standing action 0xa1. Other models
/// deliberately return an error until their PC branches are checked.
pub fn use_first_level_right_hand_item(
    item: &mut HeldItemAction,
) -> Result<HeldItemActionEffect, String> {
    let effect = match item.model_id {
        //44FC37/41→44FD7D selects9F for BOTH armed and unarmed items.
        //The caller then arms ONLY fuse0 on the same alias; selection itself
        //must not decrement an existing fuse as if it were gun ammunition.
        0x1f0 | 0x1f1 => HeldItemActionEffect {
            animation_slot: Some(0x9f),
            reset_input_latch: true,
            ..Default::default()
        },
        //44FC4B..5B: empty drink can selects the ordinary right throw.
        //No ammunition/fuse write, shot delivery or selection sound.
        0x201 => HeldItemActionEffect {
            animation_slot: Some(0x9f),
            reset_input_latch: true,
            ..Default::default()
        },
        0x1dd => HeldItemActionEffect {
            animation_slot: Some(0x23),
            reset_input_latch: true,
            ..Default::default()
        },
        0x20a..=0x7fff => HeldItemActionEffect {
            animation_slot: Some(0xa1),
            reset_input_latch: true,
            ..Default::default()
        },
        0x1f3..=0x1f7 if item.use_count > 0 => {
            item.use_count -= 1;
            HeldItemActionEffect {
                animation_slot: Some(0xc0),
                projectile_callback: true,
                reset_input_latch: true,
                ..Default::default()
            }
        }
        0x1f3..=0x1f7 => HeldItemActionEffect {
            sound_id: Some(0x1b),
            reset_input_latch: true,
            ..Default::default()
        },
        0x1f9 if item.use_count > 0 => {
            item.use_count -= 1;
            HeldItemActionEffect { animation_slot: Some(0xc0), missile_callback: true,
                reset_input_latch: true, initial_event_count: 1, ..Default::default() }
        }
        0x1f9 => HeldItemActionEffect { sound_id: Some(0x1b), reset_input_latch: true,
            ..Default::default() },
        0x1fa | 0x1fb if item.use_count > 0 => {
            item.use_count -= 1;
            HeldItemActionEffect {
                animation_slot: Some(0xc3),
                missile_callback: true,
                reset_input_latch: true,
                ..Default::default()
            }
        }
        0x1fa | 0x1fb => HeldItemActionEffect {
            sound_id: Some(0x1b),
            reset_input_latch: true,
            ..Default::default()
        },
        model => match melee_opening(model) {
            Some(opening) => HeldItemActionEffect {
                animation_slot: Some(match opening { MeleeOpening::Bat => 0x23, MeleeOpening::Knife => 0x2b }),
                reset_input_latch: true,
                ..Default::default()
            },
            None => return Err(format!("untranslated right-hand item model {model:#x}")),
        },
    };
    Ok(effect)
}


