//!435790 airborne ordinary actor continuation. Height/velocity are borrowed
//!canonical owners; selection and item/audio callbacks complete synchronously.
pub trait Host{
 type Error;
 fn action(&self)->i32;
 fn next_frame(&self)->i32;
 fn linked_item(&self)->Option<usize>;
 fn mark_item_landed(&mut self,slot:usize)->Result<(),Self::Error>;
 fn select(&mut self,requested:i32)->Result<(),Self::Error>;
 fn sound(&mut self,id:i32,volume:i32,pitch:i32)->Result<(),Self::Error>;
}
pub fn advance<H:Host>(world_y:&mut i32,velocity:&mut i8,stage_index:i32,terminal_speed:i8,host:&mut H)->Result<(),H::Error>{
 *world_y=world_y.wrapping_add(i32::from(*velocity).wrapping_mul(65536));
 *velocity=velocity.wrapping_add(4);
 if *velocity>terminal_speed{*velocity=terminal_speed;}
 if *world_y>=0{
  *world_y=0;
  if let Some(slot)=host.linked_item(){host.mark_item_landed(slot)?;}
  let requested=if host.action()==0xcb{0xcc}else{0xce};
  host.select(requested)?;
  if stage_index==8{host.sound(0xe6,255,0x1800)?;}
 }
 //Landing selection can change both actual fields; do not inspect an old
 //cursor or restart the former falling action after the synchronous call.
 if host.next_frame()==-1{host.select(host.action())?;}
 Ok(())
}

