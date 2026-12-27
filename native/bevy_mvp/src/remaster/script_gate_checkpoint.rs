//!Mutable gate controller state, restored only onto a source-prepared host.
use super::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ScriptGateSnapshot {
    stage: String,
    initial: ControllerSnapshot,
    current: ControllerSnapshot,
    final_door_counter: i32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum ControllerSnapshot {
    Stage31 {
        phase: u8,
        delay: u8,
        script_locked: bool,
    },
    Stage51 {
        phase: i32,
        script_locked: bool,
        door_counters: [i32; 2],
    },
}
impl ControllerSnapshot {
    fn capture(controller: &GateController) -> Self {
        match controller {
            GateController::Stage31(host) => {
                let s = host.controller();
                Self::Stage31 {
                    phase: s.phase,
                    delay: s.delay,
                    script_locked: s.script_locked,
                }
            }
            GateController::Stage51(host) => {
                let s = host.controller();
                Self::Stage51 {
                    phase: s.phase,
                    script_locked: s.script_locked,
                    door_counters: s.door_counters,
                }
            }
        }
    }
    fn install(self, controller: &mut GateController) -> Result<(), String> {
        match (self, controller) {
            (
                Self::Stage31 {
                    phase,
                    delay,
                    script_locked,
                },
                GateController::Stage31(host),
            ) => host.restore_controller(Stage31Gate {
                phase,
                delay,
                script_locked,
            }),
            (
                Self::Stage51 {
                    phase,
                    script_locked,
                    door_counters,
                },
                GateController::Stage51(host),
            ) => host.restore_controller(fighting_force_pc_core::pc_stage51_gate::Stage51Gate {
                phase,
                script_locked,
                door_counters,
            }),
            _ => {
                return Err("saved gate controller kind differs from source-prepared owner".into());
            }
        }
        Ok(())
    }
}
impl ScriptGateRuntime {
    pub(crate) fn checkpoint_value(&self) -> ScriptGateSnapshot {
        ScriptGateSnapshot {
            stage: self.stage.as_str().to_owned(),
            initial: ControllerSnapshot::capture(&self.initial),
            current: ControllerSnapshot::capture(&self.current),
            final_door_counter: self.final_door_counter,
        }
    }
    ///The caller must first validate the enclosing stage content descriptor.
    ///Map pointer bindings are retained from that prepared source, never read from disk.
    pub(crate) fn with_checkpoint_value(&self, saved: ScriptGateSnapshot) -> Result<Self, String> {
        if self.stage.as_str() != saved.stage
            || ControllerSnapshot::capture(&self.initial) != saved.initial
        {
            return Err(
                "saved script gate differs from source-prepared stage/initial state".into(),
            );
        }
        let mut restored = self.clone();
        saved.current.install(&mut restored.current)?;
        restored.final_door_counter = saved.final_door_counter;
        Ok(restored)
    }
}

