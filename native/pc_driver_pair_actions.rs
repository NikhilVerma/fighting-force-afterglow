//! Type32 C70F20 overrides402440/402570/402600. Services borrow real pair,
//! body, heading and playback owners; no actor/animation simulation is stored.
use crate::{pc_collision_math::{sin,cos,enemy_angle_and_distance},pc_enemy_target::turn_toward_target,pc_level_data::pe_offset};
pub const DESTINATION:[i32;2]=[-0x04c0_0000,0x01b0_0000];
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Transform{pub position:[i32;2],pub heading:u16}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct CarryOffset{pub local_x:i16,pub local_z:i16}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum SelectionGateway{Direct,Player}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Action{Decide,Lift,Carry}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct ThrowPair{pub holder:i32,pub victim:i32}
pub fn throw_pairs(exe:&[u8])->Result<Vec<ThrowPair>,String>{
 fn word(exe:&[u8],va:u32)->Result<i32,String>{let at=pe_offset(exe,va)?;Ok(i32::from_le_bytes(exe.get(at..at+4).ok_or("short driver throw table")?.try_into().unwrap()))}
 let count=usize::try_from(word(exe,0x460060)?).map_err(|_|"negative driver throw count")?;if count==0{return Err("empty driver throw table".into())}
 (0..count).map(|index|{let offset=u32::try_from(index).map_err(|_|"driver throw index overflow")?.checked_mul(8).ok_or("driver throw table offset overflow")?;Ok(ThrowPair{holder:word(exe,0x460048+offset)?,victim:word(exe,0x46004c+offset)?})}).collect()
}
///44E1C0: capture integral stage displacement in the holder's local axes.
pub fn capture_offset(exe:&[u8],holder:Transform,victim:Transform)->Result<CarryOffset,String>{
 let dx=(victim.position[0]>>16).wrapping_sub(holder.position[0]>>16);let dz=(victim.position[1]>>16).wrapping_sub(holder.position[1]>>16);
 let s=sin(exe,holder.heading as usize)?;let c=cos(exe,holder.heading as usize)?;
 Ok(CarryOffset{local_x:(c.wrapping_mul(dx).wrapping_add(s.wrapping_mul(dz))>>15)as i16,local_z:(c.wrapping_mul(dz).wrapping_sub(s.wrapping_mul(dx))>>15)as i16})
}
///44E230: no collision pass here; source directly commits the carried actor.
pub fn carried_transform(exe:&[u8],holder:Transform,offset:CarryOffset)->Result<Transform,String>{
 let heading=holder.heading.wrapping_neg()&0x7ff;let s=sin(exe,heading as usize)?;let c=cos(exe,heading as usize)?;let x=i32::from(offset.local_x);let z=i32::from(offset.local_z);
 Ok(Transform{position:[holder.position[0].wrapping_add(z.wrapping_mul(s).wrapping_add(x.wrapping_mul(c)).wrapping_mul(2)),holder.position[1].wrapping_add(z.wrapping_mul(c).wrapping_sub(x.wrapping_mul(s)).wrapping_mul(2))],heading:holder.heading^0x400})
}
pub trait Host{
 fn next_frame(&self)->i32;
 fn held_victim(&self)->Option<u8>;
 fn holder_transform(&self)->Transform;
 fn victim_transform(&self,victim:u8)->Result<Transform,String>;
 fn carry_offset(&self)->Result<CarryOffset,String>;
 fn set_carry_offset(&mut self,offset:CarryOffset)->Result<(),String>;
 fn set_holder_heading(&mut self,heading:u16)->Result<(),String>;
 fn place_victim(&mut self,victim:u8,transform:Transform)->Result<(),String>;
 fn unlink_and_credit(&mut self,victim:u8)->Result<(),String>;
 ///402440 writes GLOBAL player0+79, even if a different victim is held.
 fn set_player_zero_carry_mode(&mut self)->Result<(),String>;
 fn select_holder(&mut self,slot:i32,gateway:SelectionGateway)->Result<(),String>;
 fn select_victim(&mut self,victim:u8,slot:i32)->Result<(),String>;
 fn close_attack(&mut self)->Result<(),String>;
 fn random_word(&mut self)->Result<u32,String>;
}
fn alignment(exe:&[u8],holder:Transform)->Result<(i32,i16),String>{let a=enemy_angle_and_distance(exe,holder.position[0]>>16,holder.position[1]>>16,DESTINATION[0]>>16,DESTINATION[1]>>16)?;Ok((a.approximate_distance,(a.angle_u16 as i16).wrapping_sub((holder.heading as i16).wrapping_mul(32))))}
pub fn advance(exe:&[u8],action:Action,host:&mut impl Host)->Result<(),String>{
 match action{
  Action::Decide=>{
   if host.next_frame()!=-1{return Ok(())}let Some(victim)=host.held_victim()else{return host.close_attack()};
   let(distance,error)=alignment(exe,host.holder_transform())?;
   if distance>512&&(error< -0x1000||error>0x1000){host.select_holder(0xa7,SelectionGateway::Direct)?;host.set_player_zero_carry_mode()?;return host.select_victim(victim,0xac)}
   host.unlink_and_credit(victim)?;let pairs=throw_pairs(exe)?;let choice=(host.random_word()? as i32)%(pairs.len()as i32);let pair=pairs.get(usize::try_from(choice).map_err(|_|"negative driver throw choice")?).ok_or("driver throw choice outside table")?;
   host.select_holder(pair.holder,SelectionGateway::Direct)?;host.select_victim(victim,pair.victim)
  }
  Action::Lift=>{
   if host.next_frame()!=-1{return Ok(())}let Some(victim)=host.held_victim()else{return host.close_attack()};
   host.select_victim(victim,0x4d)?;host.select_holder(0xa9,SelectionGateway::Player)?;
   let offset=capture_offset(exe,host.holder_transform(),host.victim_transform(victim)?)?;host.set_carry_offset(offset)
  }
  Action::Carry=>{
   let Some(victim)=host.held_victim()else{return host.close_attack()};let holder=host.holder_transform();
   let turn=turn_toward_target(exe,holder.position[0],holder.position[1],holder.heading as i16,DESTINATION[0],DESTINATION[1])?;host.set_holder_heading(turn.heading_index as u16)?;
   let placed=carried_transform(exe,host.holder_transform(),host.carry_offset()?)?;host.place_victim(victim,placed)?;
   if host.next_frame()!=-1{return Ok(())}let(distance,error)=alignment(exe,host.holder_transform())?;
   if distance>256&&(error< -0x800||error>0x800){host.select_holder(0xa9,SelectionGateway::Player)?;return host.select_victim(victim,0x4d)}
   host.unlink_and_credit(victim)?;host.select_holder(0xb2,SelectionGateway::Direct)?;host.select_victim(victim,0xb8)
  }
 }
}

