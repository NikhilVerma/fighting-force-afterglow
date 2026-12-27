//! Shared typed host for Stage51 callback state and map identities.
use crate::{
    pc_level_data::StageMap,
    pc_script_gate_host::MapControlBindings,
    pc_stage51_gate::{Stage51Gate, Stage51GateEffect},
    pc_stage51_map_binding,
    pc_stage_control::PlayerGate,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage51Output {
    SetMapControl { record_index: usize, value: i16 },
    PlaySound { id: i32, volume: i32, pitch: i32 },
    UpdateDoorTextures { counters: [i32; 2] },
}
#[derive(Clone, Debug)]
pub struct Stage51Host {
    controller: Stage51Gate,
    bindings: MapControlBindings,
}
impl Stage51Host {
    pub fn from_map(map: &StageMap) -> Result<Self, String> {
        let slots = pc_stage51_map_binding::control_slots(
            map.collision_records.iter().map(|r| r.type_code),
        )?;
        Ok(Self {
            controller: Stage51Gate::default(),
            bindings: MapControlBindings::from_slot_records(map, &slots)?,
        })
    }
    pub fn controller(&self) -> &Stage51Gate {
        &self.controller
    }
    pub fn restore_controller(&mut self, state: Stage51Gate) {
        self.controller = state;
    }
    pub fn install_lock(&mut self) {
        self.controller.install_opcode8_lock();
    }
    /// Resolve every pointer identity before committing the next controller
    /// state. The consumer applies outputs in order before camera/scheduler.
    pub fn advance(
        &mut self,
        players: &PlayerGate,
        npcs: &[(i32, i16); 6],
    ) -> Result<Vec<Stage51Output>, String> {
        let mut next = self.controller.clone();
        let outputs =
            next.advance(players, npcs)
                .into_iter()
                .map(|effect| {
                    Ok(match effect {
                        Stage51GateEffect::SetMapControl { slot, value } => {
                            Stage51Output::SetMapControl {
                                record_index: self.bindings.record(slot).ok_or_else(|| {
                                    format!("Stage51 control slot {slot} is unbound")
                                })?,
                                value,
                            }
                        }
                        Stage51GateEffect::PlayDoorSound => Stage51Output::PlaySound {
                            id: 125,
                            volume: 255,
                            pitch: 5888,
                        },
                        Stage51GateEffect::UpdateDoorTextures { counters } => {
                            Stage51Output::UpdateDoorTextures { counters }
                        }
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
        self.controller = next;
        Ok(outputs)
    }
}
