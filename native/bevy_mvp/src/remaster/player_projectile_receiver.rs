//! Explicit selected-player receiver for shared40F7F0 owned projectile hits.
//! Shooter borrows must end before borrowing the actual selected victim here.
use super::*;
use fighting_force_pc_core::{pc_item_projectile::Projectile,
    pc_item_projectile_selectors::ActorHitCandidate,pc_item_projectile_impacts::ActorImpactCandidate};

pub(crate) type Receivers<'w,'s>=Query<'w,'s,(
    Entity,&'static ActorSlot,&'static CharacterId,&'static mut Fighter,&'static Body,
    &'static mut PlayerStride,&'static mut PlayerHeading,&'static mut PlayerEquipment,
    Option<&'static SimulationPose>,&'static mut ActorContactHistory,
    Option<&'static mut crate::vulkan_runtime::PlayerContactCounter>,
    Option<&'static mut crate::actor_contact_effect::ActorContactEffect>,
    &'static crate::actor_elevation::ActorElevation,
    &'static crate::player_contact_grace::PlayerContactGrace,
    &'static mut super::player_action_completion::PlayerActionCompletion,
),(With<Player>,Without<Enemy>)>;

#[derive(Clone,Copy)]
pub(crate) struct Candidate {pub entity:Entity,pub actor:ActorSlot,pub ray:ActorHitCandidate,pub impact:ActorImpactCandidate}
#[derive(Clone,Copy,Debug)]
pub(crate) struct OwnedHit {
    pub owner:ActorSlot,pub owner_stats:crate::damage::FighterStats,
    pub victim:ActorSlot,pub projectile:Projectile,pub point:[i32;3],pub tick:u64,
}
///Current actor fields for both437800 and the independent40F7F0 rescan.
///This is an ephemeral input packet, not another mutable actor owner.
pub(crate) fn candidates(players:&Receivers<'_,'_>,motion:&crate::character_pose::PoseMotionParams,
    lives:&PlayerLives,art:&CharacterAssets,run:&StageRun,items:&WorldItems,
    grapple:&PlayerGrapple,enemy_grab:&enemy_grab::EnemyGrab,
)->Result<Vec<Candidate>,String>{
    let mut result=Vec::new();
    for(entity,slot,character,fighter,body,stride,_heading,equipment,previous,_contacts,counter,_electrical,elevation,source_lock,completion)in players.iter(){
        let owner=PlayerSlot::new(slot.0)?;
        let kind=character.player_source_kind().ok_or("player projectile candidate character is not playable")?;
        if super::actor_presence::project(*slot,true,kind,Some(lives))?.is_none()||fighter.health<=0{continue}
        if counter.is_none(){return Err("player projectile candidate lacks source contact-counter owner".into())}
        let selected=motion.for_actor(true,*slot,*character).map_err(|e|format!("projectile receiver bank: {e:?}"))?;
        let action=enemy_grab.pair_for_victim(owner).and_then(|p|p.victim_action).map(|a|i32::from(a.slot))
            .map_or_else(||player_held_victim_action_for_owner(owner,*character,fighter,stride,equipment,grapple,art,items),Ok)?;
        let retain=super::player_action_completion::preserves_decoded(Some(completion),*slot)?;
        let pose=if retain{previous.cloned().ok_or("completed projectile victim lacks prior pose")?}else{crate::character_pose::select_simulation_pose(art,selected,run,items,grapple,*slot,*character,
            fighter,body,Some(stride),Some(equipment),None,None,None,None,None,None,previous)};
        let root=missile_runtime::pose_root_y(art,*character,&pose)?;
        let a=grapple.links(*slot);let b=enemy_grab.links(*slot);
        if a.is_linked()&&b.is_linked()&&a!=b{return Err("player projectile candidate has conflicting pair owners".into())}
        let links=if a.is_linked(){a}else{b};
        result.push(Candidate{entity,actor:*slot,ray:ActorHitCandidate{animation_slot:action,root_y:root,
            height:elevation.source_fixed(),x_fixed:body.source_position.x,z_fixed:body.source_position.z,
            byte_78:links.held_by.map_or(-1,|s|s.0 as i8),byte_7a:links.holding.map_or(-1,|s|s.0 as i8),health:i16::try_from(fighter.health).map_err(|_|"player HP exceeds source word")?},
            impact:ActorImpactCandidate{kind,action,health:i16::try_from(fighter.health).map_err(|_|"player HP exceeds source word")?,
                x_fixed:body.source_position.x,z_fixed:body.source_position.z,
                projectile_immunity:source_lock.remaining() as i16}});
    }
    result.sort_by_key(|row|row.actor.0);Ok(result)
}

pub(crate) struct Services<'a,'m>{
    pub motion:&'a crate::character_pose::PoseMotionParams<'m>,pub lives:&'a PlayerLives,
    pub art:&'a CharacterAssets,pub geometry:Option<&'a cached_actor_geometry::ActorFrameGeometry>,
    pub camera:&'a CameraHeading,pub run:&'a StageRun,pub rules:&'a DamageRules,
    pub items:&'a mut WorldItems,pub pairs:&'a mut PlayerGrapple,pub enemy_pairs:&'a enemy_grab::EnemyGrab,
    pub effects:&'a mut WorldEffects,pub combat:&'a mut CombatDirector,
    pub sounds:&'a mut SoundCueQueue,pub god_mode:bool,
}
///Reusable by firearm/free-item/NPC callers after selecting the actual victim.
///Campaign38DE0 does no owner HUD/accounting write for a player victim.
pub(crate) fn receive(entity:Entity,hit:OwnedHit,players:&mut Receivers<'_,'_>,s:Services<'_,'_>)->Result<(),String>{
    if hit.owner.0>=8||hit.projectile.owner!=i16::from(hit.owner.0){return Err("owned player projectile source identity mismatch".into())}
    let(_,slot,character,mut fighter,body,mut stride,mut heading,mut equipment,visual,mut contacts,mut counter,mut electrical,elevation,_source_lock,mut completion)=
        players.get_mut(entity).map_err(|_|"selected projectile player receiver absent")?;
    if *slot!=hit.victim{return Err("selected projectile player receiver slot changed".into())}
    let owner=PlayerSlot::new(slot.0)?;
    let kind=character.player_source_kind().ok_or("projectile receiver is not playable")?;
    let _selected=s.motion.for_actor(true,*slot,*character).map_err(|e|format!("player impact bank: {e:?}"))?;
    let present=super::actor_presence::project(*slot,true,kind,Some(s.lives))?.is_some();
    let action=s.enemy_pairs.pair_for_victim(owner).and_then(|pair|pair.victim_action).map(|action|i32::from(action.slot))
        .map_or_else(||player_held_victim_action_for_owner(owner,*character,&fighter,&stride,&equipment,s.pairs,s.art,s.items),Ok)?;
    let cache=if let Some(cache)=s.geometry {cache.view(entity,*slot)}else{
        cached_actor_geometry::GeometryView::Decoded{character:*character,
            pose:visual.ok_or("player projectile receiver lacks retained pose")?,
            origin:[body.source_position.x,elevation.source_fixed(),body.source_position.z],heading:heading.index}
    };
    let hands=[cache.joint(s.art,3,s.camera.pose())?,cache.joint(s.art,2,s.camera.pose())?];
    let mut victim=vulkan_outgoing::OutgoingPlayer{completion:Some(&mut completion),electrical:electrical.as_deref_mut(),contacts:&mut contacts,body:None,
        slot:slot.0,present,actor_type:kind,position:[body.source_position.x,elevation.source_fixed(),body.source_position.z],
        radius:i16::try_from(fighting_force_pc_core::pc_free_item_actor_contact::actor_radius(kind).ok_or("player projectile radius absent")?).map_err(|_|"player radius exceeds source word")?,
        action,fighter:&mut fighter,stride:&mut stride,heading:&mut heading,equipment:&mut equipment,
        cached_hands:hands,contact_counter:&mut counter.as_deref_mut().ok_or("player projectile contact counter absent")?.0};
    let mut services=vulkan_outgoing::OutgoingServices{grapple:Some(s.pairs),frame_geometry:s.geometry,art:s.art,exe:s.art.executable(),rules:s.rules,
        camera:s.camera.pose(),items:s.items,effects:s.effects,combat:s.combat,sounds:s.sounds,god_mode:s.god_mode};
    vulkan_outgoing::projectile_player_with_accounting(hit.owner.0,hit.owner_stats,&hit.projectile,hit.point,
        &mut victim,&mut services,hit.tick,|_,_|Ok(()))
}
