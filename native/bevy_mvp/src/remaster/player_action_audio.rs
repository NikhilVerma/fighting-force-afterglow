//!Selected-player action audio state, independent of the animation clock.
//!Source410600 retains a logical slide sound handle;44E970 retires it on a
//!later controller entry after leaving the slide. Native state needs no +1 encoding.
use bevy::prelude::{Component,Entity,Query,Res,ResMut,With,error};
use super::{ActorSlot,CharacterId,Fighter,PlayerStride,PlayerEquipment,Player,
    PlayerLives,PlayerSlot,PlayerGrapple,CharacterAssets,WorldItems,player_action_selection};
use crate::game_audio::SoundCueQueue;
#[derive(Component,Clone,Copy,Debug,Default,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlayerActionAudio {
    #[serde(deserialize_with="required_checkpoint_option")]
    slide_loop:Option<i32>,
}
impl PlayerActionAudio {
    pub(crate) fn slide_loop_handle(&self)->Option<i32>{
        self.slide_loop
    }
    ///The actual controller prefix runs before held/death admission. A new
    ///selection does not stop audio until this next callback boundary.
    pub(super) fn before_action(&mut self,kind:i16,action:i32,sounds:&mut SoundCueQueue){
        if kind==2 && action!=0x43{
            if let Some(handle)=self.slide_loop.take(){sounds.stop(handle);}
        }
    }
    ///410600 callback only. The caller owns event_count and dust; neither a
    ///new clock nor an independent "already played" latch belongs here.
    pub(super) fn slide_frame(&mut self,kind:i16,event_count:i16,flags:u16,sounds:&mut SoundCueQueue){
        if event_count==0{
            if kind==2{
                self.slide_loop=Some(sounds.play(0x5c,0x50,0x1800));
                sounds.push(0x5d,0xff,0x1800);
            }else{sounds.push(0x39,0xff,0x1800);}
        }
        //Independent of count and kind, including the source Stop(-1) when
        //there is no retained loop. Do not add a loop-presence admission gate.
        if flags&0x800!=0{
            sounds.stop(self.slide_loop.take().unwrap_or(-1));
            sounds.push(0x5d,0xff,0x1800);
        }
    }
}


///44E99A..44E9D9 is before electrical, held and life transitions. The
///retained native entity may project source kind−1 through PlayerLives.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct ActionAudioPrefixParams<'w,'s> {
    player: Query<'w,'s,(Entity,&'static ActorSlot,&'static CharacterId,
        &'static Fighter,&'static PlayerStride,&'static PlayerEquipment,
        &'static mut PlayerActionAudio),With<Player>>,
    lives: Res<'w,PlayerLives>,
    grapple: Res<'w,PlayerGrapple>,
    art: Res<'w,CharacterAssets>,
    items: Res<'w,WorldItems>,
    sounds: ResMut<'w,SoundCueQueue>,
}
///Standalone adapter for isolated controller fixtures. Production uses the
///same selected-entity bridge once at callback entry, never the adapter.
pub(crate) fn advance(params:ActionAudioPrefixParams<'_,'_>) {
    let mut actors=params.player.iter().map(|(entity,..)|entity);
    let subject=actors.next().filter(|_|actors.next().is_none());
    drop(actors);
    prefix_for(subject,PlayerSlot::FIRST,params);
}
pub(crate) fn prefix_for(subject:Option<Entity>,owner:PlayerSlot,params:ActionAudioPrefixParams<'_,'_>) {
    let ActionAudioPrefixParams {mut player,lives,grapple,art,items,mut sounds}=params;
    let Some(subject)=subject else{return};
    let Ok((_entity,slot,character,fighter,stride,equipment,mut audio))=player.get_mut(subject) else{return};
    if PlayerSlot::new(slot.0)!=Ok(owner){error!("player action audio prefix owner/actor mismatch");return}
    let Some(kind)=character.player_source_kind() else{error!("player action audio prefix identity absent");return};
    let kind=match super::actor_presence::projected_kind(*slot,true,kind,Some(&lives)){
        Ok(kind)=>kind,Err(error)=>{error!("player action audio prefix presence: {error}");return}
    };
    //Do not resolve action assets for a source row which cannot stop a loop.
    if kind!=2 || audio.slide_loop_handle().is_none(){return}
    let action=match player_action_selection::current_for_request_for_owner(owner,*character,fighter,stride,
        equipment,&grapple,&art,&items){
        Ok(action)=>action,Err(error)=>{error!("player action audio prefix: {error}");return}
    };
    audio.before_action(kind,action,&mut sounds);
}

fn required_checkpoint_option<'de,D:serde::Deserializer<'de>,T:serde::Deserialize<'de>>(d:D)->Result<Option<T>,D::Error>{<Option<T> as serde::Deserialize>::deserialize(d)}


