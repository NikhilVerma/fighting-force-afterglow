//! Stage66/index20 crossing callback0043b770→004040e0.
//! Script phase remains1 after release; only the independent lock changes.
use crate::{pc_script_command20::ScriptCommandState,pc_stage_control::PlayerGate};

pub const CROSSING_X_FIXED:i32=0x11d0_0000;

/// Return the retained crossing-record control write, if any. The caller
/// publishes this only after validating the actual initialized map binding.
pub fn advance(state:&mut ScriptCommandState,players:&PlayerGate)->Result<Option<i16>,String> {
    if !(1..=2).contains(&players.player_count) {return Err("Stage66 crossing needs one or two source players".into());}
    if state.script_locked && players.past_x(CROSSING_X_FIXED) {
        state.script_locked=false;
        return Ok(Some(3));
    }
    Ok(None)
}
