//! Source41F240: randomized cross-traffic, followed by synchronous409210.
use crate::{pc_collision_math::{sin,cos},pc_level_data::pe_offset,pc_scene_static_initializer::SourceSceneObject};
pub trait Row{
 fn x(&self)->i32;fn z(&self)->i32;fn yaw(&self)->u16;
 fn set_x(&mut self,value:i32);fn set_z(&mut self,value:i32);fn set_yaw(&mut self,value:u16);fn set_model(&mut self,value:i32);
}
impl Row for SourceSceneObject{fn x(&self)->i32{self.position.x}fn z(&self)->i32{self.position.z}fn yaw(&self)->u16{self.orientation.yaw}fn set_x(&mut self,v:i32){self.position.x=v}fn set_z(&mut self,v:i32){self.position.z=v}fn set_yaw(&mut self,v:u16){self.orientation.yaw=v}fn set_model(&mut self,v:i32){self.model_id=v}}
pub trait World<R:Row>{
    fn random_word(&mut self)->u32;
    fn record_count(&self)->i32;
    fn record_links_scene(&self,index:usize)->Result<bool,String>;
    ///Source passes the end record when no link matches, even at count0.
    fn vehicle_contact(&mut self,index:usize,row:&mut R)->Result<(),String>;
}
pub fn advance<R:Row>(exe:&[u8],row:&mut R,world:&mut impl World<R>)->Result<(),String>{
 struct Adapter<'a,R:Row,W:World<R>>{row:&'a mut R,world:&'a mut W}
 impl<R:Row,W:World<R>> Row for Adapter<'_,R,W>{
  fn x(&self)->i32{self.row.x()}fn z(&self)->i32{self.row.z()}fn yaw(&self)->u16{self.row.yaw()}
  fn set_x(&mut self,v:i32){self.row.set_x(v)}fn set_z(&mut self,v:i32){self.row.set_z(v)}fn set_yaw(&mut self,v:u16){self.row.set_yaw(v)}fn set_model(&mut self,v:i32){self.row.set_model(v)}
 }
 impl<R:Row,W:World<R>> LiveWorld for Adapter<'_,R,W>{
  fn random_word(&mut self)->u32{self.world.random_word()}fn record_count(&self)->i32{self.world.record_count()}
  fn record_links_scene(&self,index:usize)->Result<bool,String>{self.world.record_links_scene(index)}
  fn vehicle_contact(&mut self,index:usize)->Result<(),String>{self.world.vehicle_contact(index,self.row)}
 }
 advance_live(exe,&mut Adapter{row,world})
}
///One live owner for native ECS adapters: no overlapping row/world borrows.
pub trait LiveWorld:Row{
 fn random_word(&mut self)->u32;
 fn record_count(&self)->i32;
 fn record_links_scene(&self,index:usize)->Result<bool,String>;
 fn vehicle_contact(&mut self,index:usize)->Result<(),String>;
}
pub fn advance_live(exe:&[u8],world:&mut impl LiveWorld)->Result<(),String>{
    if world.x()>0x1800_0000||world.x()< -0x1800_0000{
        world.set_yaw(world.yaw()^0x8000);
        let index=world.random_word()&7;let offset=pe_offset(exe,0x4677d8+index*4)?;
        world.set_model(i32::from_le_bytes(exe.get(offset..offset+4).ok_or("short cross-traffic model table")?.try_into().unwrap()));
    }
    let angle=((world.yaw() as i16 as i32>>5)&0x7ff)as usize;
    world.set_x(world.x().wrapping_sub(sin(exe,angle)?.wrapping_mul(192)));
    world.set_z(world.z().wrapping_add(cos(exe,angle)?.wrapping_mul(192)));
    let count=world.record_count();let mut index=0;
    while (index as i32)<count{if world.record_links_scene(index)?{break}index+=1;}
    world.vehicle_contact(index)
}
