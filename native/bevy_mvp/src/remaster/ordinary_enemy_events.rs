//! Actor-typed ordinary NPC1000 effects and0400 held contacts. No animation clock.
use super::*;
use super::scripted_recovery::RecoveryActor;
use crate::actor_contact_history::ActorContactHistory;
use super::vulkan_outgoing::{OutgoingAttacker,ContactAttacker,OutgoingPlayer,OutgoingServices};


/// Animation event callback for one action slot, from the 289 entries at PC
/// 00c61ae0. 00433780, 004032a0 and 0044e970 all call through this table.
/// 0044e1b0 is a real empty PC function, not a missing callback.
pub(super) fn event_callback(slot: i32) -> Result<u32, String> {
    let index = usize::try_from(slot).ok();
    #[cfg(feature = "owner-data")]
    let handler = {
        let handlers = fighting_force_pc_core::pc_local_catalog::enemy_event_handlers()?;
        index.and_then(|index| handlers.get(index).copied())
    };
    
    handler.ok_or_else(|| format!("event action {slot:#x} is outside the PC table"))
}

#[derive(Clone,Copy)]
enum VoiceDecision{Fixed(fighting_force_pc_core::pc_combat_audio::CombatSoundRequest),Attack{kind:i16,strong:bool}}
impl VoiceDecision{
    fn request(self,word:u32)->fighting_force_pc_core::pc_combat_audio::CombatSoundRequest{match self{
        Self::Fixed(request)=>request,Self::Attack{kind,strong}=>fighting_force_pc_core::pc_combat_audio::actor_attack_voice(kind,strong,word),
    }}
    fn draws_word(self)->bool{matches!(self,Self::Attack{..})}
}
fn voice_decision_for(kind:i16,action:i32,events:u16)->Result<Option<VoiceDecision>,String>{
    use fighting_force_pc_core::pc_combat_audio::{self,CombatSoundRequest};
    let attack=|strong|Some(VoiceDecision::Attack{kind,strong});
    let fixed=|id|Some(VoiceDecision::Fixed(CombatSoundRequest{id,volume:255,pitch:0x1800}));
    Ok(match event_callback(action)?{
        0x44e1b0=>None,
        0x410210=>if events&0x8000!=0{None}else{pc_combat_audio::actor_light_swing_voice(kind).map(VoiceDecision::Fixed)},
        0x410350=>if events&0x8000!=0{None}else{fixed(0x16)},
        0x410310=>if events&0x800!=0{attack(true)}else{fixed(0xbc)},
        0x4102e0=>attack(events&0x800!=0),
        0x4103b0=>if events&0x8000!=0{None}else if events&0x800!=0{attack(true)}else if action!=0x21{attack(false)}else{None},
        other=>return Err(format!("ordinary event{other:08x} is not sound-only")),
    })
}
///Compatibility projection for the original84 rider sound/RNG fixtures.
pub(super) fn voice_decision(action:i32,events:u16)->Result<Option<(i32,bool)>,String>{
    Ok(voice_decision_for(44,action,events)?.map(|v|(v.request(0).id as i32,v.draws_word())))
}
pub(super) struct EventServices<'a>{pub art:&'a CharacterAssets,pub items:&'a mut WorldItems,
    pub effects:&'a mut WorldEffects,pub combat:&'a mut CombatDirector,pub sounds:&'a mut SoundCueQueue,
    pub camera:crate::camera_heading::CameraPose,pub geometry:super::cached_actor_geometry::GeometryView<'a>,pub cached_origin:[i32;3],pub cached_heading:u16}
pub(super) trait ReactionWorld{
    fn damage(&mut self,a:&mut RecoveryActor<'_>,s:&mut EventServices<'_>)->Result<(),String>;
    fn account(&mut self,a:&mut RecoveryActor<'_>,s:&mut EventServices<'_>)->Result<(),String>;
    fn owner_kind(&mut self,a:&RecoveryActor<'_>)->Result<i16,String>;
    fn feedback(&mut self,shake:Option<i32>,flash:Option<i32>)->Result<(),String>;
}
struct Reaction<'a,'actor,'service,W>{a:&'a mut RecoveryActor<'actor>,s:&'a mut EventServices<'service>,world:&'a mut W}
impl<W:ReactionWorld> Reaction<'_,'_,'_,W>{
    fn origin(&self)->[i32;3]{[self.a.body.source_position.x,self.a.elevation.source_fixed(),self.a.body.source_position.z]}
    fn point(&self,joint:u8)->Result<[i32;3],String>{self.s.geometry.joint(self.s.art,joint,self.s.camera)}
    fn kind(&self)->i16{self.a.brain.source_type}
}
impl<W:ReactionWorld> super::jet_reaction_events::Host for Reaction<'_,'_,'_,W>{
    fn ground(&mut self)->Result<(),String>{self.s.effects.reaction_ground([self.a.body.source_position.x,self.a.body.source_position.z]);Ok(())}
    fn drip(&mut self)->Result<(),String>{let p=self.point(1)?;self.s.effects.grabbed_throw_blood(self.kind(),p,self.a.brain.heading_index,self.s.combat);Ok(())}
    fn burst(&mut self,joint:bool,narrow:usize,wide:usize)->Result<(),String>{let p=if joint{self.point(1)?}else{self.origin()};
        self.s.effects.reaction_blood(self.kind(),p,self.a.brain.heading_index,narrow,wide,self.s.combat)}
    fn flash(&mut self)->Result<(),String>{let p=self.point(1)?;self.s.items.spawn_impact_flash(0x361,p,self.s.camera.yaw)?;Ok(())}
    fn sound(&mut self,id:i32,pitch:i32)->Result<(),String>{self.s.sounds.push(id,255,pitch);Ok(())}
    fn reaction_voice(&mut self)->Result<(),String>{let kind=self.kind();let word=self.s.combat.shared_random_word();
        if let Some(v)=fighting_force_pc_core::pc_combat_audio::actor_reaction_sound(kind,word){self.s.sounds.push(v.id as i32,v.volume as i32,v.pitch as i32);}Ok(())}
    fn impact_voice(&mut self)->Result<(),String>{let kind=self.kind();let v=fighting_force_pc_core::pc_combat_audio::actor_impact_sound(kind,||self.s.combat.shared_random_word());self.s.sounds.push(v.id as i32,v.volume as i32,v.pitch as i32);Ok(())}
    fn throw_voice(&mut self)->Result<(),String>{let pitch=0x1800-(self.s.combat.shared_random_word()&255)as i32;self.s.sounds.push(0x34,255,pitch);Ok(())}
    fn damage(&mut self)->Result<(),String>{self.world.damage(self.a,self.s)}
    fn account(&mut self)->Result<(),String>{self.world.account(self.a,self.s)}
    fn owner_kind(&mut self)->Result<i16,String>{self.world.owner_kind(self.a)}
    fn feedback(&mut self,s:Option<i32>,f:Option<i32>)->Result<(),String>{self.world.feedback(s,f)}
}
///Scope is explicit: these NPC kinds exclude player-only10210 writes and
///actor3's second B1 callback. Unsupported initialized handlers remain errors.
pub(super) fn dispatch(a:&mut RecoveryActor<'_>,s:&mut EventServices<'_>,world:&mut impl ReactionWorld)->Result<(),String>{
    if !fighting_force_pc_core::pc_actor_controller_wrappers::has_ordinary_clock(a.brain.source_type){return Err("ordinary events require actual433780/436490 family".into())}
    let action=a.animation.action();let events=a.animation.source_playback().events();let count=a.animation.action_event_count();
    if matches!(action,0x8c..=0x8e|0x93|0xb1|0xb4..=0xbd){
        return super::jet_reaction_events::run(super::jet_reaction_events::Event{action:action as u16,count,flags:u32::from(events)},&mut Reaction{a,s,world})
    }
    let voice=match event_callback(action)?{
        0x44e1b0|0x410210|0x410350|0x410310|0x4102e0|0x4103b0=>voice_decision_for(a.brain.source_type,action,events)?,
        0x4119d0=>{super::selected_hold_events::knee(a.brain.source_type,events,a.brain.heading_index,
            s.geometry,s.art,s.camera,s.items,s.effects,s.combat,s.sounds)?;None}
        0x411750=>{if count==0{let character=a.animation.character()?;
            let point=s.geometry.joint(s.art,2,s.camera)?;
            s.effects.shot_action_effect(i32::from(a.brain.source_type),a.brain.heading_index,point,s.combat)?;}None}
        //411850 emits on EVERY1000 callback, unlike C0's count-zero gate.
        //The callback owns casing242 only; the weapon action owns pellet rays.
        0x411850=>{let character=a.animation.character()?;
            let joint=if a.brain.source_type==2{3}else{2};
            let point=s.geometry.joint(s.art,joint,s.camera)?;
            s.effects.shotgun_action_effect(a.brain.source_type,a.brain.heading_index as u16,point,s.combat)?;None}
        0x411820=>{if count==0{s.sounds.push(0x1d,255,0x1800);}None}
        callback=>return Err(format!("ordinary action{action:x} initialized event{callback:08x} requires concrete join")),
    };
    if let Some(voice)=voice{let word=if voice.draws_word(){s.combat.shared_random_word()}else{0};let request=voice.request(word);s.sounds.push(request.id as i32,request.volume as i32,request.pitch as i32);}
    Ok(())
}

///42B4D0 over actual players in source-slot order. The supplied point must be
///438FB0/43A750's pre-controller held attachment, not a re-decoded new action.
pub(super) fn secondary_hit(attacker:impl Into<ContactAttacker>,contacts:&mut ActorContactHistory,
    item_slot:usize,point:[i32;3],players:&mut[OutgoingPlayer<'_>],mut s:OutgoingServices<'_>,tick:u64)->Result<bool,String>{
    let attacker=attacker.into();
    if players.iter().any(|p|p.present)&&s.grapple.is_none(){return Err("held contact lacks shared relation owner".into())}
    if !(fighting_force_pc_core::pc_actor_controller_wrappers::has_ordinary_clock(attacker.actor_type)||matches!(attacker.actor_type,48|50))
        ||u16::try_from(attacker.actor_type).ok().and_then(CharacterId::from_pc_actor_type)!=Some(attacker.character){return Err("secondary contact requires matching source controller identity".into())}
    let model=s.items.slots.get(item_slot).filter(|i|i.model_id>=0).ok_or("ordinary held event has no live right alias")?.model_id;
    let mut previous=None;
    for p in players{
        if previous.is_some_and(|slot|slot>=p.slot){return Err("ordinary held targets must be source-slot ordered".into())}previous=Some(p.slot);
        if !p.present || s.blocks_player_hit(attacker.slot, p.slot, tick)
            || !enemy_held_combat::can_hit_player(contacts.source_word(),p.action,point,FixedPoint{x:p.position[0],z:p.position[2]}){continue}
        s.items.spawn_impact_flash(0x361,point,s.camera.yaw)?;
        let[right,left]=p.cached_hands;p.equipment.release_special_hands(s.items,right,left)?;
        let broken=fighting_force_pc_core::pc_held_item_actor_contact::breakable_held_model(model);
        let(_,sound)=s.effects.enemy_held_to_player_hit(CharacterId::from_pc_actor_type(p.actor_type as u16).ok_or("secondary victim has no source character identity")?,point,p.heading.index,broken.map(|(_,fragment)|fragment),s.combat)?;
        s.sounds.push(sound.id as i32,sound.volume as i32,sound.pitch as i32);
        let damage_model=if let Some((after,_))=broken{s.items.slots[item_slot].model_id=after;s.sounds.push(0x72,255,0x1900);after}else{model};
        p.fighter.last_damage_from=Some(attacker.slot);
        if let Some(damage)=s.rules.enemy_held_model(s.exe,damage_model,attacker.slot,attacker.stats,p.fighter.stats,p.fighter.health,p.fighter.hit_total)?{
            s.commit_player_damage(attacker.slot, p, damage, tick);
        }
        //42B4D0 tests the post-damage signed health/hit total, passing
        //the ATTACKER to409180 before hand release/death/selection.
        if p.fighter.health<1||p.fighter.hit_total>0x30{
            if let Some(voice)=fighting_force_pc_core::pc_combat_audio::actor_strong_hit_voice(attacker.actor_type,||s.combat.shared_random_word()){
                s.sounds.push(voice.id as i32,voice.volume as i32,voice.pitch as i32);
            }
        }
        let reaction=if p.fighter.health<1{
            p.equipment.release_hands(s.items,right,left)?;let death=s.combat.actor_death_sound(p.actor_type);
            s.sounds.push(death.id as i32,death.volume as i32,death.pitch as i32);p.fighter.health=0;
            crate::hit_reaction::ReactionClip::FallRear
        }else{
            contacts.record_hit(p.slot);
            let reaction=enemy_held_combat::reaction(s.exe,FixedPoint{x:p.position[0],z:p.position[2]},p.heading.index,
                FixedPoint{x:attacker.position[0],z:attacker.position[2]},p.fighter.health as i16,p.fighter.hit_total)?;
            if p.fighter.hit_total>0x30{p.equipment.release_hands(s.items,right,left)?;p.fighter.hit_total=0;}
            reaction
        };
        if p.selection_accepted(s.art)? {
        p.fighter.attack=None;p.stride.moving=false;p.stride.turn_frame=None;p.contacts.clear();p.equipment.interrupt_pickup_and_use();
        p.stride.reaction=Some(HitReaction{clip:reaction,owner_slot:Some(attacker.slot),frame:1,entered_tick:tick});p.action=reaction.source_slot();
        }
        s.grapple.as_deref_mut().ok_or("held contact lacks shared relation owner")?.damage_holder_link(ActorSlot(p.slot));return Ok(true)
    }
    Ok(false)
}






