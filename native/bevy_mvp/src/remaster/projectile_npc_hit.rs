//! Shared NPC adapter for PC0040f7f0's firearm and ordinary model branches.
//! Ray selection stays with the caller; this receives the independent impact
//! scan's victim and preserves the source drop/damage/effect/action order.
use crate::world_collision::FixedPoint;
use super::*;
use super::super::{BikeActor,MountedRider,EnemyStartupAction};
use super::super::enemy_grab::EnemyGrab;
use super::super::world_items::EnemyEquipment;
use crate::enemy_reaction::EnemyReactionClip;
use bevy::ecs::system::SystemParam;

#[derive(SystemParam)]
pub struct NpcProjectileSideEffects<'w,'s> {
    pub commands:Commands<'w,'s>,
    frame_geometry:Option<Res<'w,super::super::cached_actor_geometry::ActorFrameGeometry>>,
    controller_plan:Option<Res<'w,super::super::ordinary_actor_capability::ActorControllerPlan>>,
    grab:ResMut<'w,EnemyGrab>,
    mounted:Query<'w,'s,&'static MountedRider,With<Enemy>>,
    bikes:Query<'w,'s,&'static mut BikeActor,Without<Enemy>>,
    dedicated:super::super::DedicatedNpcActions<'w,'s>,
    elevations:Query<'w,'s,&'static mut crate::actor_elevation::ActorElevation,With<Enemy>>,
    generic:Query<'w,'s,(Entity,Option<&'static CharacterId>,Option<&'static mut EnemyReaction>,Option<&'static EnemyStartupAction>,
        Option<&'static mut super::super::npc_action_state::PendingNpcReaction>,&'static mut crate::actor_contact_history::ActorContactHistory),With<Enemy>>,
}

impl NpcProjectileSideEffects<'_,'_>{
    pub(crate) fn enemy_pairs(&self)->&EnemyGrab{&self.grab}
}

#[derive(Clone,Copy,Debug)]
pub struct NpcProjectileHit {
    pub owner:Entity,
    pub owner_slot:ActorSlot,
    pub victim:Entity,
    pub victim_slot:ActorSlot,
    pub model:i32,
    pub heading:u16,
    pub position:[i32;3],
    pub tick:u64,
}

#[derive(Clone,Copy,Debug)]
pub struct NpcProjectileOutcome {
    pub health:i32,
    pub hit_total:i16,
    pub reaction:Option<EnemyReactionClip>,
    pub particles:usize,
    pub flash:Option<usize>,
}

/// Synchronous reaction boundary shared by queued ordinary shots and direct
/// dedicated-controller rays. Implementations must commit the reaction before
/// returning; delayed damage/reaction queues do not satisfy this contract.
pub(crate) trait NpcProjectileCallbacks {
    fn is_dedicated(&self, victim:Entity)->bool;
    fn animation_slot(&self,victim:Entity,brain:&EnemyBrain,reaction:Option<&EnemyReaction>)->i32;
    ///Retained source skeleton for canonical actors, including undecoded10D.
    ///Legacy dedicated paths use their existing displayed-pose adapter.
    fn retained_hands(&self,_victim:Entity,_slot:ActorSlot,_art:&CharacterAssets,_position:FixedPoint,_heading:u16,_camera:crate::camera_heading::CameraPose)->Result<Option<[[i32;3];2]>,String>{Ok(None)}
    fn finalize(&mut self,hit:NpcProjectileHit,reaction:Option<EnemyReactionClip>,
        characters:&CharacterAssets)->Result<(),String>;
}
impl NpcProjectileCallbacks for NpcProjectileSideEffects<'_,'_> {
    fn is_dedicated(&self,victim:Entity)->bool {self.dedicated.get(victim).is_ok()}
    fn retained_hands(&self,victim:Entity,slot:ActorSlot,art:&CharacterAssets,position:FixedPoint,heading:u16,camera:crate::camera_heading::CameraPose)->Result<Option<[[i32;3];2]>,String>{
        if let Some(cache)=self.frame_geometry.as_deref(){let view=cache.view(victim,slot);return Ok(Some([view.joint(art,3,camera)?,view.joint(art,2,camera)?]))}
        if self.controller_plan.is_some(){return Err("projectile source plan requires pre-player frame geometry".into())}
        let Ok((_,_,_,Some(scripted)))=self.dedicated.get(victim)else{return Ok(None)};
        let elevation=self.elevations.get(victim).map_err(|_|"scripted projectile victim lacks actual elevation")?;
        let cache=super::super::cached_actor_geometry::CachedActorGeometry::sample(art,scripted,[position.x,elevation.source_fixed(),position.z],heading,camera)?;
        Ok(Some([cache.joint(art,3,camera)?,cache.joint(art,2,camera)?]))
    }
    fn animation_slot(&self,victim:Entity,brain:&EnemyBrain,reaction:Option<&EnemyReaction>)->i32 {
        NpcProjectileSideEffects::animation_slot(self,victim,brain,reaction)
    }
    fn finalize(&mut self,hit:NpcProjectileHit,reaction:Option<EnemyReactionClip>,characters:&CharacterAssets)->Result<(),String>{
        NpcProjectileSideEffects::finalize(self,hit,reaction,characters)
    }
}

impl NpcProjectileSideEffects<'_,'_> {
    pub(crate) fn current_action(&self,victim:Entity,brain:&EnemyBrain)->i32{
        if let Some((action,_))=super::super::owned_npc_action(&self.dedicated,victim).expect("projectile owned action invariant"){return action}
        self.generic.get(victim).map_or_else(|_|projectile_animation_slot(brain,None),
            |(_,_,reaction,startup,pending,_)|super::super::npc_action_state::action_slot(brain,reaction,startup,pending))
    }
    ///437800 reads the live sole animation root, independently of427BC0's
    ///prepared geometry. The latter is deliberately retained for hand joints.
    pub(crate) fn selector_root(&self,victim:Entity,brain:&EnemyBrain,character:CharacterId,
        pose:Option<&SimulationPose>,art:&CharacterAssets)->Result<i32,String>{
        if let Ok((playback,_,_,scripted))=self.dedicated.get(victim){
            if let Some(scripted)=scripted{
                if playback.is_some()||scripted.source_identity().0!=brain.source_type{return Err("firearm selector has contradictory scripted identity".into())}
                return Ok(scripted.roots()[0])
            }
            let playback=playback.ok_or("firearm selector lacks actual playback")?;
            if playback.source_identity().0!=brain.source_type{return Err("firearm selector playback identity mismatch".into())}
            return Ok(playback.roots()[0])
        }
        if brain.source_type==17{return Ok(0)} //42CAB0 null model, no38670.
        super::super::missile_runtime::pose_root_y(art,character,pose.ok_or("legacy firearm selector lacks actual pose")?)
    }
    pub(crate) fn selector_links(&self,slot:ActorSlot,player:&super::super::PlayerGrapple)->(i8,i8){
        super::super::missile_runtime::projectile_pair_links(slot,player,&self.grab)
    }
    pub(crate) fn current_height(&self,victim:Entity)->i32{
        self.elevations.get(victim).expect("projectile victim canonical worldY owner").source_fixed()
    }
    pub(crate) fn flush(&mut self){
        for (entity,_,_,_,pending,_) in &mut self.generic {
            if let Some(mut pending)=pending{pending.flush(&mut self.commands,entity);}
        }
    }
    fn animation_slot(&self, victim:Entity, brain:&EnemyBrain, reaction:Option<&EnemyReaction>) -> i32 {
        self.current_action(victim,brain)
    }

    fn select_reaction(&mut self,hit:NpcProjectileHit,reaction:EnemyReactionClip,characters:&CharacterAssets)->Result<(),String>{
        let(_,character,mut live_reaction,startup,mut pending,mut contacts)=self.generic.get_mut(hit.victim)
            .map_err(|_|"projectile victim lacks canonical action/history owner")?;
        if !super::super::select_dedicated_npc_action(&mut self.dedicated,hit.victim,reaction.source_slot(),characters,&mut self.commands,&mut contacts)?{
            let character=*character.ok_or("ordinary projectile victim lacks source character")?;
            let state=EnemyReaction::new(reaction,hit.owner,hit.tick,characters.bound_action_clip(character,reaction.source_slot() as u16).is_some());
            let mut pending=pending.take().ok_or("ordinary projectile victim lacks persistent pending owner")?;
            let mut action=super::super::npc_action_state::GenericNpcAction{reaction:live_reaction.as_deref_mut(),startup,pending:&mut pending};
            action.select(state,characters,character,&mut contacts)?;
        }
        Ok(())
    }

    fn finalize(&mut self,hit:NpcProjectileHit,reaction:Option<EnemyReactionClip>,characters:&CharacterAssets)->Result<(),String>{
        self.finalize_observed(hit,reaction,characters,|_,_|{})
    }
    ///Diagnostic observer at the same selection-attempt boundary used by the
    ///original37A60 probe. It has no gameplay/selection responsibility.
    fn finalize_observed(&mut self,hit:NpcProjectileHit,mut reaction:Option<EnemyReactionClip>,
        characters:&CharacterAssets,mut observe:impl FnMut(i32,bool)) -> Result<(),String> {
        super::super::owned_npc_character(&self.dedicated,hit.victim)?;
        if self.mounted.get(hit.victim).is_ok()&&!self.dedicated.get(hit.victim).is_ok_and(|(_,_,_,scripted)|scripted.is_some()){
            return Err("mounted projectile victim lacks its single scripted playback owner".into())
        }
        let dedicated=self.dedicated.get(hit.victim).is_ok();
        let mounted_cleared=self.generic.get(hit.victim).ok().and_then(|(_,_,_,_,p,_)|p)
            .is_some_and(|p|p.mounted_cleared);
        if !dedicated&&self.generic.get(hit.victim).ok().and_then(|(_,_,_,_,p,_)|p).is_none(){
            return Err("ordinary projectile victim lacks PendingNpcReaction owner".into());
        }
        if let Some(reaction)=reaction{observe(reaction.source_slot(),mounted_cleared);self.select_reaction(hit,reaction,characters)?;}
        //43A6A0 follows the normal reaction even on the already-FB early return.
        if !mounted_cleared&&let Ok(mounted)=self.mounted.get(hit.victim){
            self.elevations.get(hit.victim).map_err(|_|"mounted projectile victim lacks canonical worldY")?;
            self.bikes.get_mut(mounted.bike).map_err(|_|"mounted projectile victim lacks canonical bike")?.motion.unlink();
            let(_,_,_,_,Some(mut pending),_)=self.generic.get_mut(hit.victim).map_err(|_|"mounted projectile victim lacks pending owner")? else{
                return Err("mounted projectile victim lacks structural pending cell".into())
            };
            pending.mounted_cleared=true;
            self.commands.entity(hit.victim).remove::<MountedRider>();
            reaction=Some(EnemyReactionClip::MountedHit);
            observe(0x119,true);
            self.select_reaction(hit,EnemyReactionClip::MountedHit,characters)?;
        }
        //40F7F0/43A6A0 do not release this actor's held victim. In
        //particular mounted119 changes58, not78/7A. Recovery/death callbacks
        //own their later explicit pair release; keep the live directed links.
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
pub fn apply_pistol_npc(
    hit:NpcProjectileHit,
    fighter:&mut Fighter,body:&Body,brain:&mut EnemyBrain,character:CharacterId,
    equipment:&mut EnemyEquipment,reaction:Option<&EnemyReaction>,visual:Option<&SimulationPose>,
    characters:&CharacterAssets,camera:&CameraHeading,
    items:&mut WorldItems,effects:&mut WorldEffects,combat:&mut CombatDirector,
    sounds:&mut SoundCueQueue,side_effects:&mut NpcProjectileSideEffects,
) -> Result<NpcProjectileOutcome,String> {
    if !(499..=503).contains(&hit.model) {return Err("shared NPC pistol adapter requires model499..503".into());}
    apply_projectile_npc(hit,-60,None,fighter,body,brain,character,equipment,reaction,visual,
        characters,camera,items,effects,combat,sounds,side_effects,&[],crate::damage::Difficulty::Normal)
}

/// The caller resolves 0043c520's table strength at its executable boundary.
/// Models with no source damage call still knock down and release held items.
#[allow(clippy::too_many_arguments)]
pub fn apply_projectile_npc(
    hit:NpcProjectileHit,base_damage:i32,attacker_attack:Option<u8>,
    fighter:&mut Fighter,body:&Body,brain:&mut EnemyBrain,character:CharacterId,
    equipment:&mut EnemyEquipment,reaction:Option<&EnemyReaction>,visual:Option<&SimulationPose>,
    characters:&CharacterAssets,camera:&CameraHeading,
    items:&mut WorldItems,effects:&mut WorldEffects,combat:&mut CombatDirector,
    sounds:&mut SoundCueQueue,side_effects:&mut impl NpcProjectileCallbacks,executable:&[u8],
    difficulty:crate::damage::Difficulty,
) -> Result<NpcProjectileOutcome,String> {
    apply_projectile_npc_with_accounting(hit,base_damage,attacker_attack,fighter,body,brain,character,
        equipment,reaction,visual,characters,camera,items,effects,combat,sounds,side_effects,executable,
        |_,_,_|Ok(()),difficulty)
}

/// Exact00438de0 handoff after damage and before the victim continuation.
/// Callers provide live owner bookkeeping; the shared reaction code remains
/// identical for queued and synchronous projectiles.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_projectile_npc_with_accounting(
    hit:NpcProjectileHit,base_damage:i32,attacker_attack:Option<u8>,
    fighter:&mut Fighter,body:&Body,brain:&mut EnemyBrain,character:CharacterId,
    equipment:&mut EnemyEquipment,reaction:Option<&EnemyReaction>,visual:Option<&SimulationPose>,
    characters:&CharacterAssets,camera:&CameraHeading,
    items:&mut WorldItems,effects:&mut WorldEffects,combat:&mut CombatDirector,
    sounds:&mut SoundCueQueue,side_effects:&mut impl NpcProjectileCallbacks,executable:&[u8],
    mut accounting:impl FnMut(&mut WorldItems,&mut CombatDirector,&mut SoundCueQueue)->Result<(),String>,
    difficulty:crate::damage::Difficulty,
) -> Result<NpcProjectileOutcome,String> {
    let old_heading=brain.heading_index;
    let (pose_clip,pose_frame)=visual.map_or_else(
        ||(brain.motion_clip(),brain.motion_frame.saturating_sub(1)),
        |pose|(pose.clip.as_str(),pose.frame));
    //00438fb0 reads the cached pose; the hit-facing write must not rotate
    //the item-release point. This preserves the victim heading before impact.
    let dedicated=side_effects.is_dedicated(hit.victim);
    let retained_hands=side_effects.retained_hands(hit.victim,hit.victim_slot,characters,body.source_position,old_heading,camera.pose())?;
    let hands=|heading|if let Some(points)=retained_hands{Ok(points)}else if dedicated {
        let pose=visual.ok_or_else(||"dedicated projectile victim has no sampled pose".to_owned())?;
        super::super::dedicated_hand_release_points(characters,character,pose,body,heading,camera.pose())
    } else {characters.enemy_held_release_points(character,pose_clip,pose_frame,
        body.position,heading,camera.pose())};
    //00432250 releases only special hands before0043c380.
    if equipment.has_special_hand(items) {
        let [right,left]=hands(old_heading)?;
        equipment.release_special_hands(items,right,left)?;
    }
    let firearm=(499..=505).contains(&hit.model)||hit.model==0x203;
    //0043c520 returns without0043c380 for unknown models and invalid table
    //owner/victim slots. Passing zero strength would incorrectly inflict1HP.
    let damage_call=firearm || matches!(hit.model,0x23c|0x23e|0x25c|0x198|0x2b7|0x2c4..=0x2c6)
        || ((0x1dc..=0x233).contains(&hit.model)&&hit.owner_slot.0<=8&&hit.victim_slot.0<=8);
    if damage_call {
    let result=apply_damage(DamageInput {
        attacker_index:i32::from(hit.owner_slot.0),victim_index:i32::from(hit.victim_slot.0),
        base_damage,difficulty:difficulty.source_level(),game_mode:1,game_flags:0,
        //Negative strength bypasses attack/difficulty, including NPC→NPC.
        attacker_attack_stat:attacker_attack,victim_defense_stat:Some(fighter.stats.defense),
        victim_health:fighter.health as i16,victim_hit_total:fighter.hit_total,
    });
    fighter.health=i32::from(result.health);
    fighter.hit_total=result.hit_total;
    fighter.last_damage_from=Some(hit.owner_slot.0);
    }
    accounting(items,combat,sounds)?;
    let mut outcome=NpcProjectileOutcome{health:fighter.health,hit_total:fighter.hit_total,
        reaction:None,particles:0,flash:None};
    if !firearm {
        //0040f7f0 generic-model continuation uses the contact-to-victim bearing,
        //not projectile heading, and has no firearm flash/particles/hit total+32.
        brain.heading_index=fighting_force_pc_core::pc_collision_math::angle_and_distance(
            executable,hit.position[0]>>16,hit.position[2]>>16,
            body.source_position.x>>16,body.source_position.z>>16)?.angle_index as u16^0x400;
        fighter.facing=super::super::super::enemy_steering::facing(brain.heading_index);
        if equipment.right.is_some()||equipment.left.is_some() {
            let [right,left]=hands(old_heading)?;
            equipment.release_hands(items,right,left)?;
        }
        brain.pickup=None;brain.birth_frame=None;brain.weapon_phase=None;fighter.attack=None;
        outcome.reaction=Some(EnemyReactionClip::FallRear);
        side_effects.finalize(hit,Some(EnemyReactionClip::FallRear),characters)?;
        return Ok(outcome);
    }
    if side_effects.animation_slot(hit.victim,brain,reaction)==0xfb {
        side_effects.finalize(hit,None,characters)?;
        return Ok(outcome);
    }
    //0040f91e writes the victim heading before effects/action selection.
    brain.heading_index=((hit.heading^0x801f)>>5)&0x7ff;
    fighter.facing=super::super::super::enemy_steering::facing(brain.heading_index);
    outcome.flash=items.spawn_impact_flash(0x361,hit.position,camera.current)?;
    let (particles,sound)=effects.pistol_actor_hit(brain.source_type,hit.position,hit.heading,combat)?;
    sounds.push(sound.id as i32,sound.volume as i32,sound.pitch as i32);
    fighter.hit_total=fighter.hit_total.wrapping_add(0x20);
    if hit.model==0x1f8 {fighter.hit_total=0x7f;}
    let selected=if fighter.health<=0 || fighter.hit_total>=0x31 {
        EnemyReactionClip::ShotDead
    } else if combat.shared_random_word()&1==0 {
        EnemyReactionClip::ShotOne
    } else {EnemyReactionClip::ShotTwo};
    if selected==EnemyReactionClip::ShotDead && (equipment.right.is_some()||equipment.left.is_some()) {
        let [right,left]=hands(old_heading)?;
        equipment.release_hands(items,right,left)?;
    }
    brain.pickup=None;
    brain.birth_frame=None;
    brain.weapon_phase=None;
    fighter.attack=None;
    outcome.hit_total=fighter.hit_total;
    outcome.reaction=Some(selected);
    outcome.particles=particles;
    side_effects.finalize(hit,Some(selected),characters)?;
    Ok(outcome)
}


