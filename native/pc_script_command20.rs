//! Shared script opcode 20 transition in PC `0042cce0`.
//!
//! The interpreter reads the ordinary three-word event header after this
//! transition. Stage callbacks and moving objects share these two globals,
//! so the host must copy the result into their common state before ticking.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScriptCommandState {
    /// `00c5a6c0`.
    pub stage_state: i32,
    /// `00c5b56c`.
    pub script_locked: bool,
}

impl ScriptCommandState {
    /// `0042cf51..0042cf6e`: install the lock, then increment stage state.
    pub fn install_opcode20(&mut self) {
        self.script_locked = true;
        self.stage_state = self.stage_state.wrapping_add(1);
    }
}
