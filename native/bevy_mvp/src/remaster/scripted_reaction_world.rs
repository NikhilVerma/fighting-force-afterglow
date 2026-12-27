//! Concrete43C4E0/438DE0 attribution for ordinary rider reaction callbacks.
//! All owners are actual live roster/component references.
use super::*;
use super::{ordinary_enemy_events::{ReactionWorld,EventServices},scripted_recovery::RecoveryActor,
    scripted_npc_planner::ClosePlayer,vulkan_outgoing::{OutgoingNpc,DedicatedNpcState}};
pub(super) struct ReactionContext<'a,'player,'actors>{
    pub players:&'a mut super::ordinary_players::OrdinaryPlayers<'player>,pub grapple:&'a mut PlayerGrapple,
    pub npcs:&'a mut[OutgoingNpc<'actors>],pub rules:&'a DamageRules,
    pub owner_feedback:&'a mut super::npc_hit_feedback::NpcHitFeedback,
    pub owner_death:Option<&'a mut EnemyDeath>,pub owner_pending_death:&'a mut Option<EnemyDeath>,
    pub target_selection:&'a mut PlayerTargetSelections,pub lives:&'a mut PlayerLives,pub run:&'a mut StageRun,pub tick:u64,
}
fn age(npc:&OutgoingNpc<'_>)->i8{
    match npc.dedicated.as_ref(){Some(DedicatedNpcState::Vulkan{runtime,..})=>runtime.death_age,
        Some(DedicatedNpcState::Jet{runtime,..})=>runtime.death_age,
        None|Some(DedicatedNpcState::Scripted{..})=>npc.death.as_ref().map(|d|d.counter as i8)
            .or_else(||npc.pending_death.as_ref().and_then(|cell|cell.as_ref().map(|d|d.counter as i8))).unwrap_or(0)}
}
impl ReactionWorld for ReactionContext<'_,'_,'_>{
    fn damage(&mut self,a:&mut RecoveryActor<'_>,s:&mut EventServices<'_>)->Result<(),String>{
        let Some(owner)=a.fighter.last_damage_from else{return Ok(())};
        if owner>=9||a.slot.0>=9{return Ok(())}
        let action=u16::try_from(a.animation.action()).map_err(|_|"ordinary reaction action outside metadata")?;
        let strength=i32::from(s.art.action_metadata(action)?>>8);
        let stats=if owner<2{self.players.get(owner)?.fighter.stats}else if owner==a.slot.0{a.fighter.stats}else{
            self.npcs.iter().find(|npc|npc.slot.0==owner).ok_or("ordinary reaction attacker missing from live roster")?.fighter.stats};
        let damage=self.rules.enemy_strength(strength,owner,a.slot.0,stats,a.fighter.stats,a.fighter.health,a.fighter.hit_total)?;
        a.fighter.health=i32::from(damage.health);a.fighter.hit_total=damage.hit_total;
        if strength>0{
            if owner<2{self.target_selection.get_mut(PlayerSlot::new(owner)?).slot=Some(a.slot);}
            else if owner==a.slot.0{self.owner_feedback.record_damage(a.slot);}
            else{self.npcs.iter_mut().find(|npc|npc.slot.0==owner).and_then(|npc|npc.hit_feedback.as_deref_mut())
                .ok_or("ordinary reaction attacker lacks persistent feedback")?.record_damage(a.slot);}
        }
        //43C4B4 tests the held-victim byte as BOOL: holding player0 survives.
        //This actual ordinary pair host supports only NPC→player0 holding.
        Ok(())
    }
    fn account(&mut self,a:&mut RecoveryActor<'_>,s:&mut EventServices<'_>)->Result<(),String>{
        //411... callbacks intentionally pass the stored attacker as438DE0's
        //first argument. Preserve this unusual source accounting direction.
        // A vehicle can cause FALL1 with no attacker. The landing still
        // produces a puff and a voice. Neither 00410510 pass changes a
        // roster entry for signed -1. See PC_UNATTRIBUTED_FALL.md.
        let Some(owner) = a.fighter.last_damage_from else {
            return Ok(());
        };
        if owner<2{
            let player=self.players.get_mut(owner)?;
            if player.fighter.health<1{
                player.fighter.health=0;let voice=s.combat.actor_death_sound(super::scripted_npc_planner::player_kind(player.character)?);
                s.sounds.push(voice.id as i32,voice.volume as i32,voice.pitch as i32);
                let[right,left]=player.cached_hands;player.equipment.release_hands(s.items,right,left)?;
                player.equipment.pending=None;
            }
            self.target_selection.get_mut(PlayerSlot::new(owner)?).show(a.slot);return Ok(())
        }
        if owner==a.slot.0{
            let age=self.owner_death.as_ref().map(|d|d.counter as i8)
                .or_else(||self.owner_pending_death.as_ref().map(|d|d.counter as i8)).unwrap_or(0);
            if a.fighter.health<1&&age==0{
                a.fighter.health=0;let voice=s.combat.actor_death_sound(a.brain.source_type);
                s.sounds.push(voice.id as i32,voice.volume as i32,voice.pitch as i32);
                if a.equipment.right.is_some()||a.equipment.left.is_some(){
                    let right=s.geometry.joint(s.art,3,s.camera)?;
                    let left=s.geometry.joint(s.art,2,s.camera)?;
                    a.equipment.release_hands(s.items,right,left)?;
                }
                super::npc_death::credit_last_player(self.lives,a.brain.source_type,a.fighter.last_damage_from);
                self.run.kills=self.run.kills.wrapping_add(1);
                if let Some(death)=self.owner_death.as_deref_mut(){death.counter=1;}
                else{*self.owner_pending_death=Some(EnemyDeath::new(self.tick));}
                self.grapple.clear_pair_containing_victim(a.slot);
            }
            self.owner_feedback.record_contact(a.slot);return Ok(())
        }
        let npc=self.npcs.iter_mut().find(|npc|npc.slot.0==owner).ok_or("ordinary438DE0 attacker absent from roster")?;
        if npc.fighter.health<1&&age(npc)==0{
            npc.fighter.health=0;let voice=s.combat.actor_death_sound(npc.brain.source_type);
            s.sounds.push(voice.id as i32,voice.volume as i32,voice.pitch as i32);
            if npc.equipment.right.is_some()||npc.equipment.left.is_some(){
                let pose=npc.pose.ok_or("ordinary dead attacker lacks actual pose cache")?;
                let origin=[npc.body.source_position.x,npc.elevation.source_fixed(),npc.body.source_position.z];
                let right=s.art.simulation_joint_point_fixed(npc.character,pose,3,origin,npc.brain.heading_index,s.camera)?;
                let left=s.art.simulation_joint_point_fixed(npc.character,pose,2,origin,npc.brain.heading_index,s.camera)?;
                npc.equipment.release_hands(s.items,right,left)?;
            }
            super::npc_death::credit_last_player(self.lives,npc.brain.source_type,npc.fighter.last_damage_from);
            self.run.kills=self.run.kills.wrapping_add(1);
            match npc.dedicated.as_mut(){Some(DedicatedNpcState::Jet{runtime,..})=>runtime.death_age=1,
                Some(DedicatedNpcState::Vulkan{runtime,..})=>runtime.death_age=1,
                None|Some(DedicatedNpcState::Scripted{..})=>{
                    if let Some(death)=npc.death.as_deref_mut(){death.counter=1;}
                    else{*npc.pending_death.as_deref_mut().ok_or("ordinary dead attacker lacks same-frame structural cell")?=Some(EnemyDeath::new(self.tick));}
                }}
            self.grapple.clear_pair_containing_victim(npc.slot);
        }
        npc.hit_feedback.as_deref_mut().ok_or("ordinary438DE0 attacker lacks feedback component")?.record_contact(a.slot);Ok(())
    }
    fn owner_kind(&mut self,a:&RecoveryActor<'_>)->Result<i16,String>{
        match a.fighter.last_damage_from{Some(slot)if slot<2=>super::scripted_npc_planner::player_kind(self.players.get(slot)?.character),Some(slot)if slot==a.slot.0=>Ok(a.brain.source_type),
            Some(slot)=>self.npcs.iter().find(|npc|npc.slot.0==slot).map(|npc|npc.brain.source_type).ok_or("ordinary8E attacker absent".into()),
            None=>Err("ordinary8E signed owner has no typed actor binding".into())}
    }
    fn feedback(&mut self,shake:Option<i32>,flash:Option<i32>)->Result<(),String>{
        if let Some(value)=shake{self.run.prop_shake=value;}if let Some(value)=flash{self.run.prop_effect_frames=value;}Ok(())
    }
}
