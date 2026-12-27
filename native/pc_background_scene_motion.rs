//!Passive registered scene callbacks40CD70/40CD90/40CDE0. No new clock,
//!effects, audio, contacts or RNG. Caller lends the actual scene cell.
use crate::{pc_scene_static_initializer::SourceSceneObject,pc_model_initial_height::ModelInitialHeight};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Callback{Scroll,Aircraft,Cloud}
impl Callback{pub fn from_address(address:u32)->Option<Self>{match address{0x40cd70=>Some(Self::Scroll),0x40cd90=>Some(Self::Aircraft),0x40cde0=>Some(Self::Cloud),_=>None}}}
pub fn advance(row:&mut SourceSceneObject,callback:Callback,tick:i32,height:ModelInitialHeight,mut sine:impl FnMut(usize)->Result<i32,String>)->Result<(),String>{
 match callback{
  Callback::Scroll=>{let next=row.position.z.wrapping_sub(0x600000);row.position.z=if next<=-0x20000000{0x16000000}else{next};},
  Callback::Aircraft=>{
   let angle=(sine((tick&0x7ff)as usize)?as i16).wrapping_shl(1);
   row.orientation.yaw=angle as u16;
   //ASM40CDC0 shifts the BYTE offset by5: i16 index is<<4.
   let wave=sine(((tick&0x7f)as usize)<<4)?;
   row.position.y=(i32::from(height.integer_units()).wrapping_shl(11).wrapping_add(wave)).wrapping_shl(5);
  },
  Callback::Cloud=>{row.orientation.yaw=((sine(((tick&0xff)as usize)<<3)?as i16)>>1)as u16;},
 }Ok(())
}
