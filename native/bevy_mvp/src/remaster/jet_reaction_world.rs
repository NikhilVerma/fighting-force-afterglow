//! Concrete actor attribution for Jet reaction events. Damage is committed to
//! the live Jet before return; owner-death accounting is a separate source call.
use super::*;
use super::{jet_animation_events::ReactionWorld,jet_native_controller::{JetGroundActor,JetFrameServices},jet_world::JetWorld};

impl ReactionWorld for JetWorld<'_,'_,'_,'_>{
    fn damage(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>{
        let Some(owner)=a.fighter.last_damage_from else{return Ok(())};
        //43C4E0 validates both indices before reading animation metadata.
        if owner>=9||a.slot.0>=9{return Ok(())}
        let action=u16::try_from(a.playback.action()).map_err(|_|"Jet reaction action outside metadata")?;
        let strength=i32::from(s.art.action_metadata(action)? >>8);
        let stats=if owner<2{self.players.get(owner)?.fighter.stats}else if owner==a.slot.0{a.fighter.stats}else{
            self.npcs.iter().find(|npc|npc.slot.0==owner).ok_or_else(||format!("Jet reaction owner{owner} not bound to live roster"))?.fighter.stats
        };
        let result=self.rules.enemy_strength(strength,owner,a.slot.0,stats,a.fighter.stats,a.fighter.health,a.fighter.hit_total)?;
        a.fighter.health=i32::from(result.health);a.fighter.hit_total=result.hit_total;
        //The base-strength<=0 branch does not write the attacker's last victim.
        if strength>0 {
            if owner<2{self.target_selection.get_mut(PlayerSlot::new(owner)?).slot=Some(a.slot);}
            else if owner==a.slot.0{self.hit_feedback.record_damage(a.slot);}
            else {self.npcs.iter_mut().find(|npc|npc.slot.0==owner)
                .and_then(|npc|npc.hit_feedback.as_deref_mut())
                .ok_or("Jet reaction NPC owner has no persistent hit feedback")?.record_damage(a.slot);}
        }
        //43C4B4 TEST AL,AL preserves +7A==0: a Jet holding player0 is
        //NOT unlinked by this damage tail. It only clears nonzero held slots.
        //The directed relation owner preserves that same zero/nonzero test.
        Ok(())
    }
    fn account_owner(&mut self,a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>)->Result<(),String>{
        // The same landing callback as an ordinary NPC. A vehicle impact
        // has no attacker to credit. See PC_UNATTRIBUTED_FALL.md.
        let Some(owner) = a.fighter.last_damage_from else {
            return Ok(());
        };
        if owner<2{
            let player=self.players.get_mut(owner)?;
            if player.fighter.health<1 {
                player.fighter.health=0;
                let sound=s.combat.actor_death_sound(player.character.player_source_kind().ok_or("Jet owner-death player identity absent")?);
                s.sounds.push(sound.id as i32,sound.volume as i32,sound.pitch as i32);
                let [right,left]=player.cached_hands;
                player.equipment.release_hands(s.items,right,left)?;
                player.equipment.pending=None;
            }
            self.target_selection.get_mut(PlayerSlot::new(owner)?).show(a.slot);return Ok(())
        }
        if owner==a.slot.0 {
            if a.fighter.health<1 {
                a.fighter.health=0;
                if a.runtime.death_age==0 {
                    let points=if a.equipment.right.is_some()||a.equipment.left.is_some(){
                        Some(dedicated_hand_release_points(s.art,CharacterId::Jet,a.pose,a.body,a.brain.heading_index,self.life.camera)?)
                    }else{None};
                    let sound=s.combat.actor_death_sound(48);
                    s.sounds.push(sound.id as i32,sound.volume as i32,sound.pitch as i32);
                    if let Some([right,left])=points{a.equipment.release_hands(s.items,right,left)?;}
                    super::npc_death::credit_last_player(self.life.lives,48,a.fighter.last_damage_from);
                    self.life.run.kills=self.life.run.kills.wrapping_add(1);a.runtime.death_age=1;
                    //438DE0 clears +78 HELD-BY, independent of the damage-tail holding guard.
                    self.life.grapple.clear_pair_containing_victim(a.slot);
                }
            }
            self.hit_feedback.record_contact(a.slot);return Ok(())
        }
        let npc=self.npcs.iter_mut().find(|npc|npc.slot.0==owner)
            .ok_or_else(||format!("Jet438DE0 owner{owner} not in live roster"))?;
        let age=match npc.dedicated.as_ref(){
            Some(super::vulkan_outgoing::DedicatedNpcState::Jet{runtime,..})=>runtime.death_age,
            Some(super::vulkan_outgoing::DedicatedNpcState::Vulkan{runtime,..})=>runtime.death_age,
            //Scripted playback owns animation, not a second death-age clock.
            None|Some(super::vulkan_outgoing::DedicatedNpcState::Scripted{..})=>npc.death.as_ref().map(|death|death.counter as i8)
                .or_else(||npc.pending_death.as_ref().and_then(|cell|cell.as_ref().map(|death|death.counter as i8))).unwrap_or(0),
        };
        if npc.fighter.health<1 {
            npc.fighter.health=0;
            if age==0 {
                let points=if npc.equipment.right.is_some()||npc.equipment.left.is_some(){
                    Some(dedicated_hand_release_points(s.art,npc.character,npc.pose.ok_or("Jet reaction dead owner has no sampled pose")?,npc.body,npc.brain.heading_index,self.life.camera)?)
                }else{None};
                let sound=s.combat.actor_death_sound(npc.brain.source_type);
                s.sounds.push(sound.id as i32,sound.volume as i32,sound.pitch as i32);
                if let Some([right,left])=points{npc.equipment.release_hands(s.items,right,left)?;}
                super::npc_death::credit_last_player(self.life.lives,npc.brain.source_type,npc.fighter.last_damage_from);
                self.life.run.kills=self.life.run.kills.wrapping_add(1);
                match npc.dedicated.as_mut(){
                    Some(super::vulkan_outgoing::DedicatedNpcState::Jet{runtime,..})=>runtime.death_age=1,
                    Some(super::vulkan_outgoing::DedicatedNpcState::Vulkan{runtime,..})=>runtime.death_age=1,
                    None|Some(super::vulkan_outgoing::DedicatedNpcState::Scripted{..})=>{
                        if let Some(death)=npc.death.as_deref_mut(){death.counter=1;}
                        else{*npc.pending_death.as_deref_mut().ok_or("generic owner death lacks same-frame pending component cell")?=
                            Some(EnemyDeath::new(u64::try_from(s.tick).map_err(|_|"negative Jet reaction clock")?));}
                    }
                }
                self.life.grapple.clear_pair_containing_victim(npc.slot);
            }
        }
        npc.hit_feedback.as_deref_mut().ok_or("Jet438DE0 NPC owner has no persistent feedback")?.record_contact(a.slot);
        Ok(())
    }
    fn owner_kind(&mut self,a:&JetGroundActor<'_>)->Result<i16,String>{
        match a.fighter.last_damage_from {
            Some(slot)if slot<2=>self.players.get(slot)?.character.player_source_kind().ok_or("Jet reaction player kind absent".into()),Some(slot) if slot==a.slot.0=>Ok(48),
            Some(slot)=>self.npcs.iter().find(|npc|npc.slot.0==slot).map(|npc|npc.brain.source_type)
                .ok_or_else(||format!("Jet hit8E owner{slot} not in live roster")),
            None=>Err("Jet hit8E has no typed owner for source actor[-1] kind read".into()),
        }
    }
    fn feedback(&mut self,shake:Option<i32>,flash:Option<i32>)->Result<(),String>{
        if let Some(value)=shake{self.life.run.prop_shake=value;}
        if let Some(value)=flash{self.life.run.prop_effect_frames=value;}
        Ok(())
    }
}
