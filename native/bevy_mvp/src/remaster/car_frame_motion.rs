//! Shared40BFF0/40C0C0 parked-body frame owner. Initial values come from
//! the actual ordered source rows; existing Prop fields own pose/impulses/channel.
use super::*;
use fighting_force_pc_core::{pc_item_update_registry::callback_address,pc_ordered_stage_map::OrderedMapInit,pc_scene_static_initializer::SourceSceneObject,pc_vehicle_shell_motion::{ShellMotionState,ShellMotionWorld,UpdateKind}};
use std::collections::HashMap;
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CarFrameState{pub phase:i16,pub sound_timer:i16}
#[derive(Resource)]
pub struct CarFrameProfiles{rows:HashMap<(usize,i32),SourceSceneObject>,wheels:HashMap<(usize,i32),parked_wheels::ParkedWheelAssembly>}
pub fn callback_kind(model:i32)->Result<Option<UpdateKind>,String>{
 Ok(match callback_address(model)?{Some(0x40bff0)=>Some(UpdateKind::Ordinary),Some(0x40c0c0)=>Some(UpdateKind::Broken),_=>None})
}
impl CarFrameProfiles{
 pub fn from_stage11(repository:&fighting_force_pc_core::pc_asset_repository::AssetRepository,exe:&[u8])->Result<Self,String>{
  use fighting_force_pc_core::pc_scene_static_initializer::{SourcePosition,ObjectOrientation,InitializerFields};
  let mpd=repository.read_record("STAGE11.WAD","STG11.MPD")?;
  let initial=fighting_force_pc_core::pc_stage_initial_state::load_stage11_initial_map(exe,&mpd.region[..mpd.declared_len],[0;4])?;
  let mut wheels=HashMap::new();
  let origins=fighting_force_pc_core::pc_stage11_scene_origins::load(exe,&mpd.region[..mpd.declared_len])?;
  for(parent,child)in fighting_force_pc_core::pc_stage11_scene_origins::wheel_pairs(exe,&mpd.region[..mpd.declared_len])?{
   let body=&initial.objects[parent];let row=&initial.objects[child];
   if origins[child].parent_slot!=Some(parent){return Err("parked following source provenance differs".into())}
   wheels.insert((body.source_mpd_offset,body.id),parked_wheels::ParkedWheelAssembly{model:row.id,position:[row.x_fixed,
    fighting_force_pc_core::pc_model_initial_height::PC_INITIAL_HEIGHTS.height(row.id as i16).ok_or("parked following height missing")?.fixed_16_16(),row.z_fixed],
    orientation:fighting_force_pc_core::pc_scene_static_initializer::ObjectOrientation{yaw:row.heading as u16,pitch:0,roll:0}});
  }
  let mut rows=HashMap::new();
  for row in initial.objects{
   if callback_kind(row.id)?.is_none(){continue}
   //InitialMapObject::pc_record is the existing complete fresh431BA0
   //boundary for Stage11; no callback-dependent default is invented here.
   let raw=row.pc_record();let short=|at|i16::from_le_bytes(raw[at..at+2].try_into().unwrap());
   let source=SourceSceneObject{model_id:row.id,position:SourcePosition{x:row.x_fixed,y:row.y_fixed,z:row.z_fixed},orientation:ObjectOrientation{yaw:row.heading as u16,pitch:short(0x12)as u16,roll:short(0x14)as u16},initializer:InitializerFields{at_16:short(0x16),at_18:short(0x18),at_1a:short(0x1a),at_1c:short(0x1c),at_1e:short(0x1e),at_20:i32::from_le_bytes(raw[0x20..0x24].try_into().unwrap())}};
   if rows.insert((row.source_mpd_offset,row.id),source).is_some(){return Err("ambiguous Stage11 car frame source identity".into())}
  }
  Ok(Self{rows,wheels})
 }
 pub fn empty()->Self{Self{rows:HashMap::new(),wheels:HashMap::new()}}
 pub fn from_initialized(initial:&OrderedMapInit)->Result<Self,String>{
  if initial.objects.len()!=initial.origins.len(){return Err("car frame source origin count mismatch".into())}
  let mut wheels=HashMap::new();
  for(child,(row,origin))in initial.objects.iter().zip(&initial.origins).enumerate(){
   if row.model_id!=0x5d{continue}
   let parent=origin.parent_slot.ok_or("parked following parent missing")?;
   let body=initial.objects.get(parent).ok_or("parked following parent outside source pool")?;
   if child!=parent+1||origin.generated_by!=fighting_force_pc_core::pc_ordered_stage_map::GeneratedBy::VehicleShell00411dc0
     ||!matches!(body.model_id,0x5e|0x5f|0x6c|0x6d)||initial.origins[parent].generated_by!=fighting_force_pc_core::pc_ordered_stage_map::GeneratedBy::Placement
     ||initial.origins[parent].parent_slot.is_some()||initial.origins[parent].mpd_offset!=origin.mpd_offset{return Err("parked following source provenance differs".into())}
   if wheels.insert((origin.mpd_offset,body.model_id),parked_wheels::ParkedWheelAssembly::from_source(row)?).is_some(){return Err("ambiguous parked following source owner".into())}
  }
  let mut rows=HashMap::new();
  for(row,origin)in initial.objects.iter().zip(&initial.origins){
   if callback_kind(row.model_id)?.is_none(){continue}
   if rows.insert((origin.mpd_offset,row.model_id),*row).is_some(){return Err(format!("ambiguous car frame source identity MPD{:x} model{:x}",origin.mpd_offset,row.model_id))}
  }
  Ok(Self{rows,wheels})
 }
 pub fn seed(&self,prop:&mut Prop)->Result<(),String>{
  if prop.shell.is_some()||prop.vehicle_body.is_some(){return Ok(())}
  if callback_kind(prop.model_id)?.is_none(){return Ok(())}
  if prop.model_id==0x2d0{return Err("source shell frame requires its following-row owner".into())}
  let row=self.rows.get(&(prop.source_mpd_offset,prop.model_id)).ok_or_else(||format!("car frame initialized row missing MPD{:x}/model{:x}",prop.source_mpd_offset,prop.model_id))?;
  if row.position.x!=prop.source_position.x||row.position.z!=prop.source_position.z||row.orientation.yaw as i16!=prop.source_heading{return Err("car frame source pose identity mismatch".into())}
  prop.bounce_y_fixed=row.position.y;prop.tilt_angle=row.orientation.pitch as i16;prop.roll_angle=row.orientation.roll as i16;
  prop.impact_ticks=row.initializer.at_16;prop.smoke_ticks=row.initializer.at_1a;
  prop.car_alarm_sound=if row.initializer.at_1e==0{None}else{Some(u32::try_from(i32::from(row.initializer.at_1e)-1).map_err(|_|"negative initialized car channel")?)};
  prop.car_frame=Some(CarFrameState{phase:row.initializer.at_1c,sound_timer:row.initializer.at_20 as i16});
  if matches!(prop.model_id,0x5e|0x5f|0x6c|0x6d){
   prop.parked_wheels=Some(*self.wheels.get(&(prop.source_mpd_offset,prop.model_id)).ok_or("parked following initialized row absent")?);
  }
  Ok(())
 }
}
pub(super) fn advance(prop:&mut Prop,exe:&[u8],effects:&mut WorldEffects,combat:&mut CombatDirector,sounds:&mut SoundCueQueue,run:&mut StageRun)->Result<(),String>{
 if prop.shell.is_some()||prop.vehicle_body.is_some()||prop.car_wreck.is_some(){return Err("parked car frame owner overlaps another canonical motion owner".into())}
 let kind=callback_kind(prop.model_id)?.ok_or("parked car frame no longer has its registered callback")?;
 let frame=prop.car_frame.as_mut().ok_or("parked car frame owner absent")?;
 let channel=prop.car_alarm_sound.map(|h|h.checked_add(1).and_then(|h|i16::try_from(h).ok()).ok_or("car sound handle exceeds source short")).transpose()?.unwrap_or(0);
 let mut state=ShellMotionState{model:prop.model_id,position:[prop.source_position.x,prop.bounce_y_fixed,prop.source_position.z],heading:prop.source_heading,roll_angle:prop.tilt_angle,pitch_angle:prop.roll_angle,pitch_target:prop.impact_ticks,roll_target:prop.smoke_ticks,phase:frame.phase,channel_plus_one:channel,sound_timer:frame.sound_timer,following_heading:0};
 //Only2D0 accesses following heading; it is handled by the actual shell owner.
 let mut globals=ShellMotionWorld{effect_flag:run.prop_effect_frames};
 let audio=effects.shell_motion(exe,&mut state,kind,&mut globals,combat)?;
 prop.tilt_angle=state.roll_angle;prop.roll_angle=state.pitch_angle;prop.impact_ticks=state.pitch_target;prop.smoke_ticks=state.roll_target;
 frame.phase=state.phase;frame.sound_timer=state.sound_timer;
 prop.car_alarm_sound=if state.channel_plus_one==0{None}else{Some(u32::try_from(i32::from(state.channel_plus_one)-1).map_err(|_|"negative car frame channel")?)};
 run.prop_effect_frames=globals.effect_flag;
 for command in audio{match command{world_effects::ShellMotionAudioCommand::Stop{zero_based_handle}=>sounds.stop(zero_based_handle),world_effects::ShellMotionAudioCommand::Frequency{zero_based_handle,frequency}=>sounds.set_frequency(zero_based_handle,frequency as i32)}}
 Ok(())
}


