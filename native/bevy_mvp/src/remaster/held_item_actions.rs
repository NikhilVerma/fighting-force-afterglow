//! Source-driven hand action choices and held-contact timing.
//! The player loop owns animation playback; this module owns the item rules.
use crate::game::{PlayerPosesBeforeUpdate, PlayerSlot,PlayerLives};
use super::player_grapple::PlayerGrapple;
#[path="held_contact_response.rs"]
mod held_contact_response;
use crate::actor_contact_history::ActorContactHistory;
use bevy::ecs::system::SystemParam;
use crate::character_pose::SimulationPose;
use super::cached_actor_geometry::{ActorFrameGeometry, GeometryView};

///438FB0 reads geometry left by the previous actor-motion pass, including
///after action selection. An available cache must match this exact actor.
pub(super) fn pre_input_geometry<'a>(
    cache: Option<&'a ActorFrameGeometry>, entity: Entity, slot: ActorSlot, character: CharacterId,
    visual: Option<&'a SimulationPose>, pose: &PlayerPoseBeforeUpdate,
) -> Result<GeometryView<'a>, String> {
    if character.player_source_kind().is_none() { return Err("held player geometry requires selected fighter identity".into()); }
    if let Some(cache) = cache {
        cache.get(entity, slot)?;
        return Ok(cache.view(entity, slot));
    }
    let point=super::super::world_collision::FixedPoint::from_world(pose.position);
    Ok(GeometryView::Decoded { character,
        pose:visual.ok_or("held action lacks cached pre-input SimulationPose")?,
        origin:[point.x,0,point.z], heading:pose.heading })
}
use super::super::{
    camera_heading::CameraHeading,
    character_visual::CharacterAssets,
    content::{CharacterId, MotionProfile, StageBlueprint},
    damage::DamageRules,
    enemy_combat::CombatDirector,
    enemy_reaction::{self, EnemyReaction, EnemyReactionClip},
    hit_reaction::relative_attack_bearing,
    jeep_impact::{JeepContact, JeepResponse},
    object_contact::{apply_stage11_gate_contact, route_gate_events},
    player_heading::PlayerHeading,
    player_proximity::{self, NearbyActor},
    stage_flow::StageSection,
    world_collision::WorldCollision,
};
use super::projectile_map_contact::{ProjectileMapOutcome, apply_projectile_map_hit};
use super::world_effects::WorldEffects;
use crate::game_audio::SoundCueQueue;
use super::world_items::{EnemyEquipment, ItemLocation, PlayerEquipment, WorldItems};
use super::{
    ActorSlot, Body, Enemy, EnemyBrain, Fighter, Player, PlayerPoseBeforeUpdate, Prop, StageRun,
    TargetHitFeedback,
};
use bevy::prelude::*;
use fighting_force_pc_core::pc_first_level_item_use::{
    HeldItemAction, use_first_level_right_hand_item,
};
use fighting_force_pc_core::{
    pc_damage::{DamageInput, apply_damage},
    pc_free_item_actor_contact::actor_radius,
    pc_held_item_actor_contact::breakable_held_model,
    pc_item_projectile::{self, Impact, Projectile, ProjectileWorld},
    pc_item_projectile_impacts::{ActorImpactCandidate, first_actor_impact},
    pc_item_projectile_selectors::{ActorHitCandidate, MapHitRecord, select_actor, select_map},
    pc_missile_spawn,
    pc_stage_gate_activation::GateEvent,
};

#[derive(Clone, Copy, Debug)]
pub struct HeldAnimation {
    pub clip: &'static str,
    pub frame: usize,
    pub selected_tick: u64,
    /// 0040e290 or 0040e0d0 fires on selection of SHOOT1/SHOOT3,
    /// before the next pose tick.
    pub shot_pending: bool,
    /// Signed action callback count (+54), independent of the frame cursor.
    pub event_count:i16,
}

impl HeldAnimation {
    pub fn count_event(&mut self){self.event_count=self.event_count.wrapping_add(1);}
    pub fn should_eject_casing(self)->bool{self.clip=="SHOOT1"&&self.event_count==0}

    /// Animation slot read by the common player-facing pass in 0044e970.
    pub fn source_slot(self) -> Option<i32> {
        match self.clip {
            "BAT1" => Some(0x23),
            "BAT2" => Some(0x25),
            "BAT3" => Some(0x26),
            "KNIFE2" => Some(0x2b),
            "KNIFE3" => Some(0x2c),
            "SHOOT1" => Some(0xc0),
            "SHOOT2" => Some(0xc1),
            "SHOOT3" => Some(0xc3),
            "SHOOT5" => Some(0xc4),
            "THROW2A" => Some(0x9f),
            "THROW2B" => Some(0xa0),
            "THROW3A" => Some(0xa1),
            "THROW3B" => Some(0xa2),
            "THROW5A" => Some(0xa3),
            "THROW5B" => Some(0xa4),
            "DRINK" => Some(0x84),
            _ => None,
        }
    }
}

/// 0044e970's continuation requires primary input, event 0x200 and a
/// right-hand item. The caller consumes the input when selecting this clip.
pub fn melee_continuation(clip: &str, events: u16, right_item: bool) -> Option<&'static str> {
    if !right_item || events & 0x200 == 0 { return None; }
    match clip {
        "BAT1" => Some("BAT2"),
        "BAT2" => Some("BAT3"),
        "KNIFE2" => Some("KNIFE3"),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActionStart {
    EmptyHand,
    Started,
    MovementGate,
    Exhausted { sound_id: u32 },
    Unsupported(i32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LeftHandStart {
    EmptyHand,
    RightHandPriority,
    NotStanding,
    ReleaseBoth,
    Throw5A,
    Unsupported(i32),
}

/// 0044e970 tests right then left for the secondary attack counters 2/3.
/// The primary counter 0 uses a separate held-item branch. The caller
/// supplies the raw animation slot so 0x4e remains distinguishable.
pub fn begin_left_hand_action(
    equipment: &mut PlayerEquipment,
    items: &WorldItems,
    raw_slot: i32,
    tick: u64,
) -> LeftHandStart {
    if equipment.right.is_some() {
        return LeftHandStart::RightHandPriority;
    }
    let Some(slot) = equipment.left else {
        return LeftHandStart::EmptyHand;
    };
    let Some(item) = items.slots.get(slot) else {
        return LeftHandStart::Unsupported(-1);
    };
    if item.location != ItemLocation::Held {
        return LeftHandStart::Unsupported(item.model_id);
    }
    if fighting_force_pc_core::pc_player_animation_choice::base_movement_slot(raw_slot) != 0x45 {
        return LeftHandStart::NotStanding;
    }
    if raw_slot == 0x4e {
        equipment.held_action = Some(HeldAnimation {
            clip: "THROW5A", frame: 0, selected_tick: tick, shot_pending: false, event_count:0,
        });
        LeftHandStart::Throw5A
    } else {
        LeftHandStart::ReleaseBoth
    }
}

/// PC 0044fc0d selects the right-hand action and mutates counted pistol uses.
/// Unsupported items consume the request instead of becoming an unarmed punch.
pub fn begin_right_hand_use(
    equipment: &mut PlayerEquipment,
    items: &mut WorldItems,
    tick: u64,
) -> ActionStart {
    let Some(slot) = equipment.right else {
        return ActionStart::EmptyHand;
    };
    let Some(item) = items.slots.get_mut(slot) else {
        return ActionStart::Unsupported(-1);
    };
    if item.location != ItemLocation::Held {
        return ActionStart::Unsupported(item.model_id);
    }
    if item.model_id == 0x203 {
        if item.use_count <= 0 {
            return ActionStart::Exhausted { sound_id: 0x1b };
        }
        item.set_use_count(item.use_count-1);
        equipment.held_action = Some(HeldAnimation {
            clip: "SHOOT2", frame: 0, selected_tick: tick, shot_pending: true, event_count:0,
        });
        return ActionStart::Started;
    }
    let mut source = HeldItemAction {
        model_id: item.model_id,
        use_count: item.use_count,
    };
    let Ok(choice) = use_first_level_right_hand_item(&mut source) else {
        return ActionStart::Unsupported(item.model_id);
    };
    let (clip, shot_pending) = match choice.animation_slot {
        Some(0x23) => ("BAT1", false),
        Some(0x2b) => ("KNIFE2", false),
        Some(0xa1) => ("THROW3A", false),
        Some(0x9f) => ("THROW2A", false),
        Some(0xc0) if choice.projectile_callback || choice.missile_callback => ("SHOOT1", true),
        Some(0xc3) if choice.missile_callback => ("SHOOT3", true),
        None if choice.sound_id.is_some() => {
            return ActionStart::Exhausted { sound_id: choice.sound_id.unwrap() };
        }
        _ => return ActionStart::Unsupported(item.model_id),
    };
    item.set_use_count(source.use_count);
    equipment.held_action = Some(HeldAnimation {
        clip,
        frame: 0,
        selected_tick: tick,
        shot_pending,
        event_count:choice.initial_event_count,
    });
    ActionStart::Started
}

/// The primary-button left-hand branch of PC 0044e970. The source counts
/// uses before firing and retains the held item when its magazine is empty.
pub fn begin_left_hand_use(
    equipment: &mut PlayerEquipment,
    items: &mut WorldItems,
    raw_slot: i32,
    tick: u64,
) -> ActionStart {
    if equipment.right.is_some() {
        return ActionStart::Unsupported(-1);
    }
    if !matches!(
        fighting_force_pc_core::pc_player_animation_choice::base_movement_slot(raw_slot),
        0x45 | 0x52
    ) {
        return ActionStart::MovementGate;
    }
    let Some(slot) = equipment.left else { return ActionStart::EmptyHand };
    let Some(item) = items.slots.get_mut(slot) else { return ActionStart::Unsupported(-1) };
    if item.location != ItemLocation::Held { return ActionStart::Unsupported(item.model_id) }
    let clip = match item.model_id {
        0x1f8 => "SHOOT5",
        0x203 => "SHOOT2",
        other => return ActionStart::Unsupported(other),
    };
    if item.use_count <= 0 {
        return ActionStart::Exhausted { sound_id: 0x1b };
    }
    item.set_use_count(item.use_count-1);
    equipment.held_action = Some(HeldAnimation {
        clip, frame: 0, selected_tick: tick, shot_pending: true, event_count:0,
    });
    ActionStart::Started
}

/// PC 0044e970 consumes the held right-hand kick before the unarmed kick.
/// The current host exposes the ordinary standing path (slot 0x9f).
pub fn begin_right_hand_throw(
    equipment: &mut PlayerEquipment,
    items: &WorldItems,
    raw_slot:i32,
    tick: u64,
) -> ActionStart {
    let Some(slot) = equipment.right else { return ActionStart::EmptyHand };
    let Some(item) = items.slots.get(slot) else { return ActionStart::Unsupported(-1) };
    if item.location != ItemLocation::Held { return ActionStart::Unsupported(item.model_id) }
    if fighting_force_pc_core::pc_player_animation_choice::base_movement_slot(raw_slot)!=0x45{return ActionStart::MovementGate}
    let selected=fighting_force_pc_core::pc_first_level_item_use::configured_x_right_hand(raw_slot).animation_slot;
    let clip=match selected{Some(0x9f)=>"THROW2A",Some(0xa1)=>"THROW3A",_=>return ActionStart::Unsupported(item.model_id)};
    equipment.held_action = Some(HeldAnimation {
        clip, frame: 0, selected_tick: tick, shot_pending: false, event_count:0,
    });
    ActionStart::Started
}

///44FC0D: request arming only AFTER the actualTHROW2A selection. The caller
///writes the returned fuse to this same inventory alias, then spawns40EFD0.
///An alreadyarmed/negativefuse item consumes neither another reset nor RNG.
pub fn right_hand_grenade_arming(equipment:&PlayerEquipment,items:&WorldItems)
    ->Option<(usize,fighting_force_pc_core::pc_grenade_explosion::ArmOnThrow)>{
    if equipment.held_action.as_ref()?.clip!="THROW2A"{return None}
    let slot=equipment.right?;let item=items.slots.get(slot)?;
    if item.location!=ItemLocation::Held{return None}
    fighting_force_pc_core::pc_grenade_explosion::arm_on_throw(item.model_id,item.use_count).map(|arm|(slot,arm))
}

pub fn is_bat_contact_event(events: u16) -> bool {
    events & 0x400 != 0
}

/// Join PC 0044e970's SHOOT3 choice to 0040e0d0's shared item allocator.
/// The hand point comes from the character pose visible before this input
/// tick; the first free pool slot wins and a full pool emits no launch sound.
#[path = "player_rocket_launch.rs"]
pub(crate) mod player_rocket_launch;

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct RocketParams<'w, 's> {
    owner_motion:crate::character_pose::PoseMotionParams<'w>,
    run: Res<'w, StageRun>,
    geometry: (Res<'w, CharacterAssets>, Option<Res<'w, ActorFrameGeometry>>),
    camera: Res<'w, CameraHeading>,
    poses: Res<'w, PlayerPosesBeforeUpdate>,
    items: ResMut<'w, WorldItems>,
    sounds: ResMut<'w, SoundCueQueue>,
    player: Query<'w, 's, (Entity, &'static ActorSlot, &'static Body, &'static PlayerHeading, &'static mut PlayerEquipment, &'static SimulationPose, &'static CharacterId), With<Player>>,
    aim: Res<'w, crate::player_aim::PlayerAim>,
    target_bodies: Query<'w, 's, (&'static ActorSlot, &'static Body)>,
}
pub(crate) fn resolve_rocket_launch(params:RocketParams<'_, '_>) {
    let mut actors=params.player.iter().map(|(entity,..)|entity);
    let subject=actors.next().filter(|_|actors.next().is_none());
    drop(actors);
    rocket_for(subject,params);
}

pub(crate) fn rocket_for(subject:Option<Entity>,params:RocketParams<'_,'_>){
    if let Some(subject)=subject{if let Err(error)=rocket_for_owner(subject,PlayerSlot::FIRST,params){error!("rocket owner service: {error}");}}
}
pub(crate) fn rocket_for_owner(subject:Entity,expected_owner:PlayerSlot,params:RocketParams<'_,'_>)->Result<(),String>{
    let RocketParams { owner_motion,run, geometry, camera, poses, mut items, mut sounds, mut player, aim, target_bodies } = params;
    let (characters, frame_geometry) = geometry;
    let Ok((entity, actor, _body, heading, mut equipment, visual, character)) = player.get_mut(subject) else {
        return Err("rocket selected player missing or invalid".into());
    };
    let Ok(owner) = PlayerSlot::new(actor.0) else {
        error!("rocket launch actor outside player slots: {:?}", actor);
        return Err("rocket actor outside player slots".into());
    };
    if owner!=expected_owner{return Err("rocket caller/actor owner mismatch".into())}
    owner_motion.for_actor(true,*actor,*character).map_err(|e|format!("rocket player bank: {e:?}"))?;
    if equipment.held_action.is_some_and(|a|a.shot_pending)
        &&aim.scanning_player.is_some_and(|slot|slot!=*actor){return Err("rocket shared aim owner mismatch".into())}
    let identity = player_rocket_launch::RocketLaunchIdentity::new(entity, *actor, owner)
        .expect("validated rocket launch actor identity");
    player_rocket_launch::launch_for_actor(
        identity, *character, heading, &mut equipment, visual,
        poses.get(identity.owner()), &characters, frame_geometry.as_deref(), &camera,
        &mut items, &mut sounds, &aim,
        target_bodies.iter().map(|(slot, body)| (slot.0, body.source_position)),
        run.ticks + 1,
    )?;
    Ok(())
}


/// PC 0043a8f0 uses a strict distance test against the runtime type radius.
pub fn bat_actor_in_range(point: [i32; 2], target: [i32; 2], radius: i32) -> bool {
    let dx = point[0].wrapping_sub(target[0]).wrapping_abs();
    let dz = point[1].wrapping_sub(target[1]).wrapping_abs();
    let distance = dx.max(dz).wrapping_add(dx.min(dz) >> 1);
    distance < radius
}

/// Shared live actor slot used by PC 00437800's projectile collision gate.
pub(crate) fn projectile_animation_slot(
    brain: &EnemyBrain,
    reaction: Option<&EnemyReaction>,
) -> i32 {
    if let Some(reaction) = reaction {
        reaction.clip.source_slot()
    } else if brain.birth_frame.is_some() {
        0xe9
    } else {
        match brain.motion {
            super::super::enemy_navigation::EnemyMotion::Stand => brain.idle_clip.slot(),
            super::super::enemy_navigation::EnemyMotion::Walk => 0x52,
            _ => 0x57,
        }
    }
}

/// The shared 0043a8f0 tail after a held weapon contacts an object or suit.
/// 00432330 releases right bone 3 before left bone 2 on the last use.
fn consume_bat_contact(
    equipment: &mut PlayerEquipment,
    items: &mut WorldItems,
    item_slot: usize,
    geometry: GeometryView<'_>,
    characters: &CharacterAssets,
    camera: &CameraHeading,
) -> Result<(i16, bool), String> {
    let before = items.slots.get(item_slot).ok_or("held weapon outside item pool")?.use_count;
    let release_points = if before <= 1 {
        Some([geometry.joint(characters, 3, camera.pose())?,
              geometry.joint(characters, 2, camera.pose())?])
    } else {
        None
    };
    let after = before.wrapping_sub(1);
    items.slots[item_slot].set_use_count(after);
    if let Some([right, left]) = release_points {
        equipment.release_hands(items, right, left)?;
        items.slots[item_slot].set_use_count(-1);
        items.slots[item_slot]
            .free_motion
            .as_mut()
            .ok_or("released held weapon has no source free-item motion")?
            .set_use_count(-1);
        Ok((-1, true))
    } else {
        Ok((after, false))
    }
}

pub(super) struct PistolRayWorld<'a> {
    pub collision: &'a WorldCollision,
    pub records: Vec<MapHitRecord>,
    pub candidates: [ActorHitCandidate; 8],
    pub impact: Option<Impact>,
    pub sparks: Vec<[i32; 3]>,
}

impl ProjectileWorld for PistolRayWorld<'_> {
    fn map_collision(&mut self, x: i32, z: i32) -> Result<i32, String> {
        select_map(self.collision.executable(), x, z, &self.records)
    }
    fn actor_collision(&mut self, x: i32, z: i32, projectile: &Projectile) -> Result<i32, String> {
        Ok(select_actor(x, z, Some(projectile.owner), &self.candidates))
    }
    fn impact(&mut self, impact: Impact, _projectile: &Projectile) -> Result<(), String> {
        self.impact = Some(impact);
        Ok(())
    }
    fn spawn_impact_effect(&mut self, x: i32, y: i32, z: i32) -> Result<(), String> {
        self.sparks.push([x, y, z]);
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum ShotRays { Three, One }

#[derive(Clone, Copy)]
struct ShotSpec {
    clip: &'static str,
    model: i32,
    rays: ShotRays,
    damage: i32,
    joint: u8,
}

impl ShotSpec {
    fn for_action(clip: &'static str, model: i32, character: CharacterId) -> Option<Self> {
        match (clip, model) {
            ("SHOOT1", 0x1f3..=0x1f7) => Some(Self { clip, model, rays: ShotRays::Three, damage: -60, joint: 3 }),
            ("SHOOT5", 0x1f8) => Some(Self { clip, model, rays: ShotRays::Three, damage: -100, joint: 3 }),
            //40E1C0 selects joint2 only for source kind2/Smasher.
            //The three-ray40E290 path above always selects joint3.
            ("SHOOT2", 0x203) => Some(Self { clip, model, rays: ShotRays::One, damage: -100,
                joint: if character == CharacterId::Smasher { 2 } else { 3 } }),
            _ => None,
        }
    }
}

pub(crate) fn pending_firearm(equipment:&PlayerEquipment,items:&WorldItems,character:CharacterId)->bool{
    let Some(action)=equipment.held_action.filter(|action|action.shot_pending)else{return false};
    equipment.right.or(equipment.left).and_then(|slot|items.slots.get(slot))
        .is_some_and(|item|ShotSpec::for_action(action.clip,item.model_id,character).is_some())
}

/// Shared PC primary firearm requests through 0040e290 and 0040e1c0.
/// Source models select the ray count and damage; live ECS state supplies
/// collision gates and ordered actor slots before the 0040f7f0 impact.
#[derive(SystemParam)]
pub struct PlayerFirearmSelector<'w,'s>{
    rules: Res<'w,crate::damage::DamageRules>,
    bikes:Query<'w,'s,(&'static ActorSlot,&'static Body,&'static super::scripted_movement_owner::ScriptedActorPlayback,
        &'static crate::actor_elevation::ActorElevation,&'static super::bike_integrity::BikeIntegrity),
        (With<super::BikeActor>,Without<Enemy>,Without<Player>)>,
    sequence:Option<ResMut<'w,crate::scripted_object_runtime::SequenceObjects>>,
}
#[path = "player_firearm.rs"]
pub(crate) mod player_firearm;

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct FirearmParams<'w, 's> {
    owner_motion:crate::character_pose::PoseMotionParams<'w>,
    lives:Res<'w,PlayerLives>,
    player_pairs:ResMut<'w,PlayerGrapple>,
    dev:Res<'w,super::DevStart>,
    side_effects: super::enemy_fire::projectile_npc_hit::NpcProjectileSideEffects<'w, 's>,
    run: ResMut<'w, StageRun>,
    stage: Res<'w, StageBlueprint>,
    camera: Res<'w, CameraHeading>,
    poses: Res<'w, PlayerPosesBeforeUpdate>,
    collision: ResMut<'w, WorldCollision>,
    geometry: (Res<'w, CharacterAssets>, Option<Res<'w, ActorFrameGeometry>>),
    combat: ResMut<'w, CombatDirector>,
    items: ResMut<'w, WorldItems>,
    effects: ResMut<'w, WorldEffects>,
    sounds: ResMut<'w, SoundCueQueue>,
    player: ParamSet<'w,'s,(Query<'w, 's,
        (
            Entity,
            &'static ActorSlot,
            &'static Fighter,
            &'static Body,
            &'static PlayerHeading,
            &'static mut PlayerEquipment,
            Option<&'static SimulationPose>,
            &'static CharacterId,
        ),
        (With<Player>, Without<Enemy>),
    >,crate::game::player_projectile_receiver::Receivers<'w,'s>)>,
    enemies: Query<'w, 's,
        (
            Entity,
            &'static mut Fighter,
            &'static Body,
            &'static mut EnemyBrain,
            &'static ActorSlot,
            &'static CharacterId,
            &'static mut EnemyEquipment,
            Option<&'static SimulationPose>,
        ),
        (With<Enemy>, Without<Player>),
    >,
    props: Query<'w, 's, &'static mut Prop>,
    target_hud: ResMut<'w, crate::game::PlayerTargetSelections>,
    selector: PlayerFirearmSelector<'w, 's>,
}
pub(crate) fn resolve_player_firearm_shot(mut params:FirearmParams<'_, '_>) {
    let subject={let players=params.player.p0();let mut actors=players.iter().map(|(entity,..)|entity);
        actors.next().filter(|_|actors.next().is_none())};
    firearm_for(subject,params);
}
pub(crate) fn firearm_for(subject:Option<Entity>,params:FirearmParams<'_,'_>){
    if let Some(subject)=subject{if let Err(error)=firearm_for_owner(subject,PlayerSlot::FIRST,params){error!("player firearm: {error}");}}
}
pub(crate) fn firearm_for_owner(subject:Entity,owner:PlayerSlot,params:FirearmParams<'_,'_>)->Result<(),String>{
    let FirearmParams{owner_motion,lives,mut player_pairs,dev,mut side_effects,mut run,stage,camera,poses,
        mut collision,geometry,mut combat,mut items,mut effects,mut sounds,mut player,mut enemies,mut props,
        mut target_hud,mut selector}=params;
    let(characters,frame_geometry)=geometry;
    {
        let players=player.p0();
        let(_,slot,_,_,_,equipment,_,character)=players.get(subject).map_err(|_|"selected firearm owner absent")?;
        if PlayerSlot::new(slot.0)?!=owner{return Err("firearm caller/actor owner mismatch".into())}
        owner_motion.for_actor(true,*slot,*character).map_err(|e|format!("firearm owner bank: {e:?}"))?;
        let Some(action)=equipment.held_action.filter(|a|a.shot_pending)else{return Ok(())};
        let Some(model)=equipment.right.or(equipment.left).and_then(|i|items.slots.get(i)).map(|i|i.model_id)else{return Err("pending firearm lacks actual held item".into())};
        if ShotSpec::for_action(action.clip,model,*character).is_none(){return Ok(())}
    }
    let rows=crate::game::player_projectile_receiver::candidates(&player.p1(),&owner_motion,&lives,
        &characters,&run,&items,&player_pairs,side_effects.enemy_pairs())?;
    let hit={
        //End the shooter Equipment borrow BEFORE acquiring the selected receiver.
        let mut owners=player.p0();
        let(entity,slot,fighter,body,heading,mut equipment,visual,character)=owners.get_mut(subject).map_err(|_|"firearm owner vanished")?;
        let identity=player_firearm::FirearmIdentity::new(entity,*slot,*character)?;
        player_firearm::fire_for_actor(identity,player_firearm::FirearmActor{fighter,body,heading,
            equipment:&mut equipment,visual,prior:poses.get(owner)},player_firearm::FirearmServices{
            side_effects:&mut side_effects,run:&mut run,stage:&stage,camera:&camera,collision:&mut collision,
            characters:&characters,frame_geometry:frame_geometry.as_deref(),combat:&mut combat,
            items:&mut items,effects:&mut effects,sounds:&mut sounds,enemies:&mut enemies,props:&mut props,
            target_hud:target_hud.get_mut(owner),selector:&mut selector,player_candidates:&rows,player_pairs:&player_pairs})?
    };
    if let Some(hit)=hit{
        let target=rows.iter().find(|row|row.actor==hit.victim).ok_or("independent firearm player victim vanished")?.entity;
        crate::game::player_projectile_receiver::receive(target,hit,&mut player.p1(),
            crate::game::player_projectile_receiver::Services{motion:&owner_motion,lives:&lives,art:&characters,
                geometry:frame_geometry.as_deref(),camera:&camera,run:&run,rules:&selector.rules,
                items:&mut items,pairs:&mut player_pairs,enemy_pairs:side_effects.enemy_pairs(),effects:&mut effects,combat:&mut combat,sounds:&mut sounds,god_mode:dev.god_mode})?;
    }
    Ok(())
}


#[derive(SystemParam)]
pub(crate) struct HeldNpcSelections<'w,'s>{
    commands:Commands<'w,'s>,
    actions:super::DedicatedNpcActions<'w,'s>,
    jet_runtimes:Query<'w,'s,&'static mut super::jet_native_controller::JetRuntime,With<Enemy>>,
    bikes:Query<'w,'s,&'static mut super::BikeActor,Without<Enemy>>,
}

/// The 0043a8f0 held contact checks stage objects before live suits.
#[path = "player_held_melee.rs"]
pub(crate) mod player_held_melee;

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct HeldMeleeParams<'w, 's> {
    selection: HeldNpcSelections<'w, 's>,
    clock_and_life: (ResMut<'w, StageRun>,ResMut<'w, super::PlayerLives>,ResMut<'w, super::PlayerGrapple>,ResMut<'w, super::enemy_grab::EnemyGrab>),
    scene: (Res<'w, StageBlueprint>, Option<ResMut<'w, crate::scripted_object_runtime::SequenceObjects>>),
    collision: ResMut<'w, WorldCollision>,
    motion: (Res<'w, MotionProfile>, Option<Res<'w, crate::player_motion::SecondaryPlayerMotion>>),
    damage: Res<'w, DamageRules>,
    geometry: (Res<'w, CharacterAssets>, Option<Res<'w, ActorFrameGeometry>>),
    camera: Res<'w, CameraHeading>,
    poses: Res<'w, PlayerPosesBeforeUpdate>,
    combat: ResMut<'w, CombatDirector>,
    effects: ResMut<'w, WorldEffects>,
    items: ResMut<'w, WorldItems>,
    feedback: TargetHitFeedback<'w>,
    player: Query<'w, 's,
        (Entity, &'static mut Fighter, &'static Body, &'static mut PlayerEquipment, &'static SimulationPose,&'static mut ActorContactHistory,&'static CharacterId,&'static PlayerHeading,&'static ActorSlot),
        (With<Player>, Without<Enemy>),
    >,
    enemies: Query<'w, 's,
        (
            Entity,
            &'static mut Fighter,
            &'static Body,
            &'static mut EnemyBrain,
            &'static ActorSlot,
            Option<&'static mut EnemyReaction>,
            Option<&'static super::EnemyStartupAction>,
            &'static mut super::npc_action_state::PendingNpcReaction,
            &'static CharacterId,
            &'static mut ActorContactHistory,
            &'static mut crate::actor_elevation::ActorElevation,
            &'static mut super::world_items::EnemyEquipment,
            Option<&'static SimulationPose>,
            Option<&'static mut crate::enemy_life::EnemyDeath>,
            Option<&'static super::MountedRider>,
        ),
        (With<Enemy>, Without<Player>),
    >,
    props: Query<'w, 's, &'static mut Prop>,
}
pub(crate) fn resolve_bat_contacts(params:HeldMeleeParams<'_, '_>) {
    let mut actors=params.player.iter().map(|(entity,..)|entity);
    let subject=actors.next().filter(|_|actors.next().is_none());
    drop(actors);
    held_melee_for(subject,params);
}

pub(crate) fn held_melee_for(subject:Option<Entity>, params:HeldMeleeParams<'_, '_>) {
    held_melee_events_for(subject,None,params);
}
pub(crate) fn held_melee_events_for(subject:Option<Entity>,retained_events:Option<u16>,params:HeldMeleeParams<'_,'_>){
    if let Some(subject)=subject{if let Err(error)=held_melee_events_for_owner(subject,PlayerSlot::FIRST,retained_events,params){error!("held melee owner: {error}");}}
}
pub(crate) fn held_melee_events_for_owner(subject:Entity,expected_owner:PlayerSlot,retained_events:Option<u16>,params:HeldMeleeParams<'_,'_>)->Result<(),String>{
    let HeldMeleeParams { mut selection, clock_and_life, scene, mut collision, motion, damage, geometry, camera, poses, mut combat, mut effects, mut items, mut feedback, mut player, mut enemies, mut props } = params;
    let (mut run, mut lives, mut player_pairs, mut enemy_pairs) = clock_and_life;
    let (stage, mut sequence_objects) = scene;
    let (characters, frame_geometry) = geometry;
    let Ok((entity, mut fighter, body, mut equipment, visual, mut contacts, character, heading, slot)) = player.get_mut(subject) else { return Err("held melee selected player missing".into()); };
    let Ok(identity) = player_held_melee::HeldMeleeIdentity::new(entity, *slot, *character) else {
        error!("held contact player has invalid actor slot {slot:?}");
        return Err("held melee actor identity invalid".into());
    };
    if identity.owner()!=expected_owner{return Err("held melee caller/actor owner mismatch".into())}
    let motion = match crate::player_motion::motion_for_player(&motion.0,motion.1.as_deref(),
        &stage.stage_id,identity.owner(),*slot,*character) {
        Ok(motion)=>motion,
        Err(error)=>return Err(format!("held contact player motion: {error:?}")),
    };
    let Ok(prior) = poses.for_actor(*slot) else {
        error!("held contact player has invalid actor slot {slot:?}");
        return Err("held contact prior player pose missing".into());
    };
    player_held_melee::contact_for_actor_events(identity,retained_events,
        player_held_melee::HeldMeleeActor {fighter: &mut fighter, body,
            equipment: &mut equipment, visual, contacts: &mut contacts, heading, prior},
        player_held_melee::HeldMeleeServices {
            selection: &mut selection, run: &mut run, lives: &mut lives,
            player_pairs: &mut player_pairs, enemy_pairs: &mut enemy_pairs,
            stage: &stage, sequence_objects: sequence_objects.as_deref_mut(),
            collision: &mut collision, motion, damage: &damage,
            characters: &characters, frame_geometry: frame_geometry.as_deref(), camera: &camera,
            combat: &mut combat, effects: &mut effects, items: &mut items,
            sounds: &mut feedback.sounds, target: feedback.target.get_mut(identity.owner()),
            enemies: &mut enemies, props: &mut props,
        },
    );
    Ok(())
}


















