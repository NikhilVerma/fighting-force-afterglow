//!External completion of an existing selected player action. No extra clock.
use super::*;
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(try_from="u16",into="u16")]
pub(crate) struct FinishSelectedAction{action:u16}
impl TryFrom<u16> for FinishSelectedAction{
    type Error=String;
    fn try_from(action:u16)->Result<Self,String>{if action>0x120{return Err("player completion action outside source table".into())}Ok(Self{action})}
}
impl From<FinishSelectedAction> for u16{fn from(value:FinishSelectedAction)->u16{value.action}}
impl FinishSelectedAction{
    pub(crate) fn source_slot(self)->i32{i32::from(self.action)}
    pub(crate) fn applies(self,action:i32)->bool{i32::from(self.action)==action}
}
#[derive(bevy::prelude::Component,Clone,Copy,Debug,Default,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlayerActionCompletion{
    #[serde(deserialize_with="required_pending")]
    pub(super) pending:Option<FinishSelectedAction>
}
fn required_pending<'de,D:serde::Deserializer<'de>>(d:D)->Result<Option<FinishSelectedAction>,D::Error>{
    serde::Deserialize::deserialize(d)
}
pub(crate) fn requested(completion:&PlayerActionCompletion,action:i32)->bool{
    completion.pending.is_some_and(|pending|pending.applies(action))
}
pub(crate) fn selection_accepted(completion:&mut PlayerActionCompletion){completion.pending=None;}
///Every identity/table/pose/component check precedes either player's write.
pub(crate) struct PreparedActionCompletions{rows:Vec<(Entity,ActorSlot,FinishSelectedAction)>}
impl PreparedActionCompletions{
    pub(crate) fn prepare(world:&World)->Result<Self,String>{
        let session=world.get_resource::<player_session::SessionPlayers>().ok_or("completion session absent")?;session.validate(world)?;
        let tick=world.get_resource::<StageRun>().ok_or("completion stage clock absent")?.ticks.checked_add(1).ok_or("completion clock overflow")?;
        let mut rows=Vec::new();
        for(index,&entity)in session.entities().iter().enumerate(){
            let slot=ActorSlot(index as u8);
            let completion=world.get::<PlayerActionCompletion>(entity).ok_or("completion semantic owner absent")?;
            let _=completion;
            world.get::<SimulationPose>(entity).ok_or("completion requires prior decoded SimulationPose")?;
            let(action,_)=ordered_movement_host::read_action_clock(world,entity,tick)?;
            let action=FinishSelectedAction::try_from(u16::try_from(action).map_err(|_|"negative selected player action")?)?;
            rows.push((entity,slot,action));
        }Ok(Self{rows})
    }
    pub(crate) fn publish(self,world:&mut World)->Result<(),String>{
        //Stage placement/heading writes do not change selected action identity.
        for(entity,slot,_)in &self.rows{
            if world.get::<Player>(*entity).is_none()||world.get::<ActorSlot>(*entity)!=Some(slot)
                ||world.get::<PlayerActionCompletion>(*entity).is_none(){return Err("completion publication owner changed".into())}
        }
        for(entity,_,request)in self.rows{world.get_mut::<PlayerActionCompletion>(entity).unwrap().pending=Some(request);}
        Ok(())
    }
}

///One selected identity view shared by callback and pose retention.
pub(crate) fn selected_action(owner:PlayerSlot,character:CharacterId,fighter:&Fighter,stride:&PlayerStride,
    equipment:&PlayerEquipment,grapple:&PlayerGrapple,enemy:&enemy_grab::EnemyGrab,art:&CharacterAssets,items:&WorldItems)->Result<i32,String>{
    if let Some(reaction)=stride.reaction{return Ok(reaction.clip.source_slot())}
    if let Some(action)=enemy.pair_for_victim(owner).and_then(|pair|pair.victim_action){return Ok(i32::from(action.slot))}
    player_action_selection::current_for_request_for_owner(owner,character,fighter,stride,equipment,grapple,art,items)
}

pub(crate) fn preserves_decoded(completion:Option<&PlayerActionCompletion>,slot:ActorSlot)->Result<bool,String>{
    if completion.and_then(|completion|completion.pending).is_none(){return Ok(false)}
    //Only an accepted selection supersedes this one-shot selected identity.
    //440A40 may unlink7A without selecting another action (notably STBY7).
    PlayerSlot::new(slot.0)?;
    Ok(true)
}

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct CompletionInputs<'w,'s>{
    art:Res<'w,CharacterAssets>,items:Res<'w,WorldItems>,grapple:Res<'w,PlayerGrapple>,enemy:Res<'w,enemy_grab::EnemyGrab>,
    rows:Query<'w,'s,(Entity,&'static ActorSlot,&'static CharacterId,&'static Fighter,&'static PlayerStride,
        &'static PlayerEquipment,Option<&'static SimulationPose>,&'static mut PlayerActionCompletion),With<Player>>,
}
impl CompletionInputs<'_,'_>{
    pub(crate) fn prepare(&self,entities:&[Entity])->Result<PreparedActionCompletions,String>{
        if !(1..=2).contains(&entities.len()){return Err("completion requires explicit one/two-player roster".into())}
        let mut rows=Vec::new();
        for(index,&entity)in entities.iter().enumerate(){
            let(_,slot,character,fighter,stride,equipment,pose,_)=self.rows.get(entity).map_err(|_|"completion player owner absent")?;
            if usize::from(slot.0)!=index||pose.is_none(){return Err("completion identity or prior decoded pose absent".into())}
            let action=selected_action(PlayerSlot::new(slot.0)?,*character,fighter,stride,equipment,&self.grapple,&self.enemy,&self.art,&self.items)?;
            let request=FinishSelectedAction::try_from(u16::try_from(action).map_err(|_|"negative completion action")?)?;
            rows.push((entity,*slot,request));
        }Ok(PreparedActionCompletions{rows})
    }
    pub(crate) fn publish(&mut self,prepared:PreparedActionCompletions){
        //No fallible service or external callback occurs between prepare and
        //this commit in the stage reset SystemParam invocation.
        for(entity,slot,request)in prepared.rows{
            let(_,actual,_,_,_,_,_,mut completion)=self.rows.get_mut(entity).expect("prepared completion owner");
            assert_eq!(*actual,slot);completion.pending=Some(request);
        }
    }
}

///437A60's protected119 guard sees external completion before asking the
///existing semantic owner for natural exhaustion. No fabricated frame index.
pub(crate) fn selection_admitted(completion:&PlayerActionCompletion,current:i32,natural:impl FnOnce()->Result<bool,String>)->Result<bool,String>{
    if requested(completion,current){Ok(true)}else{natural()}
}

