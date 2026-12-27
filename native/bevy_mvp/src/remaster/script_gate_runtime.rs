//! Bevy owner for source script locks whose release belongs to a stage callback.
//! The interpreter remains in stage flow; this resource persists callback state.

use super::{game_audio::SoundCueQueue, world_collision::WorldCollision};
use crate::stage_catalog::StageId;
use bevy::prelude::Resource;
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository,
    pc_level_data::{self, StageMap},
    pc_script_gate_host::{stage31_gate_host, GateOutput, Opcode8GateHost},
    pc_stage51_host::{Stage51Host,Stage51Output},
    pc_stage31_gate::Stage31Gate,
    pc_stage_control::PlayerGate,
};
use std::path::Path;

#[derive(Clone, Debug)]
enum GateController {
    Stage31(Opcode8GateHost<Stage31Gate>),
    Stage51(Stage51Host),
}

impl GateController {
    fn install_lock(&mut self) -> Result<(), String> {
        match self {
            Self::Stage31(host) => host.install_lock(),
            Self::Stage51(host) => { host.install_lock(); Ok(()) },
        }
    }

    fn advance(&mut self, players: &PlayerGate, npcs: &[(i32,i16);6]) -> Result<Vec<GateOutput>, String> {
        match self {
            Self::Stage31(host) => host.advance(players),
            Self::Stage51(host) => Ok(host.advance(players,npcs)?.into_iter().filter_map(|effect|match effect {
                Stage51Output::SetMapControl {record_index,value} => Some(GateOutput::SetMapControl {record_index,value}),
                Stage51Output::PlaySound {id,volume,pitch} => Some(GateOutput::PlaySound {id,volume,pitch}),
                // Canonical counters remain in the snapshotted host and are
                // exposed to the pending Stage51 surface renderer, not recomputed.
                Stage51Output::UpdateDoorTextures {..} => None,
            }).collect()),
        }
    }

    fn script_locked(&self) -> bool {
        match self {
            Self::Stage31(host) => host.script_locked(),
            Self::Stage51(host) => host.controller().script_locked,
        }
    }

    fn source_stage_state(&self) -> i32 {
        match self {
            Self::Stage31(host) => i32::from(host.controller().phase),
            Self::Stage51(host) => host.controller().phase,
        }
    }
}

/// Clone this resource alongside StageRun for save/load. Reset restores the
/// source callback's initial phase; WorldCollision resets its map controls.
#[derive(Resource, Clone, Debug)]
pub struct ScriptGateRuntime {
    stage: StageId,
    initial: GateController,
    current: GateController,
    final_door_counter: i32,
}

impl ScriptGateRuntime {
    /// Source crossing target for the input-only developer route driver.
    pub fn next_crossing_z(&self) -> Option<i32> {
        match &self.current {
            GateController::Stage51(host) => host.controller().next_crossing_z(),
            _ => None,
        }
    }
    ///71's callback lock is owned by canonical cryo objects, not this
    ///Stage31/51 gate adapter. Require the constructed real owner explicitly.
    pub fn from_stage_with_cryo(repository:&AssetRepository,game_root:&Path,stage:&StageId,
        cryo:Option<&crate::cryo_chamber_host::CryoChamberRuntime>)->Result<Option<Self>,String>{
        if stage.as_str()=="71"{cryo.ok_or("Stage71 callback lock requires canonical CryoChamberRuntime")?;return Ok(None)}
        Self::from_stage(repository,game_root,stage)
    }
    pub fn from_stage(
        repository: &AssetRepository,
        game_root: &Path,
        stage: &StageId,
    ) -> Result<Option<Self>, String> {
        if !matches!(stage.as_str(), "31" | "51") {
            return match stage.as_str() {
                "41" | "71" => Err(format!(
                    "stage {} opcode-8 callback is not translated",
                    stage.as_str()
                )),
                _ => Ok(None),
            };
        }
        let exe = fighting_force_pc_core::pc_assets::installed_image(game_root)?;
        let mpd = repository.read_record(&stage.stage_wad(), &stage.terrain_record("MPD"))?;
        let model_table = stage
            .model_table_va()
            .ok_or_else(|| format!("stage {} has no PC model table", stage.as_str()))?;
        let map = pc_level_data::stage_map_with_model_table(
            &exe,
            &mpd.region[..mpd.declared_len],
            model_table,
        )?;
        Self::from_map(stage, &map)
    }

    pub fn from_map(stage: &StageId, map: &StageMap) -> Result<Option<Self>, String> {
        let current = match stage.as_str() {
            "31" => GateController::Stage31(stage31_gate_host(map)?),
            "51" => GateController::Stage51(Stage51Host::from_map(map)?),
            "41" | "71" => {
                return Err(format!(
                    "stage {} opcode-8 callback is not translated",
                    stage.as_str()
                ))
            }
            _ => return Ok(None),
        };
        Ok(Some(Self {
            stage: stage.clone(),
            initial: current.clone(),
            current,
            final_door_counter: 0,
        }))
    }

    pub fn reset(&mut self) {
        self.current.clone_from(&self.initial);
        self.final_door_counter = 0;
    }

    pub fn script_locked(&self) -> bool {
        self.current.script_locked()
    }

    /// PC DAT_00c5a6c0, used by stage camera and other callbacks.
    pub fn source_stage_state(&self) -> i32 {
        self.current.source_stage_state()
    }

    /// Source 00c63e80 is also read by the sliding-door draw callbacks.
    pub fn final_door_counter(&self) -> i32 { self.final_door_counter }

    /// Exact retainedC6F980 identity, shared with the existing map owner.
    pub(crate) fn validate_stage31_control(&self,collision:&WorldCollision)->Result<(),String>{
        if self.stage.as_str()!="31"||collision.stage_id()!=&self.stage||!matches!(self.current,GateController::Stage31(_)){
            return Err("Stage31 control requires its actual script/map owner".into())
        }
        let record=collision.exit_control_record().ok_or("Stage31 final door has no source exit pointer")?;
        if !collision.has_map_control_record(record){return Err("Stage31 final door points outside live map".into())}Ok(())
    }
    pub(crate) fn advance_final_door(&mut self,final_wave:bool,collision:&mut WorldCollision)->Result<(),String>{
        self.validate_stage31_control(collision)?;
        if fighting_force_pc_core::pc_stage31_gate::advance_final_door(&mut self.final_door_counter,final_wave){
            collision.set_map_control(collision.exit_control_record().expect("validated source exit"),0)?;
        }Ok(())
    }

    /// Canonical counter view for the pending Stage51 texture renderer.
    pub fn proximity_door_counters(&self) -> Option<[i32;2]> {
        match &self.current {
            GateController::Stage51(host) => Some(host.controller().door_counters),
            _ => None,
        }
    }

    pub fn door_motion_counter(&self) -> u8 {
        match &self.current {
            GateController::Stage31(host) => host.controller().delay,
            GateController::Stage51(host) => host.controller().door_counters[0] as u8,
        }
    }


    /// Called when 0042cce0 reads a verified opcode-8 event header.
    pub fn install_lock(&mut self, command: super::content::ScriptLock) -> Result<(), String> {
        if command != super::content::ScriptLock::Callback {
            return Err(format!("stage {} callback cannot install {command:?}", self.stage.as_str()));
        }
        self.current.install_lock()
    }

    /// Call before the event interpreter. Validate every map record before
    /// committing callback state or any world/audio effect.
    pub fn advance(
        &mut self,
        players: &PlayerGate,
        npcs: &[(i32,i16);6],
        collision: &mut WorldCollision,
        sounds: &mut SoundCueQueue,
    ) -> Result<Vec<GateOutput>, String> {
        if collision.stage_id() != &self.stage {
            return Err(format!(
                "stage {} gate cannot change stage {} collision",
                self.stage.as_str(),
                collision.stage_id().as_str(),
            ));
        }
        let mut next = self.current.clone();
        let outputs = next.advance(players,npcs)?;
        for effect in &outputs {
            if let GateOutput::SetMapControl { record_index, .. } = effect {
                if !collision.has_map_control_record(*record_index) {
                    return Err(format!(
                        "stage {} gate map record {record_index} is missing",
                        self.stage.as_str(),
                    ));
                }
            }
        }
        for effect in &outputs {
            match *effect {
                GateOutput::SetMapControl {
                    record_index,
                    value,
                } => {
                    collision.set_map_control(record_index, value)?;
                }
                GateOutput::PlaySound { id, volume, pitch } => sounds.push(id, volume, pitch),
            }
        }
        self.current = next;
        Ok(outputs)
    }
}

/// Stage callback runs after actors and before camera/script scheduling.
pub fn advance_callback(
    host: Option<bevy::prelude::ResMut<ScriptGateRuntime>>,
    player: crate::stage_flow::StagePlayers,
    actors: bevy::prelude::Query<(&super::game::ActorSlot,&super::game::Body,&super::game::Fighter), bevy::prelude::Without<super::game::Player>>,
    mut collision: bevy::prelude::ResMut<WorldCollision>,
    mut sounds: bevy::prelude::ResMut<SoundCueQueue>,
    run: bevy::prelude::Res<super::stage_flow::StageRun>,
    mut telemetry: bevy::prelude::ResMut<super::telemetry::Telemetry>,
) {
    let Some(mut host) = host else { return };
    let players = match player.gate() {
        Ok(rows) => rows,
        Err(error) => { bevy::log::error!("Script gate missing player data: {error}"); return; }
    };
    //43B770 tests48 before increment and reasserts the actual map control0
    //thereafter. Opcode2's earlier immediate opening is a separate write.
    //The supplied31 stream ends−1 (no2/10), so its normal flag stays false.
    if host.stage.as_str()=="31" {
        host.advance_final_door(run.exit_barrier_open(),&mut collision).expect("validated Stage31 final door");
    }
    let mut npcs=[(0,0);6];
    for (slot,body,fighter) in &actors {
        if let Some(index)=usize::from(slot.0).checked_sub(2).filter(|index|*index<6) {
            npcs[index]=(body.source_position.z,fighter.health as i16);
        }
    }
    let before = (host.source_stage_state(), host.script_locked());
    let effects = host.advance(&players, &npcs, &mut collision, &mut sounds)
        .expect("validated stage gate callback");
    let after = (host.source_stage_state(), host.script_locked());
    if before != after || !effects.is_empty() {
        telemetry.record_event(run.ticks + 1, "script_gate_callback",
            &format!("state {before:?} -> {after:?}; effects {effects:?}"));
    }
}

pub fn reset_callback(host: Option<bevy::prelude::ResMut<ScriptGateRuntime>>, run: bevy::prelude::Res<super::game::StageRun>) {
    // Entering Playing can resume a restored snapshot, not just start a stage.
    if !run.started && let Some(mut host) = host { host.reset(); }
}

#[path="script_gate_checkpoint.rs"]
mod checkpoint;
pub(crate) use checkpoint::ScriptGateSnapshot;
