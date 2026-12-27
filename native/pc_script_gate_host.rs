//! Shared boundary between PC script locks, stage callbacks, and map controls.
//!
//! `0042cce0` installs opcode-8 locks. A stage callback such as `0043b770`
//! releases one after position/object work. Renderers and collision systems
//! consume typed record indices rather than original process pointers.

use crate::{
    pc_level_data::StageMap,
    pc_stage31_gate::{Stage31Gate, Stage31GateEffect},
    pc_stage_control::PlayerGate,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GateRequest {
    SetObjectControl { slot: usize, value: i16 },
    PlaySound { id: i32, volume: i32, pitch: i32 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GateOutput {
    SetMapControl { record_index: usize, value: i16 },
    PlaySound { id: i32, volume: i32, pitch: i32 },
}

/// One stage callback can own several opcode-8 events. The PC interpreter
/// remains the event scheduler; a controller advances before it each tick.
pub trait Opcode8GateController {
    fn install_opcode8_lock(&mut self) -> Result<(), String>;
    fn advance(&mut self, players: &PlayerGate) -> Vec<GateRequest>;
    fn script_locked(&self) -> bool;
}

impl Opcode8GateController for Stage31Gate {
    fn install_opcode8_lock(&mut self) -> Result<(), String> {
        Stage31Gate::install_opcode8_lock(self)
    }

    fn advance(&mut self, players: &PlayerGate) -> Vec<GateRequest> {
        Stage31Gate::advance(self, players)
            .into_iter()
            .map(|effect| match effect {
                Stage31GateEffect::SetObjectControl { slot, value } => {
                    GateRequest::SetObjectControl { slot, value }
                }
                Stage31GateEffect::PlaySound { id, volume, pitch } => {
                    GateRequest::PlaySound { id, volume, pitch }
                }
            })
            .collect()
    }

    fn script_locked(&self) -> bool {
        self.script_locked
    }
}

/// The source pointer table addresses MPD collision records. One stage's
/// content identifies which raw MPD type filled each pointer slot. Reject a
/// missing or ambiguous type before a gameplay route can install a lock.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MapControlBindings {
    records: Vec<Option<usize>>,
}

impl MapControlBindings {
    pub fn from_unique_mpd_types(
        map: &StageMap,
        slot_types: &[(usize, u8)],
    ) -> Result<Self, String> {
        let mut records =
            vec![None; slot_types.iter().map(|(slot, _)| *slot).max().unwrap_or(0) + 1];
        for &(slot, type_code) in slot_types {
            if records[slot].is_some() {
                return Err(format!("map control pointer slot {slot} appears twice"));
            }
            let mut matching = map
                .collision_records
                .iter()
                .enumerate()
                .filter(|(_, record)| record.type_code == type_code);
            let Some((index, _)) = matching.next() else {
                return Err(format!(
                    "map control pointer slot {slot} has no MPD type {type_code:#x}"
                ));
            };
            if matching.next().is_some() {
                return Err(format!(
                    "map control pointer slot {slot} has multiple MPD type {type_code:#x} records"
                ));
            }
            records[slot] = Some(index);
        }
        Ok(Self { records })
    }

    /// Bind source-resolved pointer writes without assuming unique MPD types.
    /// A loader-specific resolver owns overwrite order; this boundary validates
    /// the resulting collision indices before gameplay can write them.
    pub fn from_slot_records(map: &StageMap, slots: &[(usize, usize)]) -> Result<Self, String> {
        let mut records = vec![None; slots.iter().map(|(slot, _)| *slot).max().unwrap_or(0) + 1];
        for &(slot, index) in slots {
            if index >= map.collision_records.len() {
                return Err(format!("map control slot {slot} refers to missing collision row {index}"));
            }
            if records[slot].replace(index).is_some() {
                return Err(format!("map control pointer slot {slot} appears twice"));
            }
        }
        Ok(Self { records })
    }

    pub fn record(&self, slot: usize) -> Option<usize> {
        self.records.get(slot).copied().flatten()
    }
}

/// Content from the Stage 31 branch of `00431ba0`: the raw MPD types that
/// fill collision-pointer slots 1..6 used by `0043b770`.
pub const STAGE31_CONTROL_SLOT_TYPES: [(usize, u8); 6] = [
    (1, 0x13),
    (2, 0x14),
    (3, 0x15),
    (4, 0x16),
    (5, 0x1b),
    (6, 0x1c),
];

#[derive(Clone, Debug)]
pub struct Opcode8GateHost<C> {
    controller: C,
    bindings: MapControlBindings,
}

impl<C: Opcode8GateController + Clone> Opcode8GateHost<C> {
    pub fn new(controller: C, bindings: MapControlBindings) -> Self {
        Self {
            controller,
            bindings,
        }
    }

    pub fn install_lock(&mut self) -> Result<(), String> {
        let mut next = self.controller.clone();
        next.install_opcode8_lock()?;
        self.controller = next;
        Ok(())
    }

    pub fn script_locked(&self) -> bool {
        self.controller.script_locked()
    }

    pub fn controller(&self) -> &C {
        &self.controller
    }

    ///Restore a captured controller while retaining validated source bindings.
    pub fn restore_controller(&mut self, state: C) {
        self.controller = state;
    }

    pub fn advance(&mut self, players: &PlayerGate) -> Result<Vec<GateOutput>, String> {
        let mut next = self.controller.clone();
        let outputs = next
            .advance(players)
            .into_iter()
            .map(|request| match request {
                GateRequest::SetObjectControl { slot, value } => {
                    let record_index = self.bindings.record(slot).ok_or_else(|| {
                        format!("script gate requested unbound object slot {slot}")
                    })?;
                    Ok(GateOutput::SetMapControl {
                        record_index,
                        value,
                    })
                }
                GateRequest::PlaySound { id, volume, pitch } => {
                    Ok(GateOutput::PlaySound { id, volume, pitch })
                }
            })
            .collect::<Result<Vec<_>, String>>()?;
        self.controller = next;
        Ok(outputs)
    }
}

/// Compose the PC-verified Stage 31 controller with the six source MPD
/// pointer bindings. The scheduling and effect application stay with the
/// shared game host.
pub fn stage31_gate_host(map: &StageMap) -> Result<Opcode8GateHost<Stage31Gate>, String> {
    let bindings = MapControlBindings::from_unique_mpd_types(map, &STAGE31_CONTROL_SLOT_TYPES)?;
    Ok(Opcode8GateHost::new(Stage31Gate::default(), bindings))
}

/// Stage41's ordered source loader, distinct from Stage31's type bindings.
/// Initial shared state is supplied by the campaign owner, including carried
/// acceleration, selected-side and countdown values; no defaults are invented.
pub fn stage41_gate_host(map: &StageMap, mut controller: crate::pc_stage41_runtime::Stage41Runtime)
    -> Result<Opcode8GateHost<crate::pc_stage41_runtime::Stage41Runtime>, String> {
    if controller.world.campaign_index != 12 {
        return Err("Stage41 map resolver requires campaign index12".into());
    }
    let record = crate::pc_stage41_map_binding::slot_two_record(
        map.collision_records.iter().map(|record| record.type_code))?;
    let bindings = MapControlBindings::from_slot_records(map, &[(2, record)])?;
    controller.map_target_present = true;
    Ok(Opcode8GateHost::new(controller, bindings))
}
