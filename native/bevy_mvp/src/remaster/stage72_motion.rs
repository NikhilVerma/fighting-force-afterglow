//! Stage72 shared environment motion. The scheduler retains sole phase/clock
//! ownership; combat retains sole RNG ownership. Root registers the source
//! ordering after fighter motion and before map/item callbacks.
use bevy::prelude::*;
use fighting_force_pc_core::pc_stage72_motion::{self,Stage72Motion};
use crate::{content::StageBlueprint,enemy_combat::CombatDirector,game_audio::SoundCueQueue,
    stage_flow::{StageRun,StageProgress}};

#[derive(Resource,Clone,Copy,Debug,Default,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stage72MotionHost {
    #[serde(with="MotionCheckpoint")]
    pub motion: Stage72Motion,
    ///Actual signed-short952370 write. No reader/decrement has been found;
    ///do not substitute prop_shake(C6D2AC) or invent a countdown consumer.
    pub ambient_countdown: i16,
}

pub fn reset(run:Res<StageRun>,mut host:ResMut<Stage72MotionHost>) {
    if !run.started {*host=Stage72MotionHost::default();}
}

pub fn advance_stage72_motion(stage:Res<StageBlueprint>,run:Res<StageRun>,
    mut host:ResMut<Stage72MotionHost>,mut combat:ResMut<CombatDirector>,
    mut sounds:ResMut<SoundCueQueue>) {
    if stage.stage_id.as_str()!="72" {return;}
    let tick=run.ticks.wrapping_add(1) as i32;
    host.advance_boundary(tick,run.scripted_sequence.state.stage_phase,&mut combat,&mut sounds);
}

impl Stage72MotionHost {
    fn advance_boundary(&mut self,tick:i32,phase:i32,combat:&mut CombatDirector,sounds:&mut SoundCueQueue) {
        let effects=self.motion.advance_with(tick,phase,||combat.shared_random_word());
        if let Some(sound)=effects.sound {sounds.push_request(sound);}
        if let Some(value)=effects.impact_countdown {self.ambient_countdown=value;}
    }
}

///Call immediately after the Stage72 script interpreter step, including its
///zero-spawn opcode3, not behind a player-position or enemy-health predicate.
///Already-active completion remains owned by the existing exit-frame service.
pub fn begin_source_completion(run:&mut StageRun)->bool {
    let counter=match run.progress {
        StageProgress::Finishing{elapsed,..}=>i32::from(elapsed),
        StageProgress::ClearRequested{..}=>1,
        _=>0,
    };
    if !pc_stage72_motion::source_completion_requested(
        run.scripted_sequence.state.stage_phase,counter) {return false;}
    //The source phase branch sets ONLY C6BF18=1, not the exit-map barrier.
    run.progress=StageProgress::Finishing{elapsed:1,exit_open:false};
    true
}



#[derive(serde::Serialize,serde::Deserialize)]
#[serde(remote="Stage72Motion",deny_unknown_fields)]
struct MotionCheckpoint { speed:i32,environment_offset:i32,accumulated_travel:i32 }

