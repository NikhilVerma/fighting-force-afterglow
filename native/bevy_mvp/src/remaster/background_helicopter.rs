//! Native407880 service on the actual canonical helicopter row.
use super::*;
use fighting_force_pc_core::{pc_background_helicopter::{self,HelicopterAudio},pc_vehicle_audio::{ListenerPose,VehicleAudioCommand,spatialize_vehicle_loop}};
struct Audio<'a>{exe:&'a[u8],listener:ListenerPose,sounds:&'a mut SoundCueQueue}
impl HelicopterAudio for Audio<'_>{
    fn play_loop(&mut self,s:i32,v:i32,p:i32)->Result<i32,String>{Ok(self.sounds.play(s,v,p))}
    fn update_loop(&mut self,handle:i32,position:[i32;3])->Result<(),String>{
        let(volume,pan)=spatialize_vehicle_loop(self.exe,self.listener,position[0],position[2])?;
        self.sounds.push_vehicle_command(VehicleAudioCommand::UpdateChannel{handle,volume,pan});Ok(())
    }
}
pub(crate) fn advance_world_slot(world:&mut World,slot:usize)->Result<(),String>{
    let mut query=world.query_filtered::<(&ActorSlot,&Body),With<Player>>();
    let mut players=query.iter(world).filter(|(slot,_)|slot.0==0);
    let(_,body)=players.next().ok_or("background helicopter requires actual player0")?;
    let player=[body.source_position.x,body.source_position.z];
    if players.next().is_some(){return Err("background helicopter has duplicate player0 owners".into())}
    let camera=world.get_resource::<CameraHeading>().ok_or("background helicopter camera absent")?.pose();
    let listener=ListenerPose{x:camera.offset[0],z:camera.offset[2],heading:camera.yaw as u16};
    world.resource_scope(|world,mut objects:Mut<crate::scripted_object_runtime::SequenceObjects>|{
        let exe=objects.executable_arc();let row=objects.ordered_rows_mut().get_mut(slot).ok_or("background helicopter source slot absent")?;
        if fighting_force_pc_core::pc_item_update_registry::callback_address(row.model_id)?!=Some(0x407880){return Err("selected row has no407880 callback".into())}
        let mut sounds=world.resource_mut::<SoundCueQueue>();
        pc_background_helicopter::advance(&exe,row,player,&mut Audio{exe:&exe,listener,sounds:&mut sounds})
    })
}


