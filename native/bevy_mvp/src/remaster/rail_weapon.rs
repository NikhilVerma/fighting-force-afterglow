//! Map-region extraction from PC 004378b0, 0040e790..0040e850 and 00411bb0.
//! Static file identities stay in the loader; the actor owns its animation.
use crate::game::{PlayerIntents, PlayerSlot};
use crate::actor_contact_history::ActorContactHistory;
use super::{Body, Fighter, Player, PlayerStride, StageRun};
use super::world_items::{PlayerEquipment, WorldItems};
use crate::{camera_heading::CameraHeading, character_visual::CharacterAssets,
    content::{CharacterId, MotionProfile}, game_audio::SoundCueQueue, player_heading::PlayerHeading,
    telemetry::Telemetry,
    world_collision::{FixedPoint, WorldCollision}};
use bevy::prelude::*;

#[derive(Clone, Debug)]
pub struct ExtractionRegion {
    pub map_record: usize,
    pub bounds: [i32; 4], // min x, min z, max x, max z
    pub heading: u16,
    pub source_mpd_offset: usize,
    ///Actual expanded scene cell; mirrored placements can share an MPD offset.
    pub source_scene_slot: usize,
    pub model: i32,
    pub object_position: FixedPoint,
}
impl ExtractionRegion {
    pub fn contains_facing(&self, position: FixedPoint, heading: u16) -> bool {
        let [min_x,min_z,max_x,max_z] = self.bounds;
        let x=position.x>>16; let z=position.z>>16;
        let facing = match self.heading {
            0 => heading > 0x780 || heading < 0x80,
            0x200 => 0x180 < heading && heading < 0x280,
            0x400 => 0x380 < heading && heading < 0x480,
            0x600 => 0x580 < heading && heading < 0x680,
            _ => false,
        };
        min_x < x && x < max_x && min_z < z && z < max_z && facing
    }
}

/// Mutable rail models belong to the shared gameplay world, independent of
/// optional scripted cinematics. This resource is included in full snapshots.
#[derive(Resource,Clone,Debug,Default)]
pub struct ExtractedRails {
    ///Keys are stage-local source SceneSlots, never MPD placement offsets.
    pub models: std::collections::BTreeMap<usize,i32>,
}
impl ExtractedRails {
    pub fn model(&self,region:&ExtractionRegion)->i32 {
        self.models.get(&region.source_scene_slot).copied().unwrap_or(region.model)
    }
}

/// 004378b0 visits records in order. Each direction callback can overwrite
/// the link, so the last intact region facing the player wins.
pub(super) fn facing_rail<'a>(
    collision: &'a WorldCollision,
    rails: &ExtractedRails,
    position: FixedPoint,
    heading: u16,
) -> Option<(usize, &'a ExtractionRegion)> {
    collision.extraction_regions().iter().enumerate().rev().find(|(_, region)| {
        region.contains_facing(position, heading) && rails.model(region) == region.model
    })
}

pub fn reset(run:Res<StageRun>,mut rails:ResMut<ExtractedRails>) {
    if run.ticks==0 {rails.models.clear();}
}

/// All fields travel with PlayerEquipment in existing full-state checkpoints.
#[derive(Clone, Copy, Debug)]
pub struct WrenchAnimation {
    pub region: usize,
    pub frame: usize,
    pub committed: bool,
}

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct RailParams<'w, 's> {
    collision: Res<'w, WorldCollision>,
    frame_geometry: Res<'w, super::cached_actor_geometry::ActorFrameGeometry>,
    rails: ResMut<'w, ExtractedRails>,
    motion: (Res<'w, MotionProfile>, Option<Res<'w, crate::player_motion::SecondaryPlayerMotion>>),
    motion_math: Res<'w, crate::motion_math::MotionMath>,
    art: Res<'w, CharacterAssets>,
    camera: Res<'w, CameraHeading>,
    grapple: Res<'w, super::player_grapple::PlayerGrapple>,
    enemy_grab: Res<'w, super::enemy_grab::EnemyGrab>,
    lives: Res<'w, crate::player_life::PlayerLives>,
    run: Res<'w, StageRun>,
    time: Res<'w, Time<Fixed>>,
    intents: ResMut<'w, PlayerIntents>,
    items: ResMut<'w, WorldItems>,
    sounds: ResMut<'w, SoundCueQueue>,
    combat: ResMut<'w, super::CombatDirector>,
    telemetry: ResMut<'w, Telemetry>,
    player: Query<'w, 's, (Entity,&'static mut Body,&'static mut Fighter,&'static mut PlayerStride,&'static mut PlayerHeading,&'static mut PlayerEquipment,&'static mut ActorContactHistory,&'static CharacterId,&'static mut super::actor_carry_state::ActorCarryState,
        &'static mut super::player_action_completion::PlayerActionCompletion,&'static super::ActorSlot),With<Player>>,
}
pub(crate) fn update(params:RailParams<'_, '_>) {
    let mut actors=params.player.iter().map(|(entity,..)|entity);
    let subject=actors.next().filter(|_|actors.next().is_none());
    drop(actors);
    rail_for(subject,crate::game::PlayerSlot::FIRST,params);
}

///A callback-local decision, never a saved action or an extra clock.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(crate) enum RailDisposition { ContinueController, ConsumedController }

///Borrowed normal-primary admission, called only after jump/special priority.
///No action clock or ownership survives outside existing PlayerEquipment.
pub(super) struct Admission<'a> {
    pub actor_slot:super::ActorSlot,
    pub tick:u64,
    pub body:&'a mut Body,
    pub fighter:&'a Fighter,
    pub stride:&'a mut PlayerStride,
    pub heading:&'a PlayerHeading,
    pub equipment:&'a mut PlayerEquipment,
    pub contacts:&'a mut ActorContactHistory,
    pub character:&'a CharacterId,
    pub carry:&'a mut super::actor_carry_state::ActorCarryState,
    pub completion:&'a mut super::player_action_completion::PlayerActionCompletion,
    pub intent:&'a mut super::PlayerIntent,
    pub collision:&'a WorldCollision,
    pub frame_geometry:&'a super::cached_actor_geometry::ActorFrameGeometry,
    pub rails:&'a ExtractedRails,
    pub motion:&'a MotionProfile,
    pub art:&'a CharacterAssets,
    pub camera:&'a CameraHeading,
    pub grapple:&'a super::player_grapple::PlayerGrapple,
    pub items:&'a mut WorldItems,
    pub telemetry:&'a mut Telemetry,
    pub selection:Option<&'a mut super::player_action_selection::PlayerActionSelection>,
}
pub(super) fn try_begin(admission:Admission<'_>)->bool {
    let Admission{actor_slot,tick,body,fighter,stride,heading,equipment,contacts,character,carry,completion,intent,
        collision,frame_geometry,rails,motion,art,camera,grapple,items,telemetry,mut selection}=admission;
        let owner=match crate::game::PlayerSlot::new(actor_slot.0){
            Ok(owner)=>owner,Err(error)=>{error!("rail player owner: {error}");return false;}
        };
        let target = intent.interaction_target();
        if intent.queued_attack!=Some(super::AttackKind::Punch)
            && !matches!(target, Some(super::pickup_prompt::InteractionTarget::Rail(_))) {return false;}
        if (stride.running && stride.moving) || fighter.attack.is_some()
            || stride.reaction.is_some() || stride.jump.is_some() || equipment.animation.is_some()
            || equipment.held_action.is_some() {
            telemetry.record_event(tick,"rail_wrench_rejected","actor busy or running");return false;
        }
        let Some((index,region))=facing_rail(collision, rails, body.source_position, heading.index) else {
            telemetry.record_event(tick,"rail_wrench_rejected",&format!("no intact facing region; regions={} position=({}, {}) heading={}",collision.extraction_regions().len(),body.source_position.x,body.source_position.z,heading.index));
            return false;
        };
        if let Some(super::pickup_prompt::InteractionTarget::Rail(expected)) = target
            && index != expected {
            intent.action_buffers.interaction = None;
            telemetry.record_event(tick, "interact_unavailable", "rail changed");
            return false;
        }
        //44FB30 checks37B80 before44FB5A selects82 through44E320.
        if art.bound_action_clip(*character,0x82).is_none(){return false;}
        let raw=if let Some(selection)=selection.as_deref(){selection.raw()}else{
            match super::player_action_selection::current_for_request_for_owner(owner,*character,&fighter,&stride,&equipment,&grapple,&art,&items) {
                Ok(raw)=>raw,Err(error)=>{error!("rail entry action: {error}");return false;}
            }
        };
        if equipment.right.is_some() || equipment.left.is_some() {
            //44FB4B calls432330 BEFORE selecting82.438FB0 therefore reads
            //the existing pre-player cache, never a new WRENCH1 frame0 pose.
            let view=match frame_geometry.bound_view(actor_slot) {
                Ok(view)=>view,
                Err(error)=>{error!("rail hand release cache: {error}");return false;}
            };
            let mut points=[[0;3];2];
            for (index,hand,joint) in [(0,equipment.right,3),(1,equipment.left,2)] {
                if hand.is_some() { match view.joint(&art,joint,camera.pose()) {
                    Ok(point)=>points[index]=point,
                    Err(error)=>{error!("rail hand release joint: {error}");return false;}
                }}
            }
            if let Err(error)=equipment.release_hands(items,points[0],points[1]) {
                error!("rail hand release: {error}");return false;
            }
        }
        //44FB5A observes the pre-release action, with both hands now empty.
        if let Some(selection)=selection.as_deref_mut(){
            let _=selection.request_from(carry,raw,0x82,equipment,items,motion);
        }else{let _=super::player_action_selection::request(carry,raw,0x82,None,None,motion.has_player_slot(0x47));}
        stride.moving=false; stride.turn_frame=None;stride.jump=None;
        contacts.clear(); //accepted44E320→437A60 WRENCH1 selection
        super::player_action_completion::selection_accepted(completion);
        equipment.wrench=Some(WrenchAnimation {region:index,frame:0,committed:false});
        super::clear_held_action_input(intent);
        telemetry.record_event(tick,"rail_wrench_start",&format!("record={} mpd={:#x} model={:#x}",region.map_record,region.source_mpd_offset,region.model));
    true
}

pub(crate) fn rail_for(subject:Option<Entity>,owner:crate::game::PlayerSlot,params:RailParams<'_, '_>)->RailDisposition {
    advance_impl(subject,owner,params,true)
}
pub(crate) fn advance_for(subject:Option<Entity>,owner:crate::game::PlayerSlot,params:RailParams<'_, '_>)->RailDisposition {
    advance_impl(subject,owner,params,false)
}
fn advance_impl(subject:Option<Entity>, owner:crate::game::PlayerSlot,params:RailParams<'_, '_>,allow_admission:bool) -> RailDisposition {
    let RailParams { collision, frame_geometry, mut rails, motion, motion_math, art, camera, grapple, enemy_grab, lives, run, time, intents, mut items, mut sounds, mut combat, mut telemetry, mut player } = params;
    let Some(subject)=subject else{return RailDisposition::ContinueController};
    let Ok((_entity,mut body,mut fighter,mut stride,mut heading,mut equipment,mut contacts,character,mut carry,mut completion,actor_slot))=player.get_mut(subject) else {return RailDisposition::ContinueController};
    let motion = match crate::player_motion::motion_for_player(&motion.0,motion.1.as_deref(),
        collision.stage_id(),owner,*actor_slot,*character) {
        Ok(motion)=>motion,
        Err(error)=>{error!("rail player motion: {error:?}");return RailDisposition::ContinueController;}
    };
    let mut intent = intents.map_unchanged(|bank| bank.get_mut(owner));
    if fighter.health <= 0 || lives.get(owner).is_dying() {equipment.wrench=None;return RailDisposition::ContinueController;}
    if grapple.links(super::ActorSlot(owner.index() as u8)).holding.is_some()||enemy_grab.links(super::ActorSlot(owner.index() as u8)).held_by.is_some(){return RailDisposition::ContinueController;}
    if equipment.wrench.is_none() {
        if !allow_admission || !try_begin(Admission{
            actor_slot:*actor_slot,tick:run.ticks+1,
            body:&mut body,fighter:&fighter,stride:&mut stride,heading:&heading,equipment:&mut equipment,
            contacts:&mut contacts,character,carry:&mut carry,completion:&mut completion,intent:&mut intent,
            collision:&collision,frame_geometry:&frame_geometry,rails:&rails,motion,art:&art,
            camera:&camera,grapple:&grapple,items:&mut items,telemetry:&mut telemetry,selection:None,
        }){return RailDisposition::ContinueController;}
    }
    let mut action=equipment.wrench.expect("wrench selected above");
    let region=&collision.extraction_regions()[action.region];
    let frame=action.frame;
    //frame is the next decode cursor; the pre-player cache retains its
    //preceding decoded flags (frame0 repeats after selection).
    let event_frame=frame.saturating_sub(1);
    let event=motion.player_event("WRENCH1",event_frame);
    //44FF69..44FF78 clears the same word before411BB0 callback dispatch.
    if event&0x800!=0{contacts.clear();}
    body.velocity=Vec2::ZERO;
    let first_callback=event&0x1000!=0 && !(0..event_frame).any(|prior|motion.player_event("WRENCH1",prior)&0x1000!=0);
    if event&0x1000!=0 {
        // The callback locks the associated collision row to nonblocking
        // code 0x11. Region association/model state prevent a second pickup.
        if event&0x800!=0 && !action.committed {
            let (broken,weapon)=match region.model {0x273=>(0x274,0x1ed),0x297=>(0x298,0x1ee),0x32d=>(0x32e,0x1ff),_=>return RailDisposition::ConsumedController};
            rails.models.insert(region.source_scene_slot,broken);
            fighter.bonus_tokens=fighter.bonus_tokens.wrapping_add(1);
            equipment.right=items.spawn_actor_held_item(weapon,
                i16::from(fighting_force_pc_core::pc_stage_initial_state::item_default_use_count(weapon as i16)),body.source_position);
            equipment.right_model=equipment.right.map(|_|weapon);
            sounds.push(0x21,0xff,0x1800);
            action.committed=true;
            telemetry.record_event(run.ticks+1,"rail_extracted",&format!("mpd={:#x} model={weapon:#x} held={:?}",region.source_mpd_offset,equipment.right));
        } else if first_callback {
            //411CBD reads the already prepared438FB0 joint3. It does not
            //decode this WRENCH1 frame or substitute Hawk's animation bank.
            let point=match frame_geometry.bound_view(super::ActorSlot(owner.index() as u8))
                .and_then(|view|view.joint(&art,3,camera.pose())) {
                Ok(point)=>point,Err(error)=>{error!("rail alignment cache: {error}");return RailDisposition::ConsumedController;}
            };
            let kind=match character.player_source_kind().and_then(|k|
                fighting_force_pc_core::pc_player_character::PcPlayerCharacter::from_index(k as usize).ok()) {
                Some(kind)=>kind,None=>{error!("rail actor is not a selected fighter: {character:?}");return RailDisposition::ConsumedController;}
            };
            let [x,z]=match fighting_force_pc_core::pc_rail_alignment::snapped_position(
                collision.executable(),kind,region.heading,
                [body.source_position.x,body.source_position.z],
                [region.object_position.x,region.object_position.z],point) {
                Ok(position)=>position,Err(error)=>{error!("rail alignment: {error}");return RailDisposition::ConsumedController;}
            };
            heading.index=region.heading;
            fighter.facing=crate::enemy_steering::facing(heading.index);
            body.source_position=FixedPoint{x,z};body.position=body.source_position.world();
        } else if event&0x800==0 {
            //411BB0 delegates effort audio to408A80 for the actual actor.
            let kind=character.player_source_kind().expect("rail selected fighter identity");
            let voice=fighting_force_pc_core::pc_combat_audio::actor_grab_voice(kind);
            sounds.push(voice.id as i32,voice.volume as i32,voice.pitch as i32);
        }
    }
    let kind=character.player_source_kind().expect("rail selected fighter identity");
    super::player_frame_events::emit_step_event(event,kind,&mut combat,&mut sounds);
    let mut root=if frame==0 {
        crate::content::RootStep{lateral:stride.last_root.lateral,forward:motion.wrench_entry.forward}
    }else{motion.wrench_steps[frame-1]};
    if super::player_action_completion::requested(&completion,0x82)||frame>=motion.wrench_steps.len() {
        //Actual45119C exhausted82 path reaches451EEF→44E320(45).
        //44E320 may choose a held STBY alias, but selection still clears52.
        let left=equipment.left.and_then(|slot|items.slots.get(slot)).map(|item|item.model_id);
        let right=equipment.right.and_then(|slot|items.slots.get(slot)).map(|item|item.model_id);
        let selected=super::player_action_selection::request(&mut carry,0x82,0x45,left,right,motion.has_player_slot(0x47));
        if let Some(selected)=selected {
            super::player_action_completion::selection_accepted(&mut completion);
            match art.action_clip(*character,selected as u16) {
                Ok(clip)=>root.forward=clip.selection_preload[1]>>15,
                Err(error)=>{error!("rail completion idle root: {error}");return RailDisposition::ConsumedController;}
            }
        }
        contacts.clear();
        equipment.wrench=None;
        stride.stand_frame=Some(0);
    } else {equipment.wrench=Some(action);}
    //The shared438670 host consumes this root, advances this SAME wrench
    //cursor and separates later. Never pre-move Body or advance its cursor.
    body.velocity=if first_callback {Vec2::ZERO}else{
        motion_math.displacement(root,heading.index)/time.delta_secs()
    };

    RailDisposition::ConsumedController
}

///One438670 operation shared by both registered movement hosts. The caller
///has performed source presence/finished/clamp admission and owns separation.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum LateRailMotion { NotRail, Finished, Moved(FixedPoint) }
pub(super) fn prepare_late_motion(equipment:&mut PlayerEquipment,stride:&mut PlayerStride,
    motion:&MotionProfile,current:FixedPoint,velocity:Vec2,dt:f32)->Result<LateRailMotion,String> {
    let Some(wrench)=equipment.wrench.as_mut()else{return Ok(LateRailMotion::NotRail)};
    if wrench.frame>=motion.wrench_steps.len(){return Ok(LateRailMotion::Finished)}
    let decoded=*motion.wrench_steps.get(wrench.frame).ok_or("rail late decode exceeds authored clip")?;
    let delta=FixedPoint::from_world(velocity*dt);
    let proposal=FixedPoint{x:current.x.wrapping_add(delta.x),z:current.z.wrapping_add(delta.z)};
    wrench.frame+=1;
    stride.last_root=decoded;
    Ok(LateRailMotion::Moved(proposal))
}




#[path="rail_checkpoint.rs"]
mod checkpoint;
