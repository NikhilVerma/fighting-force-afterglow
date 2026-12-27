//!Security door contact from source43F6B0/callback22. All live fields remain
//!on their canonical owners; helper calls publish synchronously in source order.
use super::{Prop,StageRun,breakable_panel_response::Services};
use fighting_force_pc_core::{pc_security_door::{self,DoorState,Runtime},pc_scene_static_initializer::SourceSceneObject};
struct Door<'a>(&'a mut Prop);
impl DoorState for Door<'_>{
 fn position(&self)->[i32;3]{[self.0.source_position.x,self.0.bounce_y_fixed,self.0.source_position.z]}
 fn set_impact_timer(&mut self,value:i16){self.0.impact_ticks=value;}
 fn decrement_counter(&mut self)->i16{let raw=(self.0.health.wrapping_sub(1)as i16).wrapping_sub(1);self.0.health=i32::from(raw)+1;raw}
 fn set_counter(&mut self,value:i16){self.0.health=i32::from(value)+1;}
 fn set_gate(&mut self,value:i16){self.0.collision_code=value as i8;}
 fn set_model(&mut self,value:i32){self.0.model_id=value;}
 fn set_smoke_timer(&mut self,value:i16){self.0.smoke_ticks=value;}
}
struct Host<'a,'b>{rows:&'a mut[SourceSceneObject],services:Services<'b>}
impl Runtime for Host<'_,'_>{
 type Error=String;
 fn impact(&mut self,model:i32,point:[i32;3])->Result<(),String>{self.services.items.spawn_impact_flash(model,point,self.services.camera)?;Ok(())}
 fn sound(&mut self,id:i32,volume:i32,pitch:i32)->Result<(),String>{self.services.sounds.push(id,volume,pitch);Ok(())}
 fn advance_first_fuel(&mut self)->Result<bool,String>{
  //15C has no physical collider definition: its actual model word belongs
  //to this canonical ordered scene row, not a normalized Prop copy.
  if let Some(row)=self.rows.iter_mut().find(|row|row.model_id==0x15c){row.model_id=0x15d;Ok(true)}else{Ok(false)}
 }
 fn feedback(&mut self,frames:i32,shake:i32)->Result<(),String>{self.services.run.prop_effect_frames=frames;self.services.run.prop_shake=shake;Ok(())}
 fn random_word(&mut self)->Result<u32,String>{Ok(self.services.combat.shared_random_word())}
 fn fragment(&mut self,model:i32,point:[i32;3],heading:i16)->Result<(),String>{self.services.effects.fixture_directed_fragment(self.services.exe,model,point,heading,self.services.combat)}
 fn part(&mut self,model:i32,point:[i32;3],heading:i16)->Result<(),String>{self.services.items.spawn_loose_part(model,point,heading)?;Ok(())}
}
pub(super) fn hit(prop:&mut Prop,point:[i32;3],credit:Option<&mut i16>,rows:&mut[SourceSceneObject],services:Services<'_>)->Result<i32,String>{
 if prop.collision_code!=22{return Err("security-door contact requires actual callback22".into())}
 pc_security_door::hit(&mut Door(prop),point,credit,&mut Host{rows,services})
}
