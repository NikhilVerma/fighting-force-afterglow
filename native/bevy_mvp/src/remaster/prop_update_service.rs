//! Single registered static-object callbacks borrowing their actual Prop owner.
//! Existing batch wrappers remain scheduled; these APIs do not activate global order.
use super::*;
use fighting_force_pc_core::{pc_broken_pipe::BrokenPipe, pc_item_update_registry::callback_address};
#[path = "broken_pipe_update.rs"]
mod broken_pipe_update;
pub(super) fn is_gate_callback(model:i32)->Result<bool,String>{Ok(matches!(callback_address(model)?,Some(0x40b820|0x40bab0|0x40be60)))}
pub(super) fn gate(prop:&mut Prop,sounds:&mut SoundCueQueue,effects:&mut WorldEffects,combat:&mut CombatDirector)->Result<(),String>{
 if !is_gate_callback(prop.model_id)?{return Err(format!("unsupported gate callback for model{:x}",prop.model_id))}
        let Prop { model_id, source_position, source_mpd_offset, gate_motion, .. } = prop;
        let motion = gate_motion.as_mut().ok_or("gate callback lacks canonical GateMotion")?;
        let hit_timer_before = motion.hit_timer;
        let (debris, first_sound) = motion.advance(*model_id, source_position);
        if *model_id == 0x7c && hit_timer_before > 0 {
            info!(
                "PC panel motion MPD {:#x}: timer {} x={} z={}",
                source_mpd_offset, motion.hit_timer,
                source_position.x >> 16, source_position.z >> 16,
            );
        }
        if first_sound {
            sounds.push(0x75, 0xff, 0x1800);
        }
        if debris {
            effects.gate_debris([source_position.x, source_position.z],combat)?;
        }
 Ok(())
}

pub(super) fn is_motion_callback(model:i32)->Result<bool,String>{Ok(matches!(callback_address(model)?,Some(0x40bff0|0x40c0c0|0x40c430|0x40c3d0|0x40bd30|0x40bda0|0x40ce00|0x40ced0)))}
pub(super) fn motion(prop:&mut Prop,collision:&mut WorldCollision,effects:&mut WorldEffects,combat:&mut CombatDirector,sounds:&mut SoundCueQueue,run:&mut StageRun,camera:crate::camera_heading::CameraPose)->Result<(),String>{
 use fighting_force_pc_core::pc_prop_motion::{callback_for_model,PropMotionState};
 if !is_motion_callback(prop.model_id)?{return Err(format!("unsupported motion callback for model{:x}",prop.model_id))}
        if callback_address(prop.model_id)?.is_some_and(BrokenPipe::is_callback) {
            return broken_pipe_update::advance(prop, collision.executable(), camera,
                run.ticks.wrapping_add(1) as u32, effects, combat, sounds);
        }
        if prop.car_frame.is_some(){
            car_frame_motion::advance(prop,collision.executable(),effects,combat,sounds,run)?;
            return Ok(());
        }
        if prop.vehicle_body.is_some() {
            vehicle_body_motion::advance(prop,collision.executable(),effects,combat,sounds,run)?;
            return Ok(());
        }
        if prop.model_id == 0x64 {
            // 00418f00 selects 0040c3d0: borrow the actual wreck fields.
            let Prop { bounce_y_fixed, car_wreck, tilt_angle, roll_angle, impact_ticks, .. } = prop;
            if let Some(wreck) = car_wreck.as_mut() {
                fighting_force_pc_core::pc_car_wreck_motion::advance(
                    fighting_force_pc_core::pc_car_wreck_motion::WreckMotion {
                        height: bounce_y_fixed, vertical_speed: &mut wreck.vertical_speed,
                        tilt: tilt_angle, roll: roll_angle, spinning: impact_ticks,
                    },
                );
            } else {
                return Err("model64 prop lacks its canonical CarWreckState".into());
            }
            return Ok(());
        }
        if let Some(mut state) = prop.shell_motion_state() {
            use fighting_force_pc_core::pc_vehicle_shell_motion::{update_for_model,ShellMotionWorld};
            if let Some(kind) = update_for_model(state.model) {
                let mut world = ShellMotionWorld { effect_flag: run.prop_effect_frames };
                let audio = effects.shell_motion(collision.executable(),&mut state,kind,&mut world,combat)
                    ?;
                prop.apply_shell_motion(state); run.prop_effect_frames = world.effect_flag;
                for command in audio {
                    match command {
                        world_effects::ShellMotionAudioCommand::Stop { zero_based_handle } =>
                            sounds.stop(zero_based_handle),
                        world_effects::ShellMotionAudioCommand::Frequency { zero_based_handle, frequency } =>
                            sounds.set_frequency(zero_based_handle, frequency as i32),
                    }
                }
                let heading = prop.source_heading;
                let position = prop.source_position;
                let order = prop.collision_order; let code = prop.collision_code;
                if let ContactShape::OrientedRectangle { half,sine,cosine,.. } = &mut prop.attack_shape {
                    let index = (heading as u16 >> 5) as usize;
                    *sine = fighting_force_pc_core::pc_collision_math::sin(collision.executable(),index)?;
                    *cosine = fighting_force_pc_core::pc_collision_math::cos(collision.executable(),index)?;
                    let extent = *half;
                    collision.update_traffic_record(order,position,heading as u16,extent,code)
                        ?;
                }
            }
            return Ok(());
        }
        let callback = callback_for_model(prop.model_id).ok_or("unsupported generic Prop callback")?;
        let mut state = PropMotionState {
            model: prop.model_id, position: [prop.source_position.x, prop.bounce_y_fixed, prop.source_position.z],
            angle_y: prop.tilt_angle, angle_z: prop.roll_angle,
            impact_timer: prop.impact_ticks, break_timer: prop.smoke_ticks,
        };
        effects.prop_motion(collision.executable(), &mut state, callback, combat)
            ?;
        prop.bounce_y_fixed = state.position[1];
        prop.tilt_angle = state.angle_y; prop.roll_angle = state.angle_z;
        prop.impact_ticks = state.impact_timer; prop.smoke_ticks = state.break_timer;
 Ok(())
}

///40BD30 on a canonical row that has no physical Prop owner. The numeric
///kernel has only passive sine reads; no actor/effect callback can observe a
///temporary state. Commit its exact Y/angles/timer to this same actual row.
pub(super) fn canonical_sway(row:&mut fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject,exe:&[u8])->Result<(),String>{
 use fighting_force_pc_core::pc_prop_motion::{self,PropMotionState,MotionCallback,PropMotionRuntime,MotionDraw,SmokeEffect};
 if callback_address(row.model_id)?!=Some(0x40bd30){return Err("canonical sway requires registered40BD30".into())}
 struct Sine<'a>(&'a[u8]);impl PropMotionRuntime for Sine<'_>{type Error=String;
  fn sine(&mut self,index:usize)->Result<i16,String>{Ok(fighting_force_pc_core::pc_collision_math::sin(self.0,index)? as i16)}
  fn draw(&mut self,_:MotionDraw)->Result<u32,String>{Err("40BD30 cannot draw RNG".into())}
  fn smoke_effect(&mut self,_:SmokeEffect)->Result<(),String>{Err("40BD30 cannot allocate smoke".into())}
 }
 let mut motion=PropMotionState{model:row.model_id,position:[row.position.x,row.position.y,row.position.z],angle_y:row.orientation.pitch as i16,angle_z:row.orientation.roll as i16,impact_timer:row.initializer.at_16,break_timer:row.initializer.at_1a};
 pc_prop_motion::tick(&mut motion,MotionCallback::Sway,&mut Sine(exe))?;
 row.position.y=motion.position[1];row.orientation.pitch=motion.angle_y as u16;row.orientation.roll=motion.angle_z as u16;row.initializer.at_16=motion.impact_timer;Ok(())
}



///0040BAB0 borrows this canonical scene cell directly. Physical panel Props
///continue to use GateMotion; this view adds no timer or position owner.
pub(super) fn canonical_panel_shake(row:&mut fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject)->Result<(),String>{
 if callback_address(row.model_id)?!=Some(0x40bab0){return Err("canonical panel shake requires registered40BAB0".into())}
 let mut gate=fighting_force_pc_core::pc_stage_object_updates::GateUpdate{x:row.position.x,z:row.position.z,timer:row.initializer.at_16,base_x:row.initializer.at_1c,base_z:row.initializer.at_1a};
 fighting_force_pc_core::pc_stage_object_updates::tick_panel_shake(&mut gate);
 row.position.x=gate.x;row.position.z=gate.z;row.initializer.at_16=gate.timer;row.initializer.at_1c=gate.base_x;row.initializer.at_1a=gate.base_z;Ok(())
}
