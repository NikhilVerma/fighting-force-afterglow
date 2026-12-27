//! Shared43E540/code16 metal panel destruction. Borrow the selected map row
//! separately from its canonical scene object; there is no mirrored Prop state.
use super::{StageRun,world_items::WorldItems,world_effects::WorldEffects};
use crate::{enemy_combat::CombatDirector,game_audio::SoundCueQueue};
use fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject;

pub(super) struct ContactRecord<'a>{pub counter:&'a mut i16,pub gate:&'a mut i16}
pub(super) trait PanelRecord {
    fn decrement_counter(&mut self)->i16;
    fn set_counter(&mut self,value:i16);
    fn set_gate(&mut self,value:i16);
}
impl PanelRecord for ContactRecord<'_>{
    fn decrement_counter(&mut self)->i16{*self.counter=self.counter.wrapping_sub(1);*self.counter}
    fn set_counter(&mut self,value:i16){*self.counter=value;}
    fn set_gate(&mut self,value:i16){*self.gate=value;}
}
pub(super) trait PanelScene {
    fn set_timer(&mut self,value:i16);
    fn set_smoke(&mut self,value:i16);
    fn set_model(&mut self,value:i32);
    fn position(&self)->[i32;3];
}
impl PanelScene for SourceSceneObject{
    fn set_timer(&mut self,value:i16){self.initializer.at_16=value;}
    fn set_smoke(&mut self,value:i16){self.initializer.at_1a=value;}
    fn set_model(&mut self,value:i32){self.model_id=value;}
    fn position(&self)->[i32;3]{[self.position.x,self.position.y,self.position.z]}
}
pub(super) struct Services<'a>{pub exe:&'a[u8],pub camera:i16,pub run:&'a mut StageRun,
    pub items:&'a mut WorldItems,pub effects:&'a mut WorldEffects,pub combat:&'a mut CombatDirector,pub sounds:&'a mut SoundCueQueue}
///Called after the source selector has accepted this record. Source does not
///gate the callback by model; content owns the code16→43E540 association.
///Required pointers are typed references; the optional actor owns only credit.
pub(super) fn hit(record:ContactRecord<'_>,scene:&mut SourceSceneObject,point:[i32;3],bonus:Option<&mut i16>,s:Services<'_>)->Result<i32,String>{
    hit_view(record,scene,point,bonus,s)
}
///The two borrowed views may refer to disjoint fields of one canonical Prop,
///or a real collision record plus a separate canonical source scene row.
pub(super) fn hit_view(mut record:impl PanelRecord,scene:&mut impl PanelScene,point:[i32;3],bonus:Option<&mut i16>,s:Services<'_>)->Result<i32,String>{
    scene.set_timer(8);
    s.items.spawn_impact_flash(0x361,point,s.camera)?;
    s.sounds.push(0x76,0xff,0x1800);s.sounds.push(0x86,0xa0,0x1800);
    if record.decrement_counter()>=0{return Ok(2)}
    record.set_counter(0);record.set_gate(0);scene.set_model(0x80);scene.set_timer(0);scene.set_smoke(0);
    if let Some(bonus)=bonus{*bonus=bonus.wrapping_add(1);}
    s.sounds.push(0x75,0xff,0x1800);s.sounds.push(0x13,0x60,0x1800);
    s.run.prop_effect_frames=8;s.run.prop_shake=4;
    let heading=if scene.position()[0]<0{0x600}else{0x200};
    for index in 0..12{
        //Three caller draws precede allocation, even when111 effect slots full.
        let z=scene.position()[2].wrapping_add(((s.combat.shared_random_word()&0x1ff)as i32-0x100)<<16);
        let y=-((s.combat.shared_random_word()&0x7f)as i32)<<16;
        let model=0x38a+(s.combat.shared_random_word()&3)as i32;
        s.effects.fixture_directed_fragment(s.exe,model,[scene.position()[0],y,z],if index<8{heading}else{heading^0x400},s.combat)?;
    }
    for y in [0x5c_0000,0x114_0000]{
        for (model,z)in[(0x82,-0x120_0000),(0x81,-0x60_0000),(0x81,0x60_0000),(0x83,0x120_0000)]{
            s.items.spawn_loose_part(model,[scene.position()[0],scene.position()[1].wrapping_sub(y),scene.position()[2].wrapping_add(z)],0)?;
        }
    }
    Ok(2)
}


