//!Admitted player entity ownership, independent of physical input devices.
use bevy::prelude::*;
#[derive(Resource,Clone,Debug)]
pub(crate) struct SessionPlayers { actors:Vec<Entity> }
impl SessionPlayers {
    pub(crate) fn solo(actor:Entity)->Self{Self{actors:vec![actor]}}
    ///Published by the validated two-bundle transaction, never a living scan.
    pub(crate) fn paired(actors:[Entity;2])->Self{assert_ne!(actors[0],actors[1],"pair publication has distinct entities");Self{actors:actors.to_vec()}}
    pub(crate) fn validate(&self,world:&World)->Result<(),String>{
        for(index,&entity)in self.actors.iter().enumerate(){
            if world.get::<super::Player>(entity).is_none()||world.get::<super::ActorSlot>(entity)!=Some(&super::ActorSlot(index as u8)){
                return Err("admitted session player entity/slot mismatch".into())
            }
        }Ok(())
    }
    pub(crate) fn entities(&self)->&[Entity]{&self.actors}
    pub(crate) fn count(&self)->usize{self.actors.len()}
}
