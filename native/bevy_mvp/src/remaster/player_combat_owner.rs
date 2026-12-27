//!Read-only capability checks for explicit per-player combat callbacks.
use super::*;
#[derive(Resource,Clone,Copy,Debug)]
pub(crate) struct SourceUnarmedPlayerPolicy {source_flag:i32}
impl SourceUnarmedPlayerPolicy {
    pub(crate) fn from_original_flag(source_flag:i32)->Self{Self{source_flag}}
    pub(crate) fn allows_npc_only(&self)->bool{self.source_flag==0}
}
#[derive(Clone,Copy,Debug)]
pub(crate) enum CombatKind {Unarmed,Held,Firearm,Rocket}
pub(crate) fn validate_unarmed(other_live:bool,policy:Option<&SourceUnarmedPlayerPolicy>)->Result<(),String>{
    if other_live&&!policy.is_some_and(SourceUnarmedPlayerPolicy::allows_npc_only){
        return Err("unarmed player-victim receiver requires an explicit source TeamAttack OFF policy".into())
    }Ok(())
}
///Explicit preflight; no active count inferred from banks or character names.
pub(crate) fn preflight(world:&World,entity:Entity,owner:PlayerSlot,kind:CombatKind)->Result<(),String>{
    if world.get::<Player>(entity).is_none()||world.get::<ActorSlot>(entity)!=Some(&ActorSlot(owner.index()as u8)){
        return Err("selected combat caller/actor owner mismatch".into())
    }
    let character=*world.get::<CharacterId>(entity).ok_or("combat character absent")?;
    let motion=crate::character_pose::motion_for_pose_actor(world.resource::<MotionProfile>(),
        world.get_resource::<crate::player_motion::SecondaryPlayerMotion>(),world.get_resource::<StageBlueprint>().map(|s|&s.stage_id),
        true,ActorSlot(owner.index()as u8),character).map_err(|e|format!("combat owner motion: {e:?}"))?;
    let fighter=world.get::<Fighter>(entity).ok_or("combat Fighter absent")?;
    let equipment=world.get::<PlayerEquipment>(entity).ok_or("combat equipment absent")?;
    if matches!(kind,CombatKind::Unarmed)&&fighter.attack.is_some(){
        let other_live=world.iter_entities().any(|row|row.id()!=entity&&row.contains::<Player>()
            &&row.get::<Fighter>().is_some_and(|f|f.health>0)
            &&row.get::<ActorSlot>().and_then(|s|PlayerSlot::new(s.0).ok()).is_some_and(|s|!world.resource::<PlayerLives>().get(s).actor_removed()));
        validate_unarmed(other_live,world.get_resource::<SourceUnarmedPlayerPolicy>())?;
        //The selected bank must own the contact event/clip being dispatched.
        if let Some(attack)=fighter.attack {let _=motion.player_event(attack.clip.name(motion),usize::from(attack.frame.saturating_sub(1)));}
    }
    let pending=equipment.held_action.is_some_and(|action|action.shot_pending);
    if matches!(kind,CombatKind::Firearm)&&held_item_actions::pending_firearm(equipment,world.resource::<WorldItems>(),character) {
        //Both ray selector and independent impact rescan can choose a player.
        //Require actual receiver owners BEFORE source pending/ammo effects.
        for row in world.iter_entities().filter(|row|row.contains::<Player>()) {
            let slot=*row.get::<ActorSlot>().ok_or("projectile player slot absent")?;
            let actual=PlayerSlot::new(slot.0)?;
            if world.resource::<PlayerLives>().get(actual).actor_removed()||row.get::<Fighter>().is_some_and(|f|f.health<=0){continue}
            if row.get::<crate::player_contact_grace::PlayerContactGrace>().is_none()
                ||row.get::<crate::vulkan_runtime::PlayerContactCounter>().is_none()
                ||row.get::<ActorContactHistory>().is_none()||row.get::<PlayerStride>().is_none()
                ||row.get::<PlayerHeading>().is_none()||row.get::<PlayerEquipment>().is_none(){
                return Err("projectile player receiver service owner absent".into())
            }
        }
    }
    if pending&&matches!(kind,CombatKind::Rocket){
        let aim=world.resource::<crate::player_aim::PlayerAim>();
        if aim.scanning_player.is_some_and(|slot|slot!=ActorSlot(owner.index()as u8)){
            return Err("rocket shared aim belongs to another player callback".into())
        }
    }
    Ok(())
}
