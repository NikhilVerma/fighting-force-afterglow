//! Ordinary event locks in PC 0042cce0, before the three-word spawn header.
//! Keep the command identity: stage callbacks release different locks even
//! when the immediate state writes happen to match.
use crate::pc_script_command20::ScriptCommandState;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScriptLock {
    /// Opcode 3 outside campaign index 6; that index uses a separate timer.
    Crossing,
    /// Opcode 4.
    SetStageState,
    /// Opcode 6, released by the moving-hall callback.
    Hall,
    /// Opcode 8, released by the stage callback without assigning state.
    Callback,
    /// Opcode10: locks the script and marks the final wave, without starting
    /// opcode2's separate completion clock or changing the stage state.
    FinalWave,
    /// Opcode 20, used by moving vehicles and subway control.
    AdvanceStageState,
}

impl ScriptLock {
    /// Decode only these verified, ordinary-header commands. Completion,
    /// timed resets and object-producing commands have other side effects.
    pub fn from_opcode(opcode: i16) -> Option<Self> {
        match opcode {
            3 => Some(Self::Crossing),
            4 => Some(Self::SetStageState),
            6 => Some(Self::Hall),
            8 => Some(Self::Callback),
            10 => Some(Self::FinalWave),
            20 => Some(Self::AdvanceStageState),
            _ => None,
        }
    }

    pub fn final_wave_after(self, current: bool) -> bool {
        current || self == Self::FinalWave
    }

    /// 0042cdae/0042ce0f, 0042ce26, 0042ce48 and 0042cf51.
    /// The campaign-index-six opcode-3 timer is deliberately handled by its
    /// separate host, before constructing an ordinary Crossing lock.
    pub fn install(self, state: &mut ScriptCommandState) {
        if self == Self::AdvanceStageState {
            state.install_opcode20();
            return;
        }
        state.script_locked = true;
        if matches!(self, Self::Crossing | Self::SetStageState) {
            state.stage_state = 1;
        }
    }
}
