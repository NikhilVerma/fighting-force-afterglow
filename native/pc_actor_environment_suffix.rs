//!42C560 environment tail, one registered control at a time in source order.
//!Caller supplies live eligibility distance and actual canonical scalar owners.
use crate::{pc_level_data::pe_offset,pc_stage0_door_heading};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Sound{pub id:i32,pub volume:i32,pub pitch:i32}
fn angle(exe:&[u8],table:u32,index:usize)->Result<i16,String>{let at=pe_offset(exe,table.checked_add(u32::try_from(index).map_err(|_|"control index overflow")?.checked_mul(2).ok_or("control table overflow")?).ok_or("control table overflow")?)?;let b=exe.get(at..at+2).ok_or("short environment target table")?;Ok(i16::from_le_bytes([b[0],b[1]]))}
///The scene+1E latch is distinct from the two shared global opening/hold words.
#[allow(clippy::too_many_arguments)]
pub fn advance_control(exe:&[u8],stage:i32,index:usize,nearest:i32,phase:i32,stage0_near:i16,heading:&mut i16,latch:&mut i16,opening:&mut i32,hold:&mut i32,random:&mut impl FnMut()->u32,sound:&mut impl FnMut(Sound))->Result<(),String>{
 if !matches!(stage,0|1|3|17){return Err("no42C560 environment suffix for source stage".into())}
 if stage==17{crate::pc_aircraft_door::update_control_fields(opening,hold,nearest,phase,heading);return Ok(())}
 let near=if stage==3&&phase>0{false}else{nearest<0x180};
 let target=if stage==0{if near{stage0_near}else{pc_stage0_door_heading::far_target(exe,index)?}}
 else if stage==1{
  let target=angle(exe,if near{0x46bca0}else{0x46bcb0},index)?;
  if near{
   if index==4{*hold=60;if *opening==0{sound(Sound{id:0x7d,volume:255,pitch:0x1900})}if *opening<32{*opening=opening.wrapping_add(2)}}
   else if *latch==0{sound(Sound{id:0x6d,volume:0x7f,pitch:0x1b00});*latch=1}
  }else if index==4{
   if *hold>0{*hold-=1}if *hold==0{if *opening==32{let word=random();sound(Sound{id:0x7d,volume:255,pitch:(word&0x1ff)as i32+0x1800})}if *opening>0{*opening=opening.wrapping_sub(2)}}
  }else{let delta=target.wrapping_sub(*heading);if *latch==1&&delta> -0x200&&delta<0x200{let word=random();sound(Sound{id:0x6e,volume:0x4f,pitch:(word&0x1ff)as i32+0x1a00});*latch=0}}
  target
 }else{
  if near{if *latch==0{sound(Sound{id:0x6d,volume:0x7f,pitch:0x1b00});*latch=1}angle(exe,0x46bcc0,index)?}
  else{let delta=0i16.wrapping_sub(*heading);if *latch==1&&delta> -0x200&&delta<0x200{let word=random();sound(Sound{id:0x6e,volume:0x4f,pitch:(word&0x1ff)as i32+0x1a00});*latch=0}0}
 };
 pc_stage0_door_heading::smooth_heading(heading,target);Ok(())
}
///Final-wave player gate is literal1; the native source mode supports player0.
pub fn force_player_near(stage:i32,gate:u8,players_z:&[i32])->bool{gate==1&&players_z.iter().any(|&z|match stage{0=>z<0x0a600000,1=>z< -0x04800000&&z> -0x07800000,_=>false})}
