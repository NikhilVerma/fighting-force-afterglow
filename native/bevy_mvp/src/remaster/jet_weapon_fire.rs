//!434040 equipped attack calls on native Jet owners. Left-hand40E1C0 returns
//!a same-stack call boundary: impact must finish before the sourceB0 write.
use crate::actor_contact_history::ActorContactHistory;
use super::*;
use super::jet_native_controller::{JetGroundActor,JetFrameServices};
use crate::vulkan_close_attack::CloseAttackState;
use fighting_force_pc_core::{pc_enemy_weapon::{WeaponDecision,WeaponAction},pc_item_projectile::Projectile,
    pc_object_interactions::WORLD_ITEM_SLOTS,pc_player_animation_choice::choose_movement_slot};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum FireContinuation{
    Complete{missile_slot:Option<usize>},
    LeftRay{projectile:Projectile,cooldown_until:i32},
}
///Input transform is cached before the controller, not rebuilt from a heading
///that434040's turn has already changed. Global frontlock is not AI target.
pub(super) struct FireInputs{pub cached_joint3:[i32;3],pub rocket_lock:Option<i16>,pub rocket_target_position:Option<[i32;2]>}
pub(super) fn prepare(a:&mut JetGroundActor<'_>,s:&mut JetFrameServices<'_,'_>,close:&mut CloseAttackState,
    decision:WeaponDecision,input:FireInputs)->Result<FireContinuation,String>{
    if a.brain.source_type!=48{return Err("Jet weapon service received another actor kind".into())}
    match decision.action{
        WeaponAction::RocketLaunch=>{
            let slot=a.equipment.right.ok_or("Jet rocket selected without right alias")?;
            let model=s.items.slots.get(slot).ok_or("Jet rocket alias outside pool")?.model_id;
            s.items.slots[slot].use_count=decision.right.ok_or("Jet rocket ammo decision missing")?.uses;
            crate::jet_ground_movement::request_action(s.art,s.items,a.equipment,a.planning,a.playback,
                a.counters,a.contacts,s.tick,0xc3)?;
            //40E0D0 tests allocation before sound/joint sampling. The point
            //was prepared without side effects; a full pool emits no sound.
            let free=s.items.slots.len()<WORLD_ITEM_SLOTS||s.items.slots.iter().any(|i|i.location==ItemLocation::Removed);
            let missile_slot=if free{
                let spawn=fighting_force_pc_core::pc_missile_spawn::launch(model,input.cached_joint3,
                    a.brain.heading_index as i16,i16::from(a.slot.0),input.rocket_lock.is_some(),input.rocket_lock.unwrap_or(-1));
                let allocated=s.items.spawn_missile_targeted(spawn,input.rocket_target_position)?;
                if allocated.is_some(){s.sounds.push(0x15,255,0x1800);}
                allocated
            }else{None};
            a.planning.next_attack_at=decision.cooldown_until;
            Ok(FireContinuation::Complete{missile_slot})
        }
        WeaponAction::LeftHandLaunch=>{
            let slot=a.equipment.left.ok_or("Jet left gun selected without left alias")?;
            s.items.slots.get(slot).ok_or("Jet left gun alias outside pool")?;
            s.items.slots[slot].use_count=decision.left.ok_or("Jet left ammo decision missing")?.uses;
            let model=|slot:Option<usize>|->Result<Option<i32>,String>{slot.map(|slot|s.items.slots.get(slot)
                .map(|i|i.model_id).ok_or_else(||"Jet firing alias outside pool".to_owned())).transpose()};
            let left=model(a.equipment.left)?;let right=model(a.equipment.right)?;
            let(previous,selected)=choose_movement_slot(a.playback.action(),0xc1,left,right,
                s.art.bound_action_clip(CharacterId::Jet,0x47).is_some());
            close.previous_action=previous;
            if let Some(slot)=selected{a.counters.select_action(s.art,a.playback,a.contacts,
                u16::try_from(slot).map_err(|_|"Jet left fire action outside table")?)?;}
            //40E1C0 prefers RIGHT alias even when its chooser used left203.
            //Its joint isJet3; onlySmasher2 uses joint2 in that source helper.
            s.sounds.push(0x13,0xa0,0x1c00);
            let projectile=Projectile{model:right.or(left).ok_or("Jet left ray lost both hand aliases")?,
                x:a.body.source_position.x,y:input.cached_joint3[1],z:a.body.source_position.z,
                heading:a.brain.heading_index.wrapping_shl(5),owner:i16::from(a.slot.0)};
            //Caller must trace/impact now, then finish_left_ray. In particular
            //a ray can hit/reselect its owner; do not restore action counters.
            Ok(FireContinuation::LeftRay{projectile,cooldown_until:decision.cooldown_until})
        }
        _=>Err("Jet weapon service called without a projectile weapon decision".into()),
    }
}
pub(super) fn finish_left_ray(a:&mut JetGroundActor<'_>,cooldown_until:i32){
    a.planning.next_attack_at=cooldown_until;
}


