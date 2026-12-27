//! Stage 41/42 opcode-8 gate and moving surface in PC `0043b770`/`0044c740`.
//!
//! The stage callback owns the lock release. Other callbacks own the surface
//! counter and offsets. Supply their current values at callback entry;
//! this frame's object updates run afterward in 00440d40.

use crate::pc_script_gate_host::{GateRequest, Opcode8GateController};
use crate::pc_stage_control::PlayerGate;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SurfaceSpan {
    pub near: f32,
    pub far: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage41Surface {
    /// `00c63e80`, advanced by other Stage 41 actor/object callbacks.
    pub counter: i32,
    /// Nonzero `0060c4f8` selects half counter and span 15/256.
    pub alternate_resolution: bool,
    /// `00c6d1cc`: OBJECT.PDT group70 descriptor base (not a mesh index).
    pub descriptor_group_base: i16,
    /// Four signed offsets at `00c73cc0`.
    pub offsets: [i16; 4],
}

impl Default for Stage41Surface {
    fn default() -> Self {
        Self { counter: 0, alternate_resolution: false, descriptor_group_base: 0, offsets: [0; 4] }
    }
}

impl Stage41Surface {
    /// `0044c740` writes four near/far float pairs into the selected mesh.
    pub fn spans(self) -> [SurfaceSpan; 4] {
        let counter = if self.alternate_resolution { self.counter >> 1 } else { self.counter };
        let extent = if self.alternate_resolution { 15.0_f32 } else { 31.0_f32 } * (1.0 / 256.0);
        self.offsets.map(|offset| {
            let near = counter.wrapping_add(i32::from(offset)) as f32 * (1.0 / 256.0);
            SurfaceSpan { near, far: near + extent }
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stage41Gate {
    /// `00c5a6c0`: zero until this gate releases, then one.
    pub stage_state: i32,
    /// `00c5b56c`, installed by opcode 8 in `0042cce0`.
    pub script_locked: bool,
    /// Positive `00c5de58` decrements before the stage branch.
    pub countdown: i32,
    /// Whether pointer slot 2 (`00c6f988`) is bound to a map record.
    pub map_target_present: bool,
    pub surface: Stage41Surface,
    pub projected_spans: [SurfaceSpan; 4],
}

impl Stage41Gate {
    /// One `0043b770` invocation for campaign index 12 or 13. Geometry is
    /// projected even when the script remains locked or its map pointer is
    /// absent. The returned request is a write to pointer slot 2, not a
    /// guessed raw MPD record index.
    pub fn advance_callback(&mut self, players: &PlayerGate) -> Vec<GateRequest> {
        if self.countdown > 0 {
            self.countdown -= 1;
        }
        let mut effects = Vec::new();
        if self.script_locked && self.stage_state == 0 && players.crossed_z(0)
            && self.map_target_present
        {
            effects.push(GateRequest::SetObjectControl { slot: 2, value: 3 });
            self.stage_state = self.stage_state.wrapping_add(1);
            self.script_locked = false;
        }
        self.projected_spans = self.surface.spans();
        effects
    }
}

impl Opcode8GateController for Stage41Gate {
    fn install_opcode8_lock(&mut self) -> Result<(), String> {
        // `0042cce0` assigns one without checking the current stage state.
        self.script_locked = true;
        Ok(())
    }

    fn advance(&mut self, players: &PlayerGate) -> Vec<GateRequest> {
        self.advance_callback(players)
    }

    fn script_locked(&self) -> bool {
        self.script_locked
    }
}
