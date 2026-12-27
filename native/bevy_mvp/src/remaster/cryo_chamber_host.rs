//! Stage71 static callbacks share the canonical scene rows and gameplay owners.
//! Source43B000 follows authored row order; identities come from provenance.
use bevy::prelude::*;
use fighting_force_pc_core::{pc_cryo_chamber::{self as cryo,Chamber,CryoOpening,ChamberControls},pc_cryo_elevator as lift,pc_level_data::StageMap,pc_ordered_stage_map::{OrderedMapInit,GeneratedBy},pc_scene_static_initializer::SourceSceneObject,pc_stage_control::PlayerGate,pc_prop_motion as motion,pc_collision_math};
use crate::{enemy_combat::CombatDirector,game::world_effects::WorldEffects,game_audio::SoundCueQueue,stage_flow::StageRun,world_collision::WorldCollision};
#[derive(Resource,Clone,Debug)]
pub(crate) struct CryoChamberRuntime {
    pub opening:CryoOpening,
    pub chambers:Vec<(usize,Chamber)>,
    controls:ChamberControls,
    floor:usize,crossing:usize,
    callback_origins:Vec<(usize,fighting_force_pc_core::pc_ordered_stage_map::ObjectOrigin)>,
}
impl CryoChamberRuntime {
    pub(crate) fn from_initial(map:&StageMap,initial:&OrderedMapInit)->Result<Self,String>{
        if initial.objects.len()!=initial.origins.len(){return Err("canonical scene rows/provenance lengths differ".into())}
        let controls=ChamberControls::from_map(map)?;
        let mut chambers=Vec::new();
        for (slot,(row,origin)) in initial.objects.iter().zip(&initial.origins).enumerate(){
            if row.model_id!=0x1b1{continue}
            let parent=origin.parent_slot.and_then(|parent|initial.objects.get(parent).zip(initial.origins.get(parent)))
                .ok_or_else(||format!("cryo chamber{slot} has no canonical11DC0 parent"))?;
            if origin.generated_by!=GeneratedBy::SimpleChild00411dc0||!matches!(parent.0.model_id,0x1ad|0x1af)
                ||parent.1.generated_by!=GeneratedBy::Placement||origin.mpd_offset!=parent.1.mpd_offset {
                return Err(format!("cryo chamber{slot} has invalid11DC0 parent provenance"))
            }
            chambers.push((slot,Chamber::new([row.position.x,row.position.z])));
        }
        if chambers.is_empty(){return Err("canonical initialization has no cryo chamber children".into())}
        for model in [0x195,0x194]{if !initial.objects.iter().any(|row|row.model_id==model){return Err(format!("canonical cryo scene has no model{model:x}"))}}
        let index=|kind|map.collision_records.iter().rposition(|row|row.type_code==kind).ok_or_else(||format!("Stage71 control type{kind} absent"));
        let callback_origins=initial.objects.iter().zip(&initial.origins).enumerate()
            .filter_map(|(slot,(row,origin))|matches!(row.model_id,0x194|0x195|0x1b1).then_some((slot,*origin))).collect();
        Ok(Self{opening:CryoOpening::default(),chambers,controls,floor:index(15)?,crossing:index(16)?,callback_origins})
    }
    ///Retained exact initializer identities, including after a callback retires37.
    pub(crate) fn owns_scene_slot(&self,slot:usize)->bool{self.callback_origins.iter().any(|(actual,_)|*actual==slot)}
    pub(crate) fn bind_scene_update_owners(&self,objects:&crate::scripted_object_runtime::SequenceObjects,order:&mut crate::game::scene_update_order::SceneUpdateOrder)->Result<(),String>{
        use crate::game::scene_update_order::SceneOwner;
        let mut bindings=Vec::new();
        for &(slot,origin)in &self.callback_origins{
            if objects.source_scene_origin(slot)!=Some(origin){return Err("cryo owner canonical initializer identity differs".into())}
            let actual=order.slot(slot)?;
            if order.initialized_origin(actual)?!=origin{return Err("cryo scene order provenance differs".into())}
            bindings.push((actual,SceneOwner::CryoRow{row:actual}));
        }
        order.bind_batch(bindings)
    }
    /// New-stage attempts reset channels/opening; restored nonzero clocks must
    /// keep the exact saved state rather than replaying initialization.
    fn reset_for_new_attempt(&mut self,tick:u64){
        if tick!=0{return}
        self.opening=CryoOpening::default();
        for (_,chamber) in &mut self.chambers{*chamber=Chamber::new(chamber.position);}
    }
    /// Visits real source rows once. Call after actors, before the shared effect
    /// pass. Unjoined active hazards fail explicitly; Stage71 remains closed.
    pub(crate) fn advance(&mut self,exe:&[u8],rows:&mut[SourceSceneObject],players:&PlayerGate,run:&mut StageRun,collision:&mut WorldCollision,effects:&mut WorldEffects,combat:&mut CombatDirector,sounds:&mut SoundCueQueue)->Result<(),String>{
        for slot in 0..rows.len(){self.advance_slot(exe,rows,slot,players,run,collision,effects,combat,sounds)?;}Ok(())
    }
    fn advance_slot(&mut self,exe:&[u8],rows:&mut[SourceSceneObject],slot:usize,players:&PlayerGate,run:&mut StageRun,
        collision:&mut WorldCollision,effects:&mut WorldEffects,combat:&mut CombatDirector,sounds:&mut SoundCueQueue)->Result<(),String>{
        let row=rows.get_mut(slot).ok_or("cryo callback canonical slot absent")?;
        match row.model_id {
            0x37|0x191|0x192|0x193|0x196=>{},
            0x194=>{let mut host=ChamberServices{controls:self.controls,collision,effects,combat,sounds,locked:&mut run.scripted_sequence.state.script_locked};
                cryo::activate(&mut self.opening,&mut run.scripted_sequence.state.stage_phase,players,&mut host)?;},
            0x195=>{let mut elevator=lift::Elevator{phase:lift::ElevatorPhase::from_source(row.initializer.at_1a)?,height_units:row.initializer.at_18,y:row.position.y,retired:false};
                let mut host=LiftServices{floor:self.floor,crossing:self.crossing,collision,sounds};
                lift::advance(&mut elevator,&mut run.scripted_sequence.state.stage_phase,&mut run.scripted_sequence.state.script_locked,players,&mut host)?;
                row.initializer.at_1a=elevator.phase.source_value();row.initializer.at_18=elevator.height_units;row.position.y=elevator.y;if elevator.retired{row.model_id=0x37;}},
            0x1b1=>{let (_,chamber)=self.chambers.iter_mut().find(|(index,_)|*index==slot).ok_or("unbound canonical cryo chamber")?;
                let mut host=ChamberServices{controls:self.controls,collision,effects,combat,sounds,locked:&mut run.scripted_sequence.state.script_locked};
                cryo::advance(exe,&mut self.opening,chamber,&mut host)?;if chamber.retired{row.model_id=0x37;}},
            //420D90 cannot call any service when signed source+18<=0,
            //regardless of whether a linked map record exists. Preserve that
            //inert authored state; moving chairs still require the real host.
            0x198 if row.initializer.at_18<=0=>{},
            0x198=>return Err(format!("Stage71 moving hazard slot{slot} requires synchronous420D90 damage/map services")),
            model=>{let callback=motion::callback_for_model(model).ok_or_else(||format!("Stage71 static model{model:x} has no native callback"))?;
                if callback!=motion::MotionCallback::Sway{return Err("Stage71 unexpected smoke callback".into())}
                let mut state=motion::PropMotionState{model,position:[row.position.x,row.position.y,row.position.z],angle_y:row.orientation.pitch as i16,angle_z:row.orientation.roll as i16,impact_timer:row.initializer.at_16,break_timer:row.initializer.at_1a};
                motion::tick(&mut state,callback,&mut SwayServices(exe))?;
                row.position.y=state.position[1];row.orientation.pitch=state.angle_y as u16;row.orientation.roll=state.angle_z as u16;row.initializer.at_16=state.impact_timer;
            }
        }Ok(())
    }
}
struct ChamberServices<'a>{controls:ChamberControls,collision:&'a mut WorldCollision,effects:&'a mut WorldEffects,combat:&'a mut CombatDirector,sounds:&'a mut SoundCueQueue,locked:&'a mut bool}
impl cryo::ChamberHost for ChamberServices<'_>{
    fn random_word(&mut self)->u32{self.combat.shared_random_word()}
    fn allocate_steam(&mut self,position:[i32;3])->Result<(),String>{self.effects.spawn_cryo_steam(position);Ok(())}
    fn play(&mut self,s:i32,v:i32,p:i32)->Result<i32,String>{Ok(self.sounds.play(s,v,p))}
    fn stop(&mut self,h:i32)->Result<(),String>{self.sounds.stop(h);Ok(())}
    fn set_control(&mut self,c:cryo::Control,v:i16)->Result<(),String>{self.collision.set_map_control(self.controls.record(c),v)}
    fn unlock_script(&mut self)->Result<(),String>{*self.locked=false;Ok(())}
}
struct LiftServices<'a>{floor:usize,crossing:usize,collision:&'a mut WorldCollision,sounds:&'a mut SoundCueQueue}
impl lift::ElevatorHost for LiftServices<'_>{
    fn set_control(&mut self,c:lift::ElevatorControl,v:i16)->Result<(),String>{self.collision.set_map_control(match c{lift::ElevatorControl::Floor=>self.floor,lift::ElevatorControl::Crossing=>self.crossing},v)}
    fn play(&mut self,s:i32,v:i32,p:i32)->Result<(),String>{self.sounds.play(s,v,p);Ok(())}
}
struct SwayServices<'a>(&'a[u8]);
impl motion::PropMotionRuntime for SwayServices<'_>{type Error=String;
    fn sine(&mut self,index:usize)->Result<i16,String>{Ok(pc_collision_math::sin(self.0,index)? as i16)}
    fn draw(&mut self,_:motion::MotionDraw)->Result<u32,String>{Err("Sway40BD30 must not consume RNG".into())}
    fn smoke_effect(&mut self,_:motion::SmokeEffect)->Result<(),String>{Err("Sway40BD30 must not allocate smoke".into())}
}

/// Register alongside the existing canonical SequenceObjects OnEnter reset.
pub(crate) fn reset(runtime:Option<ResMut<CryoChamberRuntime>>,run:Res<StageRun>){
    if let Some(mut runtime)=runtime{runtime.reset_for_new_attempt(run.ticks);}
}

/// Exclusive scheduled join; all services borrow the real world once. No
/// separate cryo RNG, effect pool, actor copy, or sequence-object pool exists.
pub(crate) fn advance_world(world:&mut World)->Result<(),String>{advance_selected_world(world,None)}
pub(crate) fn advance_world_slot(world:&mut World,slot:usize)->Result<(),String>{
    let runtime=world.get_resource::<CryoChamberRuntime>().ok_or("cryo callback requires its actual runtime")?;
    if !runtime.owns_scene_slot(slot){return Err("cryo callback source slot is not owned by this runtime".into())}
    advance_selected_world(world,Some(slot))
}
fn advance_selected_world(world:&mut World,slot:Option<usize>)->Result<(),String>{
    use bevy::ecs::system::SystemState;
    use crate::{scripted_object_runtime::SequenceObjects,game::{ActorSlot,Body,Fighter,Player}};
    if !world.contains_resource::<CryoChamberRuntime>(){return Err("Stage71 cryo runtime was not installed".into())}
    let mut query=world.query_filtered::<(&ActorSlot,&Body,&Fighter),With<Player>>();
    let mut players=PlayerGate{player_count:1,positions:[(0,0);2],health:[0;2]};
    let mut found_primary=false;
    for (slot,body,fighter) in query.iter(world){let index=usize::from(slot.0);if index>=2{return Err("unsupported source player slot".into())}
        if index==0{found_primary=true;}players.positions[index]=(body.source_position.x,body.source_position.z);players.health[index]=fighter.health as i16;if index==1{players.player_count=2;}}
    if !found_primary{return Err("Stage71 canonical player0 absent".into())}
    world.resource_scope(|world,mut objects:Mut<SequenceObjects>|{
        let exe=objects.executable_arc();
        let mut state:SystemState<(ResMut<CryoChamberRuntime>,ResMut<StageRun>,ResMut<WorldCollision>,ResMut<WorldEffects>,ResMut<CombatDirector>,ResMut<SoundCueQueue>)>=SystemState::new(world);
        let (mut cryo,mut run,mut collision,mut effects,mut combat,mut sounds)=state.get_mut(world).map_err(|error|format!("Stage71 canonical services unavailable: {error}"))?;
        if let Some(slot)=slot{cryo.advance_slot(&exe,objects.ordered_rows_mut(),slot,&players,&mut run,&mut collision,&mut effects,&mut combat,&mut sounds)}
        else{cryo.advance(&exe,objects.ordered_rows_mut(),&players,&mut run,&mut collision,&mut effects,&mut combat,&mut sounds)}
    })
}


#[path="cryo_chamber_checkpoint.rs"]
mod checkpoint;
pub(crate) use checkpoint::CryoSnapshot;
