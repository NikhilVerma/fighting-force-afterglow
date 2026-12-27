//!41EF60 with source-ordered immediate services and one live owner.
use crate::pc_collision_math::{sin,cos};
pub trait World{
 fn position(&self)->[i32;3];fn set_position(&mut self,value:[i32;3]);
 fn heading(&self)->i16;fn set_heading(&mut self,value:i16);
 fn start_tick(&self)->i16;fn set_start_tick(&mut self,value:i16);
 fn channel_plus_one(&self)->i16;fn tick(&self)->i32;fn stage_state(&self)->i32;
 fn select_camera(&mut self)->Result<(),String>;
 fn play(&mut self,id:i32,volume:i32,pitch:i32)->Result<(),String>;
 fn stop(&mut self,handle:i32)->Result<(),String>;
 fn wheel_dust(&mut self)->Result<(),String>;
 fn unlock(&mut self)->Result<(),String>;
 ///41EF60 calls409210 only if a matching live linked control exists.
 fn contact_if_linked(&mut self)->Result<(),String>;
}
pub fn advance(exe:&[u8],w:&mut impl World)->Result<(),String>{
 let age=w.tick().wrapping_sub(i32::from(w.start_tick()));
 if w.start_tick()== -1{if w.stage_state()!=2{return w.contact_if_linked()}w.set_start_tick(w.tick()as i16);}
 if age<15{return Ok(())}
 let speed=if age<50{w.select_camera()?;Some(88)}
 else if age<60{if age==50{w.play(0xea,0x78,0x1c00)?;}w.set_heading(w.heading().wrapping_sub(512));Some(160)}
 else if age<140{if age==65{w.play(0xea,0xa2,0x1c00)?;}w.set_heading(w.heading().wrapping_sub(256));Some(280-age*2)}
 else{None};
 if let Some(speed)=speed{let angle=((i32::from(w.heading())>>5)&2047)as usize;let mut p=w.position();p[0]=p[0].wrapping_sub(sin(exe,angle)?.wrapping_mul(speed));p[2]=p[2].wrapping_add(cos(exe,angle)?.wrapping_mul(speed));w.set_position(p);}
 if(60..140).contains(&age){if age==85{w.play(0xe7,0x5f,0x1600)?;}if age>85&&age&1!=0{w.wheel_dust()?;}}
 if age>=140{if age!=140{return Ok(())}let channel=w.channel_plus_one();if channel!=0{w.stop(i32::from(channel)-1)?;}w.unlock()?;}
 w.contact_if_linked()
}
