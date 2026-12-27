//! Stage66 crossing state shared by scheduler, camera and collision.
//! No second per-stage resource: existing snapshotted StageRun owns phase/lock.
use bevy::prelude::*;
use crate::{content::{ScriptLock,StageBlueprint},game::{ActorSlot,Body,Fighter,Player,StageRun},world_collision::WorldCollision};
use fighting_force_pc_core::{pc_script_command20::ScriptCommandState,pc_stage_control::PlayerGate,pc_stage66_crossing};

pub(crate) fn install(run:&mut StageRun,command:ScriptLock)->Result<(),String> {
    if command!=ScriptLock::Crossing {return Err("Stage66 script must install its authored opcode3 crossing".into());}
    let mut state=ScriptCommandState{stage_state:run.scripted_sequence.state.stage_phase,script_locked:run.scripted_sequence.state.script_locked};
    command.install(&mut state);
    run.scripted_sequence.state.stage_phase=state.stage_state;
    run.scripted_sequence.state.script_locked=state.script_locked;
    Ok(())
}

pub(crate) fn advance(
    stage:Res<StageBlueprint>,mut run:ResMut<StageRun>,mut collision:ResMut<WorldCollision>,
    players:Query<(&ActorSlot,&Body,&Fighter),With<Player>>,
) {
    if stage.stage_id.as_str()!="66" || !run.started {return;}
    let mut gate=PlayerGate{player_count:0,positions:[(0,0);2],health:[0;2]};
    for (slot,body,fighter) in &players {
        let index=usize::from(slot.0);
        if index>=2 {error!("Stage66 player occupies nonplayer source slot{}",slot.0);return;}
        gate.player_count+=1;
        gate.positions[index]=(body.source_position.x,body.source_position.z);
        gate.health[index]=fighter.health as i16;
    }
    let mut state=ScriptCommandState{stage_state:run.scripted_sequence.state.stage_phase,script_locked:run.scripted_sequence.state.script_locked};
    let result=(||->Result<(),String>{
        if let Some(control)=pc_stage66_crossing::advance(&mut state,&gate)? {
            collision.set_crossing_control(control)?;
            run.scripted_sequence.state.stage_phase=state.stage_state;
            run.scripted_sequence.state.script_locked=state.script_locked;
        }
        Ok(())
    })();
    if let Err(error)=result {error!("Stage66 source crossing: {error}");}
}


