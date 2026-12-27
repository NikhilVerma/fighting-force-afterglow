//!41D580/41D470 with live services and named canonical row fields.
use crate::pc_collision_math::{sin,cos};
#[derive(Clone,Copy,Debug)]pub enum Field{Heading,Pitch,Bank,Bob,Radius,Phase,EngineChannel,AttackChannel,BaseHeight,Passes}
///Computed source shot data. Native ground/heading repair never reads stack residue.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct ShotData{pub point:[i32;2],pub heading:u16}
pub trait World{
 fn position(&self)->[i32;3];fn set_position(&mut self,v:[i32;3]);fn set_model(&mut self,model:i32);
 fn field(&self,field:Field)->i16;fn set_field(&mut self,field:Field,value:i16);
 fn stage_state(&self)->i32;fn tick(&self)->i32;fn player_position(&self)->[i32;2];
 ///430F60 publishes its actual shared distance, subsequently visible to callees.
 fn aim(&mut self,target_units:[i32;2])->Result<i16,String>;fn distance(&self)->i32;
 fn random_word(&mut self)->u32;
 fn spatial(&mut self)->Result<(i32,i32),String>;
 fn play(&mut self,id:i32,volume:i32,pitch:i32)->Result<i32,String>;
 fn volume(&mut self,channel:i32,value:i32,pan:i32)->Result<(),String>;
 fn stop(&mut self,channel:i32)->Result<(),String>;
 fn camera_target(&mut self,active:bool)->Result<(),String>;fn unlock(&mut self)->Result<(),String>;
 fn projectile_effect(&mut self,x:i32,z:i32)->Result<(),String>;
 ///Actual437800 with model499, owner-1. Return and synchronous writes matter.
 fn projectile_query(&mut self,shot:ShotData)->Result<i32,String>;
 ///Actual40F7F0 reuses the query's same projectile packet.
 fn projectile_hit(&mut self,shot:ShotData)->Result<(),String>;
}
fn bob(exe:&[u8],w:&mut impl World)->Result<(),String>{use Field::*;let angle=w.field(Bob).wrapping_add(32)&2047;w.set_field(Bob,angle);let mut p=w.position();p[1]=sin(exe,angle as usize)?.wrapping_add(i32::from(w.field(BaseHeight))<<12).wrapping_shl(4);w.set_position(p);Ok(())}
fn approach(exe:&[u8],w:&mut impl World,target:[i32;2])->Result<(),String>{
 use Field::*;let old_pitch=w.field(Pitch);let old_bank=w.field(Bank);let heading=i32::from(w.field(Heading))>>5;
 let angle=w.aim(target)?;let delta=angle.wrapping_sub((heading<<5)as i16);
 if (-8192..=8192).contains(&delta){let delta=i32::from(delta.clamp(-4096,4096));let bank=i32::from(old_bank).wrapping_sub(delta.wrapping_add(i32::from(old_bank))>>4);let yaw=(heading.wrapping_sub(bank>>8)&2047)as usize;
 let desired=w.distance().wrapping_sub(3072).min(3072).wrapping_mul(4);let pitch=i32::from(old_pitch).wrapping_add(desired.wrapping_sub(i32::from(old_pitch))>>4);let speed=sin(exe,((pitch>>5)&2047)as usize)?>>7;
 let mut p=w.position();p[0]=p[0].wrapping_add(sin(exe,yaw)?.wrapping_mul(speed));p[2]=p[2].wrapping_sub(cos(exe,yaw)?.wrapping_mul(speed));w.set_position(p);w.set_field(Pitch,pitch as i16);w.set_field(Heading,(yaw<<5)as i16);w.set_field(Bank,bank as i16);
 }else{w.set_field(Heading,w.field(Heading).wrapping_add(delta>>4));}Ok(())
}
pub fn advance(exe:&[u8],w:&mut impl World)->Result<(),String>{
 use Field::*;let player=w.player_position();let target=[player[0]>>16,player[1]>>16];
 if w.stage_state()<3{return Ok(())}
 if w.field(EngineChannel)==0{let channel=w.play(0xf4,255,0x1800)?;w.set_field(EngineChannel,(channel as i16).wrapping_add(1));}
 else{let(volume,pan)=w.spatial()?;w.volume(i32::from(w.field(EngineChannel))-1,volume.wrapping_add(128).clamp(0,255),pan)?;}
 w.camera_target(true)?;
 match w.field(Phase){
  0=>{approach(exe,w,target)?;if w.distance()<3072{w.set_field(Phase,1);w.set_field(Bob,0);w.set_field(BaseHeight,(w.position()[1]>>16)as i16);}}
  phase @ (1|2|3)=>{
   let angle=w.aim(target)?;let desired=if phase==3{angle}else{angle.wrapping_add(8192)};
   //Phase2 draws after430F60 and before heading/pitch/bob writes.
   let spread=if phase==2{w.random_word()&0x200}else{0};
   let delta=desired.wrapping_sub(w.field(Heading)).clamp(-4096,4096);
   w.set_field(Heading,w.field(Heading).wrapping_add(delta>>if phase==1{4}else{3}));
   if phase==3{let desired=w.distance().wrapping_sub(3072).min(3072).wrapping_mul(4);w.set_field(Pitch,w.field(Pitch).wrapping_add((desired.wrapping_sub(i32::from(w.field(Pitch)))>>4)as i16));}
   else{w.set_field(Pitch,w.field(Pitch).wrapping_sub(w.field(Pitch)>>3));}
   bob(exe,w)?;
   if phase==1{if delta> -1024&&delta<1024{w.set_field(Phase,2);w.set_field(Radius,(w.distance()>>1)as i16);let channel=w.play(0xb5,255,0x1800)?;w.set_field(AttackChannel,(channel as i16).wrapping_add(1));}}
   else if phase==3{if delta> -1024&&delta<1024{w.set_field(Phase,0);let mut p=w.position();p[1]=i32::from(w.field(BaseHeight))<<16;w.set_position(p);}}
   else{
    if w.tick()&1==0{
     let shot_angle=((i32::from(angle).wrapping_add(8192).wrapping_add(spread as i32).wrapping_sub(0x2100)>>5)&2047)as usize;
     let radius=w.field(Radius);let dx=sin(exe,shot_angle)?.wrapping_mul(i32::from(radius)).wrapping_mul(2);let dz=cos(exe,shot_angle)?.wrapping_mul(i32::from(radius)).wrapping_mul(-2);
     w.set_field(Radius,radius.wrapping_add(128));if i32::from(w.field(Radius))>w.distance().wrapping_add(w.distance()>>1){w.set_field(Passes,w.field(Passes).wrapping_add(1));w.set_field(Radius,(w.distance()>>1)as i16);}
     let p=w.position();let x=dx.wrapping_add(p[0]);let z=dz.wrapping_add(p[2]);w.projectile_effect(x,z)?;
     //The source re-reads the row for query/hit after each synchronous callee.
     let p=w.position();let x=dx.wrapping_add(p[0]);let z=dz.wrapping_add(p[2]);
     if w.projectile_query(ShotData{point:[x,z],heading:(shot_angle<<5)as u16})? >=0{let p=w.position();w.projectile_hit(ShotData{point:[dx.wrapping_add(p[0]),dz.wrapping_add(p[2])],heading:(shot_angle<<5)as u16})?;}
     if w.random_word()&3==0{let volume=(w.random_word()&63)+16;let id=(w.random_word()&3)+0x89;w.play(id as i32,volume as i32,0x1880)?;}
    }
    if w.distance()>4096{w.set_field(Phase,3);}
    if w.field(Passes)>4{w.set_field(Phase,4);w.unlock()?;}
    let channel=w.field(AttackChannel);if channel!=0&&w.field(Phase)!=2{w.stop(i32::from(channel)-1)?;}
   }
  }
  4=>{w.camera_target(false)?;approach(exe,w,[0,0x7000])?;if w.distance()<3072{w.set_model(0x37);if w.field(AttackChannel)!=0{w.stop(i32::from(w.field(AttackChannel))-1)?;}if w.field(EngineChannel)!=0{w.stop(i32::from(w.field(EngineChannel))-1)?;}}}
  _=>{}
 }
 let mut p=w.position();p[0]=p[0].clamp(-0x10100000,0);w.set_position(p);Ok(())
}
