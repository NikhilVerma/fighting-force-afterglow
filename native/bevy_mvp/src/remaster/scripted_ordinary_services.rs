//! Concrete ordinary grace, held-victim and defense joins over the retained
//! source actor. No additional animation or contact counter is introduced.
use super::*;
use super::{scripted_recovery::{RecoveryActor,RecoveryServices},scripted_npc_planner::{self,SelectionInputs},
    held_victim::{self,VictimAction,Selection}};
use fighting_force_pc_core::{pc_enemy_ai,pc_actor_spawn,pc_enemy_attack::{self,AttackInput},
    pc_collision::{self,RuntimeShape},pc_held_actor_follow::{self,HeldActor,Holder}};
fn select(a:&mut RecoveryActor<'_>,s:&RecoveryServices<'_>,slot:i32)->Result<(),String>{
    scripted_npc_planner::request(a,&SelectionInputs{art:s.art,executable:s.executable,items:s.items,
        tick:i32::try_from(s.tick).map_err(|_|"ordinary source tick exceeds signed clock")?},slot)?;Ok(())
}
///43390B..433926: living kind53 only, every fourth source tick, capped
///at maximum−1. Caller must execute death gates before this service.
pub(super) fn regenerate_living(kind:i16,tick:u64,health:&mut i32,maximum:i32)->Result<(),String>{
    if kind!=53||tick&3!=0{return Ok(())}
    let current=i16::try_from(*health).map_err(|_|"ordinary health exceeds source signed short")?;
    let maximum=i16::try_from(maximum).map_err(|_|"ordinary maximum health exceeds source signed short")?;
    if i32::from(current)<i32::from(maximum)-1{*health=i32::from(current.wrapping_add(1));}Ok(())
}
///4364D0 reads the shared chamber OPENING, never an animation-frame threshold.
pub(super) fn dormant(a:&mut RecoveryActor<'_>,s:&RecoveryServices<'_>,opening:fighting_force_pc_core::pc_cryo_chamber::CryoOpening)->Result<(),String>{
    if a.animation.action()!=0x11e{return Err("ordinary dormant callback action mismatch".into())}
    use fighting_force_pc_core::pc_cryo_chamber::{dormant_step,DormantStep};
    match dormant_step(opening,a.animation.finished()){
        DormantStep::Continue=>{},
        DormantStep::RestartCurrent=>{let action=u16::try_from(a.animation.action()).map_err(|_|"ordinary dormant raw action invalid")?;
            a.animation.select_source_action(s.art,a.contacts,action)?;}
        DormantStep::Wake{grace}=>{let[base,_]=pc_actor_spawn::default_action_slots(s.executable,a.brain.source_type)?;
            select(a,s,base)?;a.brain.spawn_grace_remaining=grace;}
    }Ok(())
}
///433EA0 returns true only when the same-stack434220 continuation is due.
///436490's first decrement belongs to the wrapper before433780, not here.
pub(super) fn grace(a:&mut RecoveryActor<'_>,s:&RecoveryServices<'_>)->Result<bool,String>{
    if a.animation.action()==0x11f{return Err("ordinary11F requires actual source entry Y-step owner".into())}
    let[base,_]=pc_actor_spawn::default_action_slots(s.executable,a.brain.source_type)?;
    let out=pc_enemy_ai::advance(s.executable,pc_enemy_ai::RecoveryInput{slot:a.animation.action(),frame:a.animation.next_frame(),
        counter:a.brain.spawn_grace_remaining as i16,y:a.elevation.source_fixed(),y_step:0,
        x:a.body.source_position.x,z:a.body.source_position.z,heading:a.brain.heading_index as i16,configured_idle_slot:base})?;
    a.brain.spawn_grace_remaining=out.counter as u16;
    a.elevation.set_source_fixed(out.y);
    a.body.source_position=FixedPoint{x:out.x,z:out.z};a.body.position=a.body.source_position.world();
    if let Some(slot)=out.requested_slot{select(a,s,slot)?;}
    Ok(out.call_target_planner)
}
///433780 held prefix: source+78 link/countdown, follow geometry and actual
///selection all finish before its caller captures the event word.
pub(super) fn held_victim(a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>,grapple:&mut PlayerGrapple,
    holder_character:CharacterId,holder_position:FixedPoint,holder_heading:u16,holder_mode:u8,victim_mode:u8,
    geometry:super::cached_actor_geometry::GeometryView<'_>,shapes:&[RuntimeShape],
)->Result<(),String>{
    if !grapple.still_linked(a.slot){return Ok(())}
    let holder_kind=scripted_npc_planner::player_kind(holder_character)?;
    if a.equipment.right.is_some()||a.equipment.left.is_some(){
        let right=geometry.joint(s.art,3,s.camera)?;let left=geometry.joint(s.art,2,s.camera)?;
        a.equipment.release_hands(s.items,right,left)?;
    }
    let raw=a.animation.action();let action=match raw{0xab=>VictimAction::Held,0xac=>VictimAction::CarriedStart,
        0x4d=>VictimAction::CarriedLoop,0x8b=>VictimAction::NoFollow,_=>VictimAction::Other};
    let remaining=grapple.victim_pair(a.slot).ok_or("ordinary held actor lost actual shared link")?.escape_remaining;
    //433955 countdown/escape precedes42C9D0; frame completion is read AFTER it.
    let step=held_victim::advance(held_victim::Input{linked:true,before_recovery_deadline:s.tick<a.combo.ready_at,
        remaining,action,exhausted:false});
    if let Some(pair)=grapple.victim_pair_mut(a.slot){pair.escape_remaining=step.remaining;pair.skip_follow_tick=Some(s.tick);}
    if step.select==Some(Selection::Escape){select(a,s,i32::from(Selection::Escape.source_slot()))?;
        if let Some(pair)=grapple.victim_pair_mut(a.slot){pair.escaping=true;}return Ok(())}
    if step.follow{
        //37CE0 has no object callback for normalAB/F9/FA/FB/idle follow. Raw
        //falls can call synchronously and are not silently reduced to shapes.
        if victim_mode!=1&&holder_mode!=2&&!matches!(raw,0xac|0x4d)
            &&matches!(raw,0x93|0x94|0x9a|0xb4..=0xbd)&&!a.contacts.motion_object_contacted(){
            return Err("held falling actor requires synchronous37CE0 object services".into())
        }
        let followed=pc_held_actor_follow::follow_held_actor(s.executable,
            Holder{actor_type:holder_kind,heading:holder_heading,position:[holder_position.x,holder_position.z],hold_mode:holder_mode},
            HeldActor{action:raw,heading:a.brain.heading_index,position:[a.body.source_position.x,a.body.source_position.z],hold_mode:victim_mode},
            |current,proposed|{
                //42CA0C commits yaw before37CE0, including a blocked proposal.
                a.brain.heading_index=holder_heading^0x400;a.fighter.facing=enemy_steering::facing(a.brain.heading_index);
                let out=pc_collision::resolve_runtime_shapes(s.executable,current[0],current[1],proposed[0],proposed[1],shapes)?;
                Ok([out.x_fixed_16_16,out.z_fixed_16_16])})?;
        if followed.still_linked{a.body.source_position=FixedPoint{x:followed.actor.position[0],z:followed.actor.position[1]};
            a.body.position=a.body.source_position.world();}else{grapple.clear_pair_containing_victim(a.slot);}
    }
    if a.animation.finished(){
        let current=a.animation.action();
        if current==0x4d{a.animation.restart_finished_loop_without_reset()?;}
        else{let next=if current==0xac{Selection::CarriedLoop}else{Selection::Held};select(a,s,i32::from(next.source_slot()))?;
            if let Some(pair)=grapple.victim_pair_mut(a.slot){if next==Selection::Held{pair.escaping=false;pair.selected_tick=s.tick;}}}
    }
    Ok(())
}
///435270's separate+EC deadline is the existing EnemyBrain retry owner, while
///Combo.ready_at remains+B0. Target input is sampled after earlier contacts.
pub(super) fn defend(a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>,global_flags:u8,
    target:Option<crate::vulkan_defense::DefenseTarget>,
)->Result<bool,String>{ defend_with_observer(a,s,global_flags,target,|_,_|{}) }

pub(super) fn defend_with_observer(a:&mut RecoveryActor<'_>,s:&mut RecoveryServices<'_>,global_flags:u8,
    target:Option<crate::vulkan_defense::DefenseTarget>,
    mut observe:impl FnMut(&str,serde_json::Value),
)->Result<bool,String>{
    let target=match(a.brain.target,target){
        (Some(EnemyTarget::Player(slot)),Some(target))if slot==target.slot=>target,
        (Some(EnemyTarget::Player(_)),Some(_))=>return Err("ordinary defense target owner mismatch".into()),_=>{observe("no_player_target",serde_json::json!({}));return Ok(false)},
    };
    let tick=i32::try_from(s.tick).map_err(|_|"ordinary defense tick outside source clock")?;
    let[base,alternate]=pc_actor_spawn::default_action_slots(s.executable,a.brain.source_type)?;
    let(active_attacks,attack_limit,attack_budget)=s.combat.defense_budget()?;
    let mut input=AttackInput{global_flags,tick,cooldown:i32::try_from(a.brain.attack_retry_at).map_err(|_|"ordinary defense deadline outside signed clock")?,
        slot:a.animation.action(),slot_variant:base,slot_variant_cc:alternate,event_flags:u32::from(a.animation.source_playback().events()),
        frame:a.animation.next_frame(),target_index:i32::from(target.slot),mode:a.brain.claim.player_mode(),
        x:a.body.source_position.x,z:a.body.source_position.z,heading:a.brain.heading_index as i16,target_slot:target.action,
        target_x:target.position.x,target_z:target.position.z,target_heading:target.heading,target_enabled:target.prediction_enabled(),
        chance:a.brain.attack_chance,random_chance:0,random_variant:0,active_attacks,attack_limit,attack_budget};
    let preconditions=pc_enemy_attack::attack_preconditions(s.executable,input)?;
    observe(if preconditions{"admitted"}else{"preconditions_rejected"},serde_json::json!({
        "action_before":input.slot,"action_after":input.slot,"target":input.target_index,"target_action":input.target_slot,
        "tick":input.tick,"cooldown":input.cooldown,"frame":input.frame,"mode":input.mode,
        "event_flags":input.event_flags,"global_flags":input.global_flags,"target_enabled":input.target_enabled,
        "chance":input.chance,"active_attacks":input.active_attacks,"attack_limit":input.attack_limit,"attack_budget":input.attack_budget,
        "position":[input.x,input.z],"target_position":[input.target_x,input.target_z],"heading":input.heading,"target_heading":input.target_heading}));
    if !preconditions{return Ok(false)}
    input.random_chance=s.combat.attack_chance_word();
    let holding=pc_enemy_attack::effective_slot(input.slot,base,alternate)==0x3c;
    if u32::from(input.chance)>=input.random_chance&255&&!holding&&input.mode==1
        &&matches!(pc_enemy_attack::target_category(target.action),1|4){input.random_variant=s.combat.attack_variant_word();}
    let out=pc_enemy_attack::decide(s.executable,input,a.equipment.right.is_some()||a.equipment.left.is_some())?;
    observe("evaluated",serde_json::json!({"action_before":input.slot,"action_after":out.selected_slot.unwrap_or(input.slot),
        "target":input.target_index,"random_chance":input.random_chance,"random_variant":input.random_variant,
        "attacked":out.attacked,"requested_slot":out.selected_slot,"drop_held_items":out.drop_held_items,"cooldown_after":out.cooldown}));
    a.brain.attack_retry_at=u64::try_from(out.cooldown).map_err(|_|"ordinary defense returned negative deadline")?;
    if out.drop_held_items{
        super::scripted_recovery::release_hands(a,s)?;
    }
    if let Some(slot)=out.selected_slot{select(a,s,slot)?;}
    if out.attacked&&!holding{s.combat.attack_started(s.tick);}
    Ok(out.attacked)
}


