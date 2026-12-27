//! Query-only view for shared-pool projectile contacts. Mutable resources are
//! supplied by the single effects host, never acquired a second time here.
use super::*;
use super::vulkan_outgoing::{OutgoingPlayer,OutgoingServices};
use bevy::ecs::system::SystemParam;
use fighting_force_pc_core::{pc_item_projectile::Projectile,pc_collision_math::approximate_distance};

#[derive(bevy::ecs::query::QueryData)]
#[query_data(mutable)]
struct EffectPlayer {
    completion:&'static mut super::player_action_completion::PlayerActionCompletion,
    contacts:&'static mut crate::actor_contact_history::ActorContactHistory,
    entity:Entity,slot:&'static ActorSlot,character:&'static CharacterId,body:&'static Body,
    pose:&'static SimulationPose,fighter:&'static mut Fighter,stride:&'static mut PlayerStride,
    heading:&'static mut PlayerHeading,equipment:&'static mut PlayerEquipment,
    counter:&'static mut crate::vulkan_runtime::PlayerContactCounter,
}
#[derive(bevy::ecs::query::QueryData)]
#[query_data(mutable)]
struct EffectNpc {
    elevation:&'static mut crate::actor_elevation::ActorElevation,
    scripted:Option<&'static mut super::scripted_movement_owner::ScriptedActorPlayback>,
    contacts:&'static mut crate::actor_contact_history::ActorContactHistory,
    entity:Entity,slot:&'static ActorSlot,character:&'static CharacterId,body:&'static Body,
    fighter:&'static mut Fighter,brain:&'static mut EnemyBrain,equipment:&'static mut EnemyEquipment,
    pose:Option<&'static SimulationPose>,reaction:Option<&'static mut EnemyReaction>,
    pending_reaction:&'static mut super::npc_action_state::PendingNpcReaction,
    startup:Option<&'static EnemyStartupAction>,
    playback:Option<&'static mut crate::source_action_playback::SourceActionPlayback>,
    vulkan:Option<&'static mut crate::vulkan_runtime::VulkanRuntime>,
    jet:Option<&'static mut crate::jet_ground_movement::JetActionState>,
    mounted:Option<&'static MountedRider>,
}
#[derive(SystemParam)]
pub(super) struct EffectProjectileContext<'w,'s> {
    lives:Res<'w,PlayerLives>,
    frame_geometry:Option<Res<'w,super::cached_actor_geometry::ActorFrameGeometry>>,
    players:Query<'w,'s,EffectPlayer,(With<Player>,Without<Enemy>)>,
    npcs:Query<'w,'s,EffectNpc,(With<Enemy>,Without<Player>)>,
    bikes:Query<'w,'s,&'static mut BikeActor,Without<Enemy>>,
}
///00438de0's owner0 branch. The source checks the owner's health, not the
///victim's. Player owners never increment NPC death_age, so each NPC contact
///can repeat this sound/drop. Keep that unusual behavior explicit.
fn account_player_owner(player:&mut OutgoingPlayer<'_>,victim:ActorSlot,target:&mut TargetSelection,
    items:&mut WorldItems,combat:&mut CombatDirector,sounds:&mut SoundCueQueue)->Result<(),String>{
    if victim.0<2 {return Ok(())}
    if player.fighter.health<1 {
        player.fighter.health=0;
        let request=combat.actor_death_sound(player.actor_type);
        sounds.push(request.id as i32,request.volume as i32,request.pitch as i32);
        let [right,left]=player.cached_hands;
        player.equipment.release_hands(items,right,left)?;
        player.equipment.pending=None;
    }
    target.show(victim);Ok(())
}
fn eligible(kind:i16,action:i32,health:i32,immunity:i16,position:[i32;2],point:[i32;3])->bool{
    immunity==0 && !matches!(kind,-1|17|51) && !matches!(action,0xcd|0xcb) && health>0 &&
    approximate_distance(point[0]>>16,point[2]>>16,position[0]>>16,position[1]>>16)<64
}
impl EffectProjectileContext<'_,'_> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn contact(&mut self,p:Projectile,point:[i32;3],art:&CharacterAssets,rules:&DamageRules,
        exe:&[u8],camera:&CameraHeading,items:&mut WorldItems,effects:&mut WorldEffects,
        combat:&mut CombatDirector,sounds:&mut SoundCueQueue,grapple:&mut player_grapple::PlayerGrapple,
        grab:&mut enemy_grab::EnemyGrab,target:&mut TargetSelection,commands:&mut Commands,
        god_mode:bool,tick:u64)->Result<(),String>{
        //This boundary is deliberately for the source36C continuation, not a
        //replacement firearm selector or a guessed model-index interpretation.
        if !matches!(p.model,0x36c|-1)||p.owner!=0 {
            return Err(format!("Jet trail contact requires source model36c/-1 and owner0, got {}/{}",p.model,p.owner));
        }
        let mut players=self.players.iter_mut().collect::<Vec<_>>();
        players.sort_by_key(|player|player.slot.0);
        if players.len()!=1||players[0].slot.0!=0 {
            return Err("Jet trail requires the actual native player0 owner; absent/second player has no shared grapple owner".into());
        }
        let owner=&mut players[0];
        let position=[owner.body.source_position.x,0,owner.body.source_position.z];
        let action=grab.pair_for_victim(crate::game::PlayerSlot::FIRST).copied().and_then(|pair|pair.victim_action).map(|a|i32::from(a.slot))
            .map_or_else(||player_held_victim_action_for(*owner.character,&owner.fighter,&owner.stride,&owner.equipment,grapple,art,items),Ok)?;
        let kind=owner.character.player_source_kind().ok_or("effect projectile owner is not a source player identity")?;
        let hands=if let Some(cache)=self.frame_geometry.as_deref(){let view=if super::actor_presence::project(*owner.slot,true,kind,Some(&self.lives))?.is_some(){cache.view(owner.entity,*owner.slot)}else{cache.retained_slot_view(*owner.slot)?};[view.joint(art,3,camera.pose())?,view.joint(art,2,camera.pose())?]}else{[art.simulation_joint_point_fixed(*owner.character,owner.pose,3,position,owner.heading.index,camera.pose())?,
            art.simulation_joint_point_fixed(*owner.character,owner.pose,2,position,owner.heading.index,camera.pose())?]};
        let entity=owner.entity;let stats=owner.fighter.stats;
        let mut player=OutgoingPlayer{completion:Some(&mut owner.completion),electrical:None,contacts:&mut owner.contacts,body:None,slot:0,present:super::actor_presence::project(ActorSlot(0),true,kind,Some(&self.lives))?.is_some(),actor_type:kind,position,radius:0x78,action,
            fighter:&mut owner.fighter,stride:&mut owner.stride,heading:&mut owner.heading,equipment:&mut owner.equipment,
            cached_hands:hands,contact_counter:&mut owner.counter.0};
        let mut services=OutgoingServices{grapple:Some(grapple),frame_geometry:self.frame_geometry.as_deref(),art,exe,rules,camera:camera.pose(),items,effects,combat,sounds,god_mode};
        if player.present&&eligible(kind,action,player.fighter.health,0,[position[0],position[2]],point){
            super::vulkan_outgoing::projectile_player_with_accounting(0,stats,&p,point,&mut player,&mut services,tick,|_,_|Ok(()))?;
        }
        let mut npcs=self.npcs.iter_mut().collect::<Vec<_>>();npcs.sort_by_key(|npc|npc.slot.0);
        for npc in &mut npcs {
            // Dedicated playback and typed startup/reaction owners carry the
            // actual raw slot. A locomotion fallback must not hide CD/CB.
            let action=if let Some(playback)=&npc.scripted{playback.action()}else if let Some(playback)=&npc.playback {playback.action()}
                else if npc.pending_reaction.new_reaction.is_some()||npc.reaction.is_some()
                    ||(npc.startup.is_some()&&!npc.pending_reaction.startup_cleared){
                    super::npc_action_state::action_slot(&npc.brain,npc.reaction.as_deref(),npc.startup,Some(&npc.pending_reaction))
                }
                else if let Some(enemy_fire::WeaponPhase::Immediate{slot,..})=npc.brain.weapon_phase {i32::from(slot)}
                else if let Some(Attack{clip:AttackClip::SourceSlot(slot),..})=npc.fighter.attack {i32::from(slot)}
                else {held_item_actions::projectile_animation_slot(&npc.brain,None)};
            if !eligible(npc.brain.source_type,action,npc.fighter.health,npc.brain.spawn_grace_remaining as i16,
                [npc.body.source_position.x,npc.body.source_position.z],point){continue}
            let slot=*npc.slot;
            if !(2..8).contains(&slot.0){return Err("Jet trail NPC outside original actor slots2..7".into())}
            let mut bike=if let Some(mounted)=npc.mounted {Some(self.bikes.get_mut(mounted.bike)
                .map_err(|_|"Jet trail mounted victim has no bike")?)}else{None};
            let (dedicated,jet)=match (&mut npc.playback,&mut npc.vulkan,&mut npc.jet){
                (Some(p),Some(v),None)=>(Some((&mut **p,&mut **v)),None),
                (Some(p),None,Some(j))=>(None,Some((&mut **p,&mut **j))),
                (None,None,None)=>(None,None),
                _=>return Err("Jet trail victim has incomplete/ambiguous dedicated reaction ownership".into()),
            };
            let scripted=npc.scripted.as_deref_mut();
            if scripted.is_some()&&(dedicated.is_some()||jet.is_some()){
                return Err("Jet trail NPC has multiple authoritative playback owners".into());
            }
            let (generic,pending_structural)=if scripted.is_none()&&dedicated.is_none()&&jet.is_none(){
                (Some(super::npc_action_state::GenericNpcAction{
                    reaction:npc.reaction.as_deref_mut(),startup:npc.startup,pending:&mut npc.pending_reaction,
                }),None)
            }else{(None,Some(&mut *npc.pending_reaction))};
            let mut side=super::vulkan_outgoing::DirectNpcCallbacks{frame_geometry:self.frame_geometry.as_deref(),elevation:&mut npc.elevation,scripted,pending_structural,contacts:&mut npc.contacts,commands,grab,dedicated,jet,generic,generic_character:*npc.character,
                mounted:npc.mounted,bike:bike.as_deref_mut()};
            let hit=enemy_fire::projectile_npc_hit::NpcProjectileHit{owner:entity,owner_slot:ActorSlot(0),
                victim:npc.entity,victim_slot:slot,model:p.model,heading:p.heading,position:point,tick};
            enemy_fire::projectile_npc_hit::apply_projectile_npc_with_accounting(hit,0,Some(stats.attack),
                &mut npc.fighter,npc.body,&mut npc.brain,*npc.character,&mut npc.equipment,None,npc.pose,
                art,camera,services.items,services.effects,services.combat,services.sounds,&mut side,exe,
                |items,combat,sounds|account_player_owner(&mut player,slot,target,items,combat,sounds),services.rules.difficulty())?;
        }
        Ok(())
    }
}






