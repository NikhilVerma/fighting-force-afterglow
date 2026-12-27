//!Source slot-ordered input for4042F0 focus and4043D0 target selection.
use super::*;
use crate::game::{ActorSlot,Body,Fighter,Player};
use crate::player_life::PlayerLives;

pub(crate) type CameraPlayerRows<'w,'s>=Query<'w,'s,(Entity,&'static ActorSlot,&'static Body,&'static Fighter,
    &'static crate::content::CharacterId,Option<&'static crate::game::EnemyBrain>),With<Player>>;

#[derive(Clone,Copy,Debug)]
pub(crate) struct CameraPlayers {
    rows:[StageCameraPlayer;2],
    count:usize,
    live:[bool;2],
}
impl CameraPlayers {
    ///The explicit admitted session supplies one or two entities in slot order.
    ///Dead/removed records retain coordinates:4043D0 still reads P0 for NPC
    ///angles when only P1 survives. Never substitute survivor or focus here.
    pub(crate) fn project(world:&World,entities:&[Entity])->Result<Self,String>{
        let lives=world.get_resource::<PlayerLives>().ok_or("camera PlayerLives absent")?;
        let mut out=Self::empty(entities.len())?;
        for(index,&entity)in entities.iter().enumerate(){
            if world.get::<Player>(entity).is_none(){return Err("camera admitted entity lacks Player marker".into())}
            out.record(index,*world.get::<ActorSlot>(entity).ok_or("camera player slot absent")?,
                world.get::<Body>(entity).ok_or("camera player retained Body absent")?,
                world.get::<Fighter>(entity).ok_or("camera player Fighter absent")?,
                *world.get::<crate::content::CharacterId>(entity).ok_or("camera player character absent")?,
                world.get::<crate::game::EnemyBrain>(entity),lives)?;
        }Ok(out)
    }
    pub(crate) fn project_query(rows:&CameraPlayerRows<'_,'_>,lives:&PlayerLives,entities:&[Entity])->Result<Self,String>{
        let mut out=Self::empty(entities.len())?;
        for(index,&entity)in entities.iter().enumerate(){
            let(_,slot,body,fighter,character,brain)=rows.get(entity).map_err(|_|"camera admitted player query owner absent")?;
            out.record(index,*slot,body,fighter,*character,brain,lives)?;
        }Ok(out)
    }
    fn empty(count:usize)->Result<Self,String>{
        if !(1..=2).contains(&count){return Err("camera requires one or two explicit player records".into())}
        Ok(Self{rows:[StageCameraPlayer{health:0,x:0,z:0};2],count,live:[false;2]})
    }
    fn record(&mut self,index:usize,slot:ActorSlot,body:&Body,fighter:&Fighter,character:crate::content::CharacterId,
        brain:Option<&crate::game::EnemyBrain>,lives:&PlayerLives)->Result<(),String>{
        if slot!=ActorSlot(index as u8){return Err("camera player identity/slot order mismatch".into())}
        let health=i16::try_from(fighter.health).map_err(|_|"camera player HP exceeds source signed16")?;
        let kind=crate::game::actor_presence::kind_from_owners(true,Some(character),brain,None,false,false)?;
        let present=crate::game::actor_presence::project(slot,true,kind,Some(lives))?.is_some();
        self.rows[index]=StageCameraPlayer{health,x:body.source_position.x,z:body.source_position.z};
        self.live[index]=present&&health>0;Ok(())
    }
    //Existing Solo adapters retain their exact valid-content projection.
    pub(super) fn solo(position:FixedPoint,health:i32)->Self{
        Self{rows:[StageCameraPlayer{health:health as i16,x:position.x,z:position.z},StageCameraPlayer{health:0,x:0,z:0}],count:1,live:[health>0,false]}
    }
    pub(super) fn rows(self)->[StageCameraPlayer;2]{self.rows}
    pub(super) fn count(self)->usize{self.count}
    pub(super) fn any_live(self)->bool{self.live.into_iter().any(|live|live)}
}


