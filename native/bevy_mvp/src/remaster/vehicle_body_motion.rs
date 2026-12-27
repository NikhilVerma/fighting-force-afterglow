//! Registered42/3F/40/43 updates borrowing actual body+following owners.
//! Numeric kernels are existing40BFF0/40C0C0 and40C430 translations.
use super::*;
use fighting_force_pc_core::{pc_vehicle_shell_motion::{ShellMotionState,ShellMotionWorld,UpdateKind},pc_stage_object_updates::{BouncingObject,tick_bouncing_object}};
pub(super) fn advance(prop:&mut Prop,exe:&[u8],effects:&mut WorldEffects,combat:&mut CombatDirector,sounds:&mut SoundCueQueue,run:&mut StageRun)->Result<(),String>{
 let pair=prop.vehicle_body.as_mut().ok_or("vehicle motion missing actual following row")?;
 match prop.model_id{
  0x42|0x3f|0x40=>{
   let mut state=ShellMotionState{model:prop.model_id,position:[prop.source_position.x,prop.bounce_y_fixed,prop.source_position.z],heading:prop.source_heading,
    roll_angle:prop.tilt_angle,pitch_angle:prop.roll_angle,pitch_target:prop.impact_ticks,roll_target:prop.smoke_ticks,
    phase:pair.body_phase,channel_plus_one:pair.body_channel_plus_one,sound_timer:pair.body_vertical_speed,following_heading:pair.following_heading};
   let mut globals=ShellMotionWorld{effect_flag:run.prop_effect_frames};
   let audio=effects.shell_motion(exe,&mut state,if prop.model_id==0x42{UpdateKind::Ordinary}else{UpdateKind::Broken},&mut globals,combat)?;
   prop.tilt_angle=state.roll_angle;prop.roll_angle=state.pitch_angle;prop.impact_ticks=state.pitch_target;prop.smoke_ticks=state.roll_target;
   pair.body_phase=state.phase;pair.body_channel_plus_one=state.channel_plus_one;pair.body_vertical_speed=state.sound_timer;
   run.prop_effect_frames=globals.effect_flag;
   for command in audio{match command{world_effects::ShellMotionAudioCommand::Stop{zero_based_handle}=>sounds.stop(zero_based_handle),world_effects::ShellMotionAudioCommand::Frequency{zero_based_handle,frequency}=>sounds.set_frequency(zero_based_handle,frequency as i32)}}
  }
  0x43=>{
   let speed=prop.traffic_speed.as_mut().ok_or("vehicle43 lacks canonical source+18 speed")?;
   let mut state=BouncingObject{x_fixed:prop.source_position.x,y_fixed:prop.bounce_y_fixed,heading:prop.source_heading,y_angle:prop.tilt_angle,bounces_left:prop.impact_ticks,horizontal_speed:*speed,vertical_speed:pair.body_vertical_speed};
   tick_bouncing_object(&mut state);
   prop.source_position.x=state.x_fixed;prop.bounce_y_fixed=state.y_fixed;prop.tilt_angle=state.y_angle;prop.impact_ticks=state.bounces_left;*speed=state.horizontal_speed;pair.body_vertical_speed=state.vertical_speed;
  }
  model=>return Err(format!("paired vehicle has unsupported update model{model:#x}")),
 }
 Ok(())
}
