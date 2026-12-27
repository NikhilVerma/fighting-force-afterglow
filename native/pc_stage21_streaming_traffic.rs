//! Synchronous41E770/41F2E0. Every service sees the live canonical object.
//! No allocated-channel prediction and no final copied-row writeback.
use crate::pc_collision_math::{sin,cos};
pub trait World{
 fn position(&self)->[i32;3];fn set_position(&mut self,v:[i32;3]);
 fn heading(&self)->i16;fn set_heading(&mut self,v:i16);
 fn set_pitch(&mut self,v:i16);
 fn start_tick(&self)->i16;fn set_start_tick(&mut self,v:i16);
 fn speed(&self)->i16;fn set_speed(&mut self,v:i16);
 fn skid_channel(&self)->i16;fn set_skid_channel(&mut self,v:i16);
 fn engine_channel(&self)->i16;fn set_engine_channel(&mut self,v:i16);
 fn tick(&self)->i32;fn stage_state(&self)->i32;fn script_locked(&self)->bool;
 fn gate_blocked(&mut self,z:i32)->Result<bool,String>;
 fn spatial(&mut self)->Result<(i32,i32),String>;
 fn play(&mut self,sound:i32,volume:i32,pitch:i32)->Result<i32,String>;
 fn stop(&mut self,channel:i32)->Result<(),String>;
 fn pitch(&mut self,channel:i32,value:i32)->Result<(),String>;
 fn volume(&mut self,channel:i32,value:i32,pan:i32)->Result<(),String>;
 fn set_stage_state(&mut self,value:i32)->Result<(),String>;
 fn set_active_car(&mut self)->Result<(),String>;
 fn unlock(&mut self)->Result<(),String>;
 fn first_break_target(&self)->Result<Option<usize>,String>;
 ///Actual41E770 nine ordered RNG/effect calls, feedback then modelA2→A3.
 fn break_target(&mut self,index:usize)->Result<(),String>;
 fn wheel_dust(&mut self)->Result<(),String>;
 fn settled_dust(&mut self)->Result<(),String>;
 ///Actual allAD→AE writes BEFORE sound stops and crash feedback after plays.
 fn crash_models(&mut self)->Result<(),String>;
 fn crash_feedback(&mut self)->Result<(),String>;
 ///Taxi requires kind1 link and calls end record if absent.
 fn taxi_contact(&mut self)->Result<(),String>;
 ///Daycar skips409210 if no matching link.
 fn daycar_contact(&mut self)->Result<(),String>;
}
fn move_forward(exe:&[u8],w:&mut impl World,speed:i32)->Result<(),String>{
 let angle=((i32::from(w.heading())>>5)&2047)as usize;let mut p=w.position();
 p[0]=p[0].wrapping_sub(sin(exe,angle)?.wrapping_mul(speed));p[2]=p[2].wrapping_add(cos(exe,angle)?.wrapping_mul(speed));w.set_position(p);Ok(())
}
fn bounce(exe:&[u8],w:&mut impl World,age:i32,base:i32,shift:u32,height_shift:u32)->Result<(),String>{
 let pitch=-((sin(exe,((age-base)*128)as usize)?as i16)>>shift);w.set_pitch(pitch);
 let mut p=w.position();p[1]=(i32::from(pitch)&!63).wrapping_shl(height_shift);w.set_position(p);Ok(())
}
fn stop_channels(w:&mut impl World)->Result<(),String>{
 let skid=w.skid_channel();if skid!=0{w.stop(i32::from(skid)-1)?;w.set_skid_channel(0);}
 let engine=w.engine_channel();if engine!=0{w.stop(i32::from(engine)-1)?;w.set_engine_channel(0);}Ok(())
}
pub fn advance_taxi(exe:&[u8],w:&mut impl World)->Result<(),String>{
 let age=w.tick().wrapping_sub(i32::from(w.start_tick()));
 if w.engine_channel()>0{
  let (mut volume,pan)=w.spatial()?;
  if age>0{w.pitch(i32::from(w.engine_channel())-1,(age>>3).wrapping_mul(8).wrapping_add(0x1900))?;if age<65{volume=volume.wrapping_mul(age)>>6;}}
  w.volume(i32::from(w.engine_channel())-1,volume.wrapping_sub(80).clamp(0,255),pan)?;
 }
 if w.start_tick()==-1{
  if !w.script_locked()||w.stage_state()!=1||w.gate_blocked(0xec000000u32 as i32)?{return w.taxi_contact()}
  w.set_start_tick(w.tick()as i16);
  let channel=w.play(0x85,0,0x1900)?;w.set_engine_channel((channel as i16).wrapping_add(1));
  w.set_stage_state(w.stage_state().wrapping_add(1))?;
 }
 if age<10{return Ok(())}
 if age<90{
  let(turn,speed)=if age<40{(0,128)}else if age<70{(192,160)}else if age<80{(-1536,192)}else{(-128,256)};
  w.set_heading(w.heading().wrapping_add(turn));move_forward(exe,w,speed)?;
  if age==69{let channel=w.play(0x84,255,0x1600)?;w.set_skid_channel((channel as i16).wrapping_add(1));}
  if age>=70&&age&1!=0{w.wheel_dust()?;}
 }else if age<107{
  if age==90{stop_channels(w)?;if let Some(index)=w.first_break_target()?{w.play(0x87,255,0x1800)?;w.break_target(index)?;}}
  if age<98{bounce(exe,w,age,90,4,9)?}else{bounce(exe,w,age,98,5,8)?}
 }else{return w.settled_dust()}
 w.taxi_contact()
}
pub fn advance_daycar(exe:&[u8],w:&mut impl World)->Result<(),String>{
 let age=w.tick().wrapping_sub(i32::from(w.start_tick()));
 if w.engine_channel()!=0{
  let(volume,pan)=w.spatial()?;w.volume(i32::from(w.engine_channel())-1,volume.wrapping_sub(130).wrapping_add(age).clamp(0,255),pan)?;
  if age>95{w.pitch(i32::from(w.engine_channel())-1,0x1df8i32.wrapping_sub(age.wrapping_mul(8)))?;}
 }
 if w.start_tick()==-1{
  if !w.script_locked()||w.stage_state()!=4||w.gate_blocked(0xf4000000u32 as i32)?{return w.daycar_contact()}
  let channel=w.play(0x85,0,0x1b00)?;w.set_engine_channel((channel as i16).wrapping_add(1));w.set_start_tick(w.tick()as i16);w.set_active_car()?;
 }
 if age>=0{
  if age<112{
   let speed=if age<16{96}else if age<59{w.set_heading(w.heading().wrapping_sub(256));w.set_speed(129);129}else{if w.speed()<192{w.set_speed(w.speed().wrapping_add(8));}i32::from(w.speed())};move_forward(exe,w,speed)?;
   if age==90{let channel=w.play(0x84,255,0x1600)?;w.set_skid_channel((channel as i16).wrapping_add(1));}
  }else if age==112{
   w.crash_models()?;stop_channels(w)?;w.play(0x88,255,0x1800)?;w.play(0x9b,160,0x1800)?;w.crash_feedback()?;
  }else if age<129{if age<120{bounce(exe,w,age,112,4,9)?}else{bounce(exe,w,age,120,5,8)?}}
  else if age==129{w.unlock()?;}else{return Ok(())}
 }
 w.daycar_contact()
}
