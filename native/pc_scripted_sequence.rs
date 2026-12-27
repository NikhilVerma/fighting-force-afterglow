//! Sequence command state from PC0042cce0, before its common spawn header.
use crate::{
    pc_scene_static_initializer::SourceSceneObject,
    pc_scripted_object_commands::{activate_army_trucks, activate_helicopter, SequenceSound},
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ScriptedSequenceState {
    pub active: bool,
    pub timer: i32,
    pub script_locked: bool,
    pub pitch_override: i32,
    pub stage_phase: i32,
    pub flight_target: [i16; 2],
    pub camera_point: [i32; 2],
    /// Source command16's third word; its motion meaning remains unresolved.
    pub flight_parameter: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SequenceCommand {
    HelicopterApproach {
        target: [i16; 2],
        parameter: Option<i16>,
    },
    HelicopterRetarget {
        target: [i16; 2],
    },
    TruckDeparture,
}
impl SequenceCommand {
    pub fn from_pc(opcode: i16, prefix: &[i16]) -> Result<Self, String> {
        match (opcode, prefix) {
            (11, [x, z]) => Ok(Self::HelicopterApproach {
                target: [*x, *z],
                parameter: None,
            }),
            (16, [x, z, p]) => Ok(Self::HelicopterApproach {
                target: [*x, *z],
                parameter: Some(*p),
            }),
            (12, [x, z]) => Ok(Self::HelicopterRetarget { target: [*x, *z] }),
            (14, []) => Ok(Self::TruckDeparture),
            _ => Err(format!(
                "unsupported sequence opcode/prefix {opcode}/{prefix:?}"
            )),
        }
    }
}
impl ScriptedSequenceState {
    ///0042d536 runs only AFTER all ordinary actor initialization and poses.
    ///The scheduler retires this initialized actor without crediting a kill.
    pub fn retire_initialized_spawn(&self, retained_truck_model: Option<i32>) -> bool {
        self.active && self.stage_phase == 1 && retained_truck_model == Some(0x30e)
    }
    ///0042cce0 resolves the current sequence origin immediately before actor
    ///allocation. Shift/add wrap as signed PC dwords, even at map extremes.
    pub fn resolve_spawn_position(&self, local_fixed: [i32; 2]) -> [i32; 2] {
        if self.active {
            std::array::from_fn(|axis| local_fixed[axis].wrapping_add(self.camera_point[axis].wrapping_shl(16)))
        } else { local_fixed }
    }
    ///0043b770 advances this timer before object callbacks, without unlocking.
    pub fn advance_timer(&mut self) {
        if self.timer > 0 {
            self.timer -= 1;
        }
    }
    /// Caller owns interpreter admission, header/spawn handling and frame order.
    pub fn apply(
        &mut self,
        command: SequenceCommand,
        objects: &mut [SourceSceneObject],
        helicopter: Option<usize>,
    ) -> Result<Vec<SequenceSound>, String> {
        // Validate the source-required identity before committing state.
        if matches!(command, SequenceCommand::HelicopterApproach { .. }) && helicopter.is_none() {
            return Err("helicopter approach requires a registered object".into());
        }
        if !matches!(command, SequenceCommand::TruckDeparture)
            && helicopter.is_some_and(|index| index >= objects.len())
        {
            return Err("sequence helicopter index is outside object collection".into());
        }
        match command {
            SequenceCommand::HelicopterApproach { target, parameter } => {
                activate_helicopter(objects, helicopter)?;
                self.pitch_override = 0x400;
                self.active = true;
                self.timer = 240;
                self.script_locked = true;
                self.flight_target = target;
                if let Some(value) = parameter {
                    self.flight_parameter = i32::from(value);
                } else {
                    self.stage_phase = 2;
                }
                objects[helicopter.expect("validated helicopter")]
                    .position
                    .y = -0x0300_0000;
                Ok(vec![])
            }
            SequenceCommand::HelicopterRetarget { target } => {
                activate_helicopter(objects, helicopter)?;
                self.flight_target = target;
                self.active = false;
                self.camera_point = [0; 2];
                Ok(vec![])
            }
            SequenceCommand::TruckDeparture => {
                self.active = true;
                self.timer = 240;
                self.script_locked = true;
                Ok(activate_army_trucks(objects))
            }
        }
    }
}
