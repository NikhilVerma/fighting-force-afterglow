//! Canonical Stage41/42 control state shared by scripts, objects and projection.
//! Source frame order: 0043b770, then 0043b000, then later 0042cce0.
use crate::{
    pc_script_command20::ScriptCommandState,
    pc_script_gate_host::{GateRequest, Opcode8GateController},
    pc_stage41_gate::{Stage41Gate, Stage41Surface, SurfaceSpan},
    pc_stage41_gate_object::{self, GateObject, GateObjectRuntime, GateObjectWorld},
    pc_stage_control::PlayerGate,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SurfaceSettings {
    pub alternate_resolution: bool,
    pub descriptor_group_base: i16,
    pub offsets: [i16; 4],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stage41Runtime {
    /// Single owner of stage state, script lock, counter, route and respawn data.
    pub world: GateObjectWorld,
    /// Must retain the original map object's update order.
    pub objects: Vec<GateObject>,
    pub countdown: i32,
    pub map_target_present: bool,
    pub surface: SurfaceSettings,
    /// Output of the stage callback, before this tick's object counter updates.
    pub projected_spans: [SurfaceSpan; 4],
}

impl Stage41Runtime {
    /// 00432990 reads the same route/count globals that 00407430 updates.
    /// Preserve unrelated predicate state while borrowing this canonical view.
    pub fn evaluate_exit(&mut self, predicate:&mut crate::pc_campaign_exit::CampaignExitState,
        player_count:i32, actors:[crate::pc_campaign_exit::ExitActor;2],
    ) -> Result<bool,String> {
        predicate.route=self.world.selected_side as u8;
        predicate.respawn_timer=self.world.respawn_count;
        let crossed=predicate.evaluate(self.world.campaign_index as usize,player_count,actors)?;
        self.world.selected_side=predicate.route as i8;
        self.world.respawn_count=predicate.respawn_timer;
        Ok(crossed)
    }
    pub fn new(world: GateObjectWorld, objects: Vec<GateObject>,
        countdown: i32, map_target_present: bool, surface: SurfaceSettings,
    ) -> Result<Self,String> {
        if !matches!(world.campaign_index,12|13) {
            return Err(format!("Stage41/42 control cannot own campaign index {}",world.campaign_index));
        }
        Ok(Self { world,objects,countdown,map_target_present,surface,
            projected_spans:[SurfaceSpan::default();4] })
    }

    pub fn install_state_increment_lock(&mut self) {
        let mut command = ScriptCommandState { stage_state:self.world.stage_state,
            script_locked:self.world.script_locked };
        command.install_opcode20();
        self.world.stage_state = command.stage_state;
        self.world.script_locked = command.script_locked;
    }

    pub fn advance_stage_callback(&mut self, players: &PlayerGate) -> Vec<GateRequest> {
        // This is a borrowed view of canonical state at a recovered function
        // boundary, not a second persistent copy of shared stage globals.
        let mut gate = Stage41Gate { stage_state:self.world.stage_state,
            script_locked:self.world.script_locked,countdown:self.countdown,
            map_target_present:self.map_target_present,
            surface:Stage41Surface { counter:self.world.surface_counter,
                alternate_resolution:self.surface.alternate_resolution,
                descriptor_group_base:self.surface.descriptor_group_base,offsets:self.surface.offsets },
            projected_spans:self.projected_spans };
        let requests = gate.advance_callback(players);
        self.world.stage_state = gate.stage_state;
        self.world.script_locked = gate.script_locked;
        self.countdown = gate.countdown;
        self.projected_spans = gate.projected_spans;
        requests
    }

    pub fn advance_objects<R:GateObjectRuntime>(&mut self, runtime:&mut R) -> Result<(),R::Error> {
        for object in &mut self.objects {
            pc_stage41_gate_object::tick(object,&mut self.world,runtime)?;
        }
        Ok(())
    }

    /// Recovered part of 00440d40. The caller runs camera and interpreter
    /// later, with the updated canonical world. Apply map writes in order.
    pub fn advance_control_frame<R:GateObjectRuntime>(&mut self, players:&PlayerGate,
        runtime:&mut R) -> Result<(),R::Error> {
        for effect in self.advance_stage_callback(players) {
            match effect {
                GateRequest::SetObjectControl {slot,value} => runtime.set_map_control(slot,value)?,
                GateRequest::PlaySound {id,volume,pitch} => { runtime.sound(id,volume,pitch)?; }
            }
        }
        self.advance_objects(runtime)
    }
}

impl Opcode8GateController for Stage41Runtime {
    fn install_opcode8_lock(&mut self)->Result<(),String> {
        self.world.script_locked=true;
        Ok(())
    }
    fn advance(&mut self,players:&PlayerGate)->Vec<GateRequest> {
        self.advance_stage_callback(players)
    }
    fn script_locked(&self)->bool { self.world.script_locked }
}
