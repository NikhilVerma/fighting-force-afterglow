//!Borrow exact admitted rows for shared440D40 tail work; never choose a survivor.
use super::*;
use crate::game::{ActorSlot,PlayerSlot,player_session::SessionPlayers};
use crate::player_life::PlayerRunTerminal;
use crate::world_collision::FixedPoint;

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct StagePlayers<'w,'s>{
    session:Option<Res<'w,SessionPlayers>>,
    terminal:Option<Res<'w,PlayerRunTerminal>>,
    actors:Query<'w,'s,(Entity,&'static ActorSlot,&'static Body,&'static mut Fighter),(With<Player>,Without<Enemy>)>,
}
#[derive(Clone,Copy)]
struct PlayerRow{entity:Entity,position:FixedPoint,health:i16,maximum:i16,bonus:i16}
pub(super) struct PlayerRows{rows:[Option<PlayerRow>;2],count:usize}
impl StagePlayers<'_,'_>{
    /// 404140, 4040E0 and 4042F0 all read the two source slots in order.
    pub(crate) fn gate(&self) -> Result<fighting_force_pc_core::pc_stage_control::PlayerGate, String> {
        Ok(self.snapshot()?.gate())
    }
    pub(super) fn terminal_returned(&self)->bool{self.terminal.as_ref().is_some_and(|terminal|terminal.emitted())}
    pub(super) fn snapshot(&self)->Result<PlayerRows,String>{
        let convert=|(entity,slot,body,fighter):(Entity,&ActorSlot,&Body,&Fighter),index:usize|->Result<PlayerRow,String>{
            if usize::from(slot.0)!=index{return Err("stage tail entity/owner mismatch".into())}
            Ok(PlayerRow{entity,position:body.source_position,health:source_health(fighter.health),
                maximum:fighter.maximum_health as i16,bonus:fighter.bonus_tokens})
        };
        let mut rows=[None;2];
        let count=if let Some(session)=self.session.as_ref(){
            if !(1..=2).contains(&session.count()){return Err("stage tail unsupported player roster".into())}
            for(index,&entity)in session.entities().iter().enumerate(){
                rows[index]=Some(convert(self.actors.get(entity).map_err(|_|"stage tail admitted player missing")?,index)?);
            }session.count()
        }else{
            //Deliberate legacy Solo fixture/host adapter, never pair inference.
            rows[0]=Some(convert(self.actors.single().map_err(|_|"stage tail requires explicit pair membership or one Solo row")?,0)?);1
        };
        Ok(PlayerRows{rows,count})
    }
    pub(super) fn write_exit_players(&mut self,rows:&PlayerRows,source:&StageExit,lives:&mut PlayerLives){
        for(index,row)in rows.rows.iter().enumerate(){
            let Some(row)=row else{continue};let updated=source.players[index];
            let(_,_,_,mut fighter)=self.actors.get_mut(row.entity).expect("validated same-system player row");
            fighter.health=i32::from(updated.health);fighter.bonus_tokens=updated.bonus_remaining;
            let life=lives.get_mut(PlayerSlot::new(index as u8).expect("fixed player owner"));
            life.score=updated.score;life.next_life_score=updated.next_life_score;life.remaining=updated.lives;
        }
    }
}
fn source_health(health:i32)->i16{health.clamp(i16::MIN as i32,i16::MAX as i32)as i16}
impl PlayerRows{
    pub(super) fn count(&self)->usize{self.count}
    pub(super) fn gate(&self)->fighting_force_pc_core::pc_stage_control::PlayerGate{
        fighting_force_pc_core::pc_stage_control::PlayerGate{player_count:self.count as i32,
            positions:self.rows.map(|row|row.map_or((0,0),|row|(row.position.x,row.position.z))),
            health:self.rows.map(|row|row.map_or(0,|row|row.health))}
    }
    ///4041A0: Solo strict <; every living count2 row accepts equality.
    pub(super) fn before_z(&self,threshold:i32)->bool{
        let gate=self.gate();if self.count==1{gate.positions[0].1<threshold}else{
            !(gate.health[0]>0&&threshold<gate.positions[0].1)&&!(gate.health[1]>0&&threshold<gate.positions[1].1)
        }
    }
    pub(super) fn exit_actors(&self)->[ExitActor;2]{self.rows.map(|row|row.map_or(ExitActor::default(),|row|
        ExitActor{x_fixed:row.position.x,z_fixed:row.position.z,health:row.health}))}
    pub(super) fn exit_actors_with_health(&self,players:&[ExitPlayer;2])->[ExitActor;2]{
        let mut actors=self.exit_actors();for(index,actor)in actors.iter_mut().enumerate().take(self.count){actor.health=players[index].health;}actors
    }
    pub(super) fn read_exit_players(&self,source:&mut StageExit,lives:&PlayerLives){
        for(index,row)in self.rows.iter().enumerate(){
            let Some(row)=row else{continue};let life=lives.get(PlayerSlot::new(index as u8).expect("fixed player owner"));
            let player=&mut source.players[index];player.health=row.health;player.maximum_health=row.maximum;
            player.bonus_remaining=row.bonus;player.score=life.score;player.next_life_score=life.next_life_score;player.lives=life.remaining;
        }
    }
}
