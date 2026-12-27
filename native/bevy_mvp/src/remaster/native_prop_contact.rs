//! Borrow disjoint fields of the existing canonical Prop. No source scene row
//! or raw collision counter is stored beside it. Normalization is isolated here.
use super::super::{Prop,breakable_panel_response as panel};
use crate::world_collision::FixedPoint;

struct PhysicalRecord<'a>{health:&'a mut i32,gate:&'a mut i8}
impl panel::PanelRecord for PhysicalRecord<'_>{
    fn decrement_counter(&mut self)->i16{
        let raw=(*self.health as i16).wrapping_sub(1).wrapping_sub(1);
        //Source+10 write is published NOW, before any break effects/callbacks.
        *self.health=i32::from(raw)+1;raw
    }
    fn set_counter(&mut self,value:i16){*self.health=i32::from(value)+1;}
    fn set_gate(&mut self,value:i16){*self.gate=value as i8;}
}
struct Scene<'a>{model:&'a mut i32,timer:&'a mut i16,smoke:&'a mut i16,
    position:&'a FixedPoint,y:&'a i32}
impl panel::PanelScene for Scene<'_>{
    fn set_timer(&mut self,value:i16){*self.timer=value;}
    fn set_smoke(&mut self,value:i16){*self.smoke=value;}
    fn set_model(&mut self,value:i32){*self.model=value;}
    fn position(&self)->[i32;3]{[self.position.x,*self.y,self.position.z]}
}
pub(super) fn metal_panel(prop:&mut Prop,point:[i32;3],bonus:Option<&mut i16>,services:panel::Services<'_>)->Result<i32,String>{
    let record=PhysicalRecord{health:&mut prop.health,gate:&mut prop.collision_code};
    let mut scene=Scene{model:&mut prop.model_id,timer:&mut prop.impact_ticks,
        smoke:&mut prop.smoke_ticks,position:&prop.source_position,y:&prop.bounce_y_fixed};
    panel::hit_view(record,&mut scene,point,bonus,services)
}

impl super::super::firebox_response::FireboxScene for Scene<'_>{
    fn increment_model(&mut self){*self.model=self.model.wrapping_add(1);}
}
pub(super) fn firebox(prop:&mut Prop,point:[i32;3],bonus:Option<&mut i16>,services:panel::Services<'_>)->Result<i32,String>{
    let record=PhysicalRecord{health:&mut prop.health,gate:&mut prop.collision_code};
    let mut scene=Scene{model:&mut prop.model_id,timer:&mut prop.impact_ticks,
        smoke:&mut prop.smoke_ticks,position:&prop.source_position,y:&prop.bounce_y_fixed};
    super::super::firebox_response::hit(record,&mut scene,point,bonus,services)
}

///43E0E0, including its source negative-counter blast/48+49part allocation.
///The counter override belongs to the caller and is already on the real Prop.
pub(crate) fn gate(prop:&mut Prop,point:[i32;3],mut bonus:Option<&mut i16>,armed:bool,services:panel::Services<'_>)->Result<i32,String>{
    use fighting_force_pc_core::pc_stage_gate_activation::GateEvent;
    let position=prop.source_position;
    let motion=prop.gate_motion.as_mut().ok_or("code14 gate motion absent")?;
    let outcome=crate::object_contact::apply_stage11_gate_contact_optional_actor(&mut prop.model_id,&mut prop.health,
        &mut prop.collision_code,motion,armed,bonus.is_some());
    for event in &outcome.events{match *event{
        GateEvent::Sound{id,volume,duration}=>services.sounds.push(id,volume,duration),
        GateEvent::Effect{model_id}=>{services.items.spawn_impact_flash(model_id,point,services.camera)?;}
        GateEvent::SpawnItem{model_id}=>{services.effects.prop_break_effect(model_id,[position.x,if model_id==0x25b{0}else{point[1]},position.z]);}
        GateEvent::AttackerHit=>if let Some(bonus)=bonus.as_deref_mut(){*bonus=bonus.wrapping_add(1)},
        GateEvent::SpawnObject{..}|GateEvent::ClearWaveLock=>{},
    }}
    if outcome.events.iter().any(|e|matches!(e,GateEvent::SpawnObject{..})){
        services.run.prop_effect_frames=16;services.run.prop_shake=8;
        services.items.spawn_exploded_gate_parts(position,||services.combat.shared_random_word());
    }
    if outcome.opened{services.run.section=super::super::StageSection::GateOpened;services.run.scripted_sequence.state.script_locked=false;}
    Ok(1)
}
///Negative-counter43CEB0 final-break continuation shared with missile effects.
///No attacker is synthesized; optional bonus is the actual source8A field.
pub(crate) fn car_final_break(prop:&mut Prop,point:[i32;3],bonus:Option<&mut i16>,services:panel::Services<'_>)->Result<i32,String>{
    use fighting_force_pc_core::pc_car_final_break::{CarFinalBreakInput,final_break};
    let loop_sound_plus_one=prop.car_alarm_sound.map(|handle|handle.checked_add(1).and_then(|v|i16::try_from(v).ok()).ok_or("car loop handle exceeds source short"))
        .transpose()?.unwrap_or(0);
    let following=prop.parked_wheels.as_mut().ok_or("car final break requires actual following row")?;
    let input=CarFinalBreakInput{effect_position:following.position,hit_y:point[1],loop_sound_plus_one,attacker_present:bonus.is_some()};
    let result=final_break(input);
    if let Some(handle)=result.stop_sound_handle{services.sounds.stop(i32::from(handle));}
    prop.model_id=result.object_model;prop.collision_code=result.collision_code as i8;
    prop.impact_ticks=result.object_field_16;prop.car_alarm_sound=None;prop.car_frame=None;
    prop.car_wreck=Some(super::super::CarWreckState{vertical_speed:result.object_field_20});
    following.model=result.object_field_24;
    if let Some(bonus)=bonus{*bonus=bonus.wrapping_add(result.attacker_hit_count_delta);}
    services.sounds.push(result.sound_id,0xff,0x1800);
    services.effects.car_final_break(services.exe,input,services.combat)?;
    services.run.prop_effect_frames=result.timer_global;services.run.prop_shake=result.effect_global;
    Ok(result.return_code)
}

impl super::super::furniture_damage::FurnitureScene for Scene<'_>{fn model(&self)->i32{*self.model}}
pub(crate) fn furniture(code:i8,prop:&mut Prop,point:[i32;4],actor:Option<(i16,&mut i16)>,services:panel::Services<'_>)->Result<i32,String>{
    let record=PhysicalRecord{health:&mut prop.health,gate:&mut prop.collision_code};
    let mut scene=Scene{model:&mut prop.model_id,timer:&mut prop.impact_ticks,smoke:&mut prop.smoke_ticks,
        position:&prop.source_position,y:&prop.bounce_y_fixed};
    super::super::furniture_damage::hit(code,record,&mut scene,point,actor,services)
}
