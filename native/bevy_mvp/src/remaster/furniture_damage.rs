//! Shared43EE30 metal box and43F0A0 glass case responses, selected by live
//! callback18/19. Scene and selected physical counter remain canonical owners.
use super::breakable_panel_response::{PanelRecord,PanelScene,Services};
use fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject;
use crate::car_breakout::BreakoutPickupSpawn;
pub(super) trait FurnitureScene:PanelScene{fn model(&self)->i32;}
impl FurnitureScene for SourceSceneObject{fn model(&self)->i32{self.model_id}}
///Optional actor is(sourceheading,borrowedcredit). Null actors use heading0.
pub(super) fn hit(code:i8,mut record:impl PanelRecord,scene:&mut impl FurnitureScene,point:[i32;4],mut actor:Option<(i16,&mut i16)>,s:Services<'_>)->Result<i32,String>{
    if !matches!(code,18|19){return Err("furniture response requires actual callback18 or19".into())}
    if code==18{scene.set_timer(16);if scene.model()==0x290{return Ok(2)}}
    else if scene.model()==0x288{return Ok(2)}
    let heading=actor.as_ref().map_or(0,|a|a.0);
    s.items.spawn_impact_flash(0x361,[point[0],point[1],point[2]],s.camera)?;
    for _ in 0..8{s.effects.prop_hit_particle([point[0],point[1],point[2]],heading,s.combat)?;}
    s.sounds.push(if point[3]==0{0x22}else{0x17},if point[3]==0{0xff}else{0xc0},0x1800);
    let [x,y,z]=scene.position();
    if code==18{
        if record.decrement_counter()>=0{return Ok(2)}
        if let Some((_,bonus))=actor.as_mut(){**bonus=(**bonus).wrapping_add(1);}
        s.sounds.push(0x13,0xff,0x1800);s.effects.prop_break_effect(0x37d,[x,-0x40_0000,z]);
        for _ in 0..16{let model=0x386+(s.combat.shared_random_word()&3)as i32;s.effects.prop_fragment(s.exe,model,[x,y,z],s.combat)?;}
        s.run.prop_effect_frames=16;s.run.prop_shake=4;scene.set_model(scene.model().wrapping_add(1));
        let drops=if x<0{2}else{1};
        for index in 0..drops{
            let word=s.combat.shared_random_word();let heading=if x<0{(word&0x1fff)+0x3000}else{(word&0xfff)+0xb800}as i16;
            let model=if x<0{if index==0{499}else{0x1f0}}else{0x24b+(s.combat.shared_random_word()%3)as i32};
            let at_y=if x<0&&index==0{-0x40_0000}else{-0x50_0000};
            let slot=s.items.spawn_bouncing_pickup(BreakoutPickupSpawn{model_id:model,position:[x,at_y,z],heading,
                use_count:fighting_force_pc_core::pc_stage_initial_state::item_default_use_count(model as i16)as i16,
                source_field_18:0,source_field_20:0,source_field_22:1});
            let speed=(s.combat.shared_random_word()&15)as i16+0x32;let vertical=(s.combat.shared_random_word()&15)as i16+0x3c;
            if let Some(slot)=slot{s.items.set_pickup_launch(slot,speed,vertical);}
        }
    }else{
        if let Some((_,bonus))=actor.as_mut(){**bonus=(**bonus).wrapping_add(1);}
        s.sounds.push(0x72,0xff,0x1800);s.effects.prop_break_effect(0x37e,[x,-0x80_0000,z]);
        for _ in 0..16{let heading=(s.combat.shared_random_word()&0x7ff)as i16;let y=(-0x40-(s.combat.shared_random_word()&0x7f)as i32)<<16;s.effects.prop_hit_particle([x,y,z],heading,s.combat)?;}
        s.run.prop_effect_frames=8;s.run.prop_shake=4;scene.set_model(scene.model().wrapping_add(1));
    }
    Ok(2)
}

