//!Canonical42C560 environment controls. Metadata references existing Stage11
//!and aircraft owners; only previously unowned12/14 cells live in this resource.
use super::*;
use fighting_force_pc_core::{pc_actor_environment_suffix as source,pc_ordered_stage_map::OrderedMapInit,pc_scene_static_initializer::SourceSceneObject};
#[derive(Clone,Copy,Debug)]enum Owner{Stage11{slot:usize},Sparse{row:usize},Aircraft{index:usize}}
#[derive(Clone,Copy,Debug)]struct Control{mpd:usize,initial:SourceSceneObject,owner:Owner}
#[derive(Resource,Clone,Debug)]pub(crate) struct EnvironmentControls{
 stage:crate::stage_catalog::StageId,controls:Vec<Control>,sparse:Vec<SourceSceneObject>,near_targets:Vec<i16>,
}
impl EnvironmentControls{
 pub(crate) fn required(stage:&crate::stage_catalog::StageId)->bool{stage.campaign_index().is_some_and(|i|matches!(i,0|1|3|17))}

 pub(crate) fn from_stage(repository:&fighting_force_pc_core::pc_asset_repository::AssetRepository,exe:&[u8],stage:&crate::stage_catalog::StageId,initial:Option<&OrderedMapInit>)->Result<Option<Self>,String>{
  let index=stage.campaign_index().ok_or("environment stage source index absent")?as i32;
  if !matches!(index,0|1|3|17){return Ok(None)}
  let packet=repository.read_record(&stage.stage_wad(),&stage.terrain_record("MPD"))?;
  let map=crate::stage_catalog::StageMap::parse(&packet.region[..packet.declared_len])?.bind_models(exe,stage.model_table_va().ok_or("environment model table absent")?)?;
  let mut placements:Vec<_>=map.iter().filter(|p|(464..472).contains(&i32::from(p.model_id))&&p.model_id!=466).collect();
  if index==1{placements.extend(map.iter().filter(|p|p.model_id==466));}
  let stage11=if index==0{Some((fighting_force_pc_core::pc_stage11_scene_origins::initialized_rows(exe,&packet.region[..packet.declared_len])?,fighting_force_pc_core::pc_stage11_scene_origins::load(exe,&packet.region[..packet.declared_len])?))}else{None};
  let mut controls=Vec::new();let mut sparse=Vec::new();
  for (n,p) in placements.into_iter().enumerate(){
   let row=SourceSceneObject::placement(i32::from(p.model_id),p.source.x_fixed,p.source.z_fixed);let mpd=p.source.source_offset;
   let owner=if let Some((rows,origins))=&stage11{
    let slots:Vec<_>=rows.iter().zip(origins).enumerate().filter(|(_, (r,o))|o.mpd_offset==mpd&&r.model_id==row.model_id&&r.position==row.position).map(|(slot,_)|slot).collect();
    if slots.len()!=1{return Err("Stage11 environment control lacks unique initialized scene identity".into())}Owner::Stage11{slot:slots[0]}
   }else if index==17{
    let initial=initial.ok_or("aircraft environment control requires actual ordered initializer")?;
    let matching:Vec<_>=initial.objects.iter().zip(&initial.origins).filter(|(r,o)|o.mpd_offset==mpd&&r.model_id==row.model_id&&r.position==row.position).collect();
    if matching.len()!=1{return Err("aircraft control differs from actual scene initializer".into())}Owner::Aircraft{index:n}
   }else{let slot=sparse.len();sparse.push(row);Owner::Sparse{row:slot}};
   controls.push(Control{mpd,initial:row,owner});
  }
  //The two Stage11 near-target shorts00952060..63 are zero in the
  //actual initialized image (inventory artifact); full-export references show
  //only the42C560 indexed read, with claim scratch stopping BEFORE this array.
  if index==0&&controls.len()>2{return Err("Stage11 near-target array has only two verified shorts; modified roster requires source metadata".into())}
  let near_targets=vec![0;controls.len()];
  Ok(Some(Self{stage:stage.clone(),controls,sparse,near_targets}))
 }
 ///Claim existing control owners before an unowned decoration can become sparse.
 pub(crate) fn bind_scene_owners(&self,order:&mut super::scene_update_order::SceneUpdateOrder)->Result<(),String>{
  if order.stage()!=&self.stage{return Err("environment scene registration stage differs".into())}
  let mut bindings=Vec::new();
  for (index,control) in self.controls.iter().enumerate(){
   if matches!(control.owner,Owner::Stage11{..}){continue} //Already the actual StaticSceneRows cell.
   let matches=order.bindings().iter().filter(|entry|matches!(entry.origin,super::scene_update_order::SceneOrigin::Initialized(origin) if origin.mpd_offset==control.mpd&&origin.parent_slot.is_none())).map(|entry|entry.slot).collect::<Vec<_>>();
   if matches.len()!=1{return Err("environment control lacks a unique initialized primary SceneSlot".into())}
   bindings.push((matches[0],super::scene_update_order::SceneOwner::EnvironmentControl{control:index}));
  }
  order.bind_batch(bindings)
 }
 pub(crate) fn indexed_row(&self,index:usize,run:&StageRun)->Option<(usize,SourceSceneObject)>{
  let control=self.controls.get(index)?;Some((control.mpd,self.row_for_projection(control.mpd,run)?))
 }
 pub(crate) fn sparse_rows(&self)->impl Iterator<Item=(usize,&SourceSceneObject)>+'_ {self.controls.iter().filter_map(|c|if let Owner::Sparse{row}=c.owner{Some((c.mpd,&self.sparse[row]))}else{None})}
 pub(crate) fn stage(&self)->&crate::stage_catalog::StageId{&self.stage}
 pub(crate) fn reset_for_attempt(&mut self,run:&mut StageRun){
  for c in &self.controls{if let Owner::Sparse{row}=c.owner{self.sparse[row]=c.initial;}}
  if self.stage.campaign_index()==Some(17){run.aircraft_door_headings=self.controls.iter().map(|c|c.initial.orientation.yaw as i16).collect();}
 }
 pub(crate) fn row_for_projection(&self,mpd:usize,run:&StageRun)->Option<SourceSceneObject>{
  let c=self.controls.iter().find(|c|c.mpd==mpd)?;
  match c.owner{Owner::Sparse{row}=>self.sparse.get(row).copied(),Owner::Aircraft{index}=>{let mut row=c.initial;row.orientation.yaw=*run.aircraft_door_headings.get(index)?as u16;Some(row)},Owner::Stage11{..}=>None}
 }
}
///Invoke once AFTER the live2..7 callback walk and BEFORE43B770/43B000.
///This replaces the old late advance_aircraft_doors caller for this transaction.
#[allow(clippy::too_many_arguments)]
pub(crate) fn try_advance(
 stage:Res<StageBlueprint>,mut controls:ResMut<EnvironmentControls>,mut rows:Option<ResMut<super::static_scene_rows::StaticSceneRows>>,
 mut run:ResMut<StageRun>,mut combat:ResMut<CombatDirector>,mut sounds:ResMut<SoundCueQueue>,collision:Res<WorldCollision>,
 gates:Option<Res<crate::script_gate_runtime::ScriptGateRuntime>>,sequence:Option<Res<crate::scripted_object_runtime::SequenceObjects>>,
 actors:Query<(&ActorSlot,&Body,Option<&EnemyBrain>,Option<&ScriptedActorPlayback>,Has<Player>,Has<VehicleBrain>,Has<BikeActor>)>,
)->Result<(),String>{
 if controls.stage()!=&stage.stage_id{return Err("environment controls belong to another stage".into())}
 let index=stage.stage_id.campaign_index().ok_or("environment source stage absent")?as i32;
 if sequence.is_some()&&matches!(index,1|3|17){return Err("environment stage now has a sequence row owner; bind those actual rows rather than duplicate sparse/heading state".into())}
 if index==17&&run.aircraft_door_headings.len()!=controls.controls.len(){return Err("aircraft door owner was not initialized for this attempt".into())}
 let phase=if index==17{run.scripted_sequence.state.stage_phase}else{gates.as_deref().map_or_else(||run.source_stage_state(),|g|g.source_stage_state())};
 let players:Vec<_>=actors.iter().filter(|(slot,..)|slot.0<2).map(|(_,body,..)|body.source_position.z).collect();
 let forced=source::force_player_near(index,u8::from(run.exit_barrier_open()),&players);
 for n in 0..controls.controls.len(){
  let control=controls.controls[n];
  let position=match control.owner{
   Owner::Stage11{slot}=>{let rows=rows.as_deref().ok_or("Stage11 environment requires canonical sparse scene rows")?;if rows.stage()!=&stage.stage_id{return Err("environment sparse scene stage mismatch".into())}rows.row(slot).ok_or("actual Stage11 door row is owned elsewhere/missing")?.position},
   Owner::Sparse{row}=>controls.sparse[row].position,Owner::Aircraft{..}=>control.initial.position,
  };
  let mut nearest=0x7fff;
  for (slot,body,brain,playback,player,vehicle,bike) in &actors{
   if player||!(2..8).contains(&slot.0){continue}
   let kind=playback.map(|p|p.source_identity().0).or_else(||brain.map(|b|b.source_type)).or(if vehicle{Some(17)}else if bike{Some(51)}else{None}).ok_or("environment actor kind owner absent")?;
   if kind == -1{continue}
   //17/51 allocation clears+50 and their source controllers never write it;
   //neither should be assigned a guessed positive proximity interval.
   let grace=if let Some(brain)=brain{brain.spawn_grace_remaining as i16}else if matches!(kind,17|51){0}else{return Err("environment actor grace owner absent".into())};
   if grace>0{let d=fighting_force_pc_core::pc_collision_math::approximate_distance(position.x>>16,position.z>>16,body.source_position.x>>16,body.source_position.z>>16);if d<nearest{nearest=d}}
  }
  if forced{nearest=0}
  let near=controls.near_targets[n];
  let StageRun{aircraft_door_opening:opening,aircraft_door_hold_frames:hold,aircraft_door_headings:headings,..}=&mut *run;
  let mut random=||combat.shared_random_word();let mut emit=|s:source::Sound|{sounds.push(s.id,s.volume,s.pitch);};
  match control.owner{
   Owner::Stage11{slot}=>{let row=rows.as_deref_mut().unwrap().row_mut(slot).ok_or("canonical Stage11 control vanished")?;let mut yaw=row.orientation.yaw as i16;source::advance_control(collision.executable(),index,n,nearest,phase,near,&mut yaw,&mut row.initializer.at_1e,opening,hold,&mut random,&mut emit)?;row.orientation.yaw=yaw as u16;}
   Owner::Sparse{row}=>{let row=&mut controls.sparse[row];let mut yaw=row.orientation.yaw as i16;source::advance_control(collision.executable(),index,n,nearest,phase,near,&mut yaw,&mut row.initializer.at_1e,opening,hold,&mut random,&mut emit)?;row.orientation.yaw=yaw as u16;}
   Owner::Aircraft{index:row}=>{fighting_force_pc_core::pc_aircraft_door::update_control_fields(opening,hold,nearest,phase,&mut headings[row]);}
  }
 }
 Ok(())
}



///Fresh begin_stage barrier only. Snapshot restore installs saved state and
///never queues this reset, even when it returns from Lost to Playing.
pub(crate) fn queue_reset_for_attempt(commands:&mut Commands){commands.queue(|world:&mut World|{
 if !world.contains_resource::<EnvironmentControls>(){return}
 world.resource_scope(|world,mut controls:Mut<EnvironmentControls>|{let mut run=world.resource_mut::<StageRun>();controls.reset_for_attempt(&mut run);});
});}

#[path="environment_checkpoint.rs"]
mod checkpoint;
pub(crate) use checkpoint::EnvironmentSnapshot;
