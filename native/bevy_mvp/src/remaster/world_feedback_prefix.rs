//! 0043B000 entry: decay feedback before late actor/world callbacks.
use super::StageRun;
use bevy::prelude::*;

pub(super) fn advance(mut run: ResMut<StageRun>) {
    if run.prop_effect_frames > 0 { run.prop_effect_frames -= 1; }
    if run.prop_shake > 0 { run.prop_shake -= 1; }
}


