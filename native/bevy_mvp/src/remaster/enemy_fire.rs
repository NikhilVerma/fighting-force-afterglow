//! Shared firearm playback, rays and projectile impact for native actors.
//! PC 00434040 chooses GUNIN; 00434580 fires when GUNIN ends.
use crate::game::{PlayerPosesBeforeUpdate, PlayerSlot};

use crate::character_pose::SimulationPose;
use super::super::{
    camera_heading::CameraHeading,
    character_visual::CharacterAssets,
    content::{CharacterId, EnemyKind, StageBlueprint},
    enemy_combat::CombatDirector,
    enemy_reaction::EnemyReaction,
    hit_reaction::{HitReaction, ReactionClip},
    player_heading::PlayerHeading,
    stage_flow::StageSection,
    world_collision::WorldCollision,
};
use super::{
    held_item_actions::{projectile_animation_slot, PistolRayWorld},
    projectile_map_contact::{apply_projectile_map_hit, ProjectileMapOutcome},
    world_effects::WorldEffects,
    world_items::WorldItems,
    ActorSlot, Body, DevStart, Enemy, EnemyBrain, Fighter, Player,
    PlayerStride, Prop, StageRun,
};
use super::world_items::{PlayerEquipment, EnemyEquipment};
use super::EnemyStartupAction;
use bevy::ecs::system::SystemParam;
#[path="projectile_npc_hit.rs"]
pub(super) mod projectile_npc_hit;
use projectile_npc_hit::{NpcProjectileCallbacks,NpcProjectileSideEffects,NpcProjectileHit,apply_projectile_npc};

#[derive(SystemParam)]
pub struct EnemyShotActors<'w,'s> {
    rules: Res<'w,crate::damage::DamageRules>,
    npcs: Query<'w,'s,(Entity,&'static ActorSlot,&'static Body,&'static mut Fighter,&'static mut EnemyBrain,&'static CharacterId,&'static mut EnemyEquipment,Option<&'static SimulationPose>),(With<Enemy>,Without<Player>)>,
    side_effects:NpcProjectileSideEffects<'w,'s>,
}
use bevy::prelude::*;
use crate::game_audio::SoundCueQueue;
use fighting_force_pc_core::{
    pc_damage::{apply_damage, DamageInput},
    pc_item_projectile::{self, Impact, Projectile},
    pc_item_projectile_impacts::{first_actor_impact, ActorImpactCandidate},
    pc_item_projectile_selectors::ActorHitCandidate,
};

/// The PC hand matrix is built before actor callbacks. Keep that pose separate
/// from an actor's new facing and animation selected while taking a shot.
#[derive(Resource, Default)]
pub(crate) struct FiringOrigins(pub std::collections::HashMap<Entity,[i32;3]>);
pub(crate) fn cache_firing_origins(
    mut origins:ResMut<FiringOrigins>, characters:Res<CharacterAssets>, camera:Res<CameraHeading>,
    actors:Query<(Entity,&Body,&EnemyBrain,&EnemyEquipment,&CharacterId,&SimulationPose),With<Enemy>>,
    items:Res<WorldItems>,
) {
    origins.0.clear();
    for (entity,body,brain,equipment,character,pose) in &actors {
        let right=equipment.right.and_then(|slot|items.slots.get(slot));
        let rocket=right.is_some_and(|item|matches!(item.model_id,0x1fa..=0x1fd));
        let heavy=equipment.left.and_then(|slot|items.slots.get(slot)).is_some_and(|item|item.model_id==0x203);
        if !rocket && !heavy {continue;}
        let joint=if !rocket && brain.source_type==2 {2}else{3};
        match characters.enemy_attack_point_fixed(*character,&pose.clip,pose.frame,joint,body.position,brain.heading_index,camera.pose()) {
            Ok(point)=>{origins.0.insert(entity,point);}
            Err(error)=>error!("enemy cached weapon hand: {error}"),
        }
    }
}

///0042d970 adapts throw slots only when the right-hand item is large and
///the requested heavy animation exists in this actor's own bank.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ItemThrowStyle { Light, Heavy }
impl ItemThrowStyle {
    pub fn for_right_item(model: Option<i32>, heavy_available: bool) -> Self {
        if heavy_available && model.is_some_and(|model| model>0x209) {Self::Heavy} else {Self::Light}
    }
    pub fn windup_slot(self) -> u16 {match self {Self::Light=>0x9f,Self::Heavy=>0xa1}}
    pub fn followup_slot(self) -> u16 {match self {Self::Light=>0xa0,Self::Heavy=>0xa2}}
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WeaponPhase {
    GunIn { frame: usize },
    Shoot { frame: usize },
    ThrowWindup { style: ItemThrowStyle, frame: usize },
    ThrowFollowup { style: ItemThrowStyle, frame: usize },
    Immediate { slot: u16, frame: usize },
}

impl WeaponPhase {
    pub fn has_motion(self,motion:&crate::content::MotionProfile)->bool {
        match self { Self::Immediate{slot,..}=>motion.enemy_weapon_shot(slot).is_some(), _=>true }
    }

    pub fn clip_and_frame(self) -> (&'static str, usize) {
        match self {
            Self::GunIn { frame } => ("GUNIN", frame),
            Self::Shoot { frame } => ("SHOOT1", frame),
            Self::ThrowWindup { style:ItemThrowStyle::Light, frame } => ("THROW2A", frame),
            Self::ThrowWindup { style:ItemThrowStyle::Heavy, frame } => ("THROW3A", frame),
            Self::ThrowFollowup { style:ItemThrowStyle::Light, frame } => ("THROW2B", frame),
            Self::ThrowFollowup { style:ItemThrowStyle::Heavy, frame } => ("THROW3B", frame),
            Self::Immediate { slot:0xc1, frame } => ("SHOOT2",frame),
            Self::Immediate { frame,.. } => ("SHOOT3",frame),
        }
    }
}

/// Synchronous result for the boss controller: its volley counter needs the
/// hit result before deciding whether to repeat or recover on this tick.
pub(crate) struct VulkanFanTrace {
    pub hit: bool,
    pub attempts: Vec<Projectile>,
}
/// 00403740 calls the same 0040de60 ray body as ordinary firearms, with a
/// wider angular retry and an actor-centre origin. The world applies impact
/// callbacks synchronously; this deliberately does not enqueue three shots.
pub(crate) fn trace_vulkan_fan<W: pc_item_projectile::ProjectileWorld>(
    exe: &[u8], actor_position: [i32;3], heading_index: i16, owner: i16, world: &mut W,
) -> Result<VulkanFanTrace,String> {
    let mut attempts = Vec::with_capacity(3);
    let mut error = None;
    let hit = fighting_force_pc_core::pc_vulkan_actions::fire_fan(
        owner,actor_position,heading_index,|shot| {
            let mut projectile = Projectile {model:shot.model,x:shot.position[0],y:shot.position[1],z:shot.position[2],heading:shot.heading as u16,owner:shot.owner};
            match pc_item_projectile::trace_ray(exe,&mut projectile,world) {
                Ok(hit)=>{attempts.push(projectile);hit},
                Err(failure)=>{error=Some(failure);true}, // abort remaining rays
            }
        });
    if let Some(error)=error {return Err(error);}
    Ok(VulkanFanTrace{hit,attempts})
}

#[derive(Clone, Copy, Debug)]
pub enum ShotDelivery {
    Pistol,
    ///0040e1c0 freezes actor-center X/Z, cached hand Y and live heading.
    Heavy {origin:[i32;3],heading:u16},
}

#[derive(Clone, Copy, Debug)]
pub struct ShotRequest {
    pub shooter: Entity,
    pub slot: u8,
    pub model: i32,
    pub delivery: ShotDelivery,
}

#[derive(Resource, Default)]
pub struct PendingShots(pub Vec<ShotRequest>);

/// Consume 00434580's queued shot with the same ray and actor selector used
/// by the player pistol. The model-499..503 damage branch is PC 0040f7f0.
pub fn resolve_enemy_shots(
    mut pending: ResMut<PendingShots>,
    mut run: ResMut<StageRun>,
    stage: Res<StageBlueprint>,
    dev: Res<DevStart>,
    mut collision: ResMut<WorldCollision>,
    characters: Res<CharacterAssets>,
    camera: Res<CameraHeading>,
    pre_players: Res<PlayerPosesBeforeUpdate>,
    mut combat: ResMut<CombatDirector>,
    mut items: ResMut<WorldItems>,
    mut effects: ResMut<WorldEffects>,
    mut sounds: ResMut<SoundCueQueue>,
    mut props: Query<&mut Prop>,
    mut actors: EnemyShotActors,
    mut player: Query<
        (
            Entity,
            &CharacterId,
            &Body,
            &mut Fighter,
            &mut PlayerHeading,
            &mut PlayerStride,
            &mut PlayerEquipment,
            Option<&SimulationPose>,
        ),
        (With<Player>, Without<Enemy>),
    >,
    mut sequence_objects: Option<ResMut<crate::scripted_object_runtime::SequenceObjects>>,
) {
    let requests = std::mem::take(&mut pending.0);
    if requests.is_empty() {
        return;
    }
    let active = match collision.active_shapes(
        run.exit_barrier_open(),
        run.section == StageSection::GateOpened,
        props
            .iter()
            .map(|prop| (prop.collision_order, prop.collision_code)),
    ) {
        Ok(active) => active,
        Err(error) => {
            error!("enemy shot collision state: {error}");
            return;
        }
    };
    for request in requests {
        let Ok((_, shooter_slot, body, fighter, brain, character, _, _)) =
            actors.npcs.get(request.shooter)
        else {
            continue;
        };
        if shooter_slot.0 != request.slot {continue;}
        if matches!(request.delivery,ShotDelivery::Pistol)
            && (fighter.health<=0 || !matches!(brain.weapon_phase,Some(WeaponPhase::Shoot{..}))) {continue;}
        // Heavy requests were issued immediately by the actor callback. A
        // later NPC response must not cancel an already-fired ray.
        let shooter_attack = fighter.stats.attack;
        let shooter_position = body.source_position;
        let shooter_heading = brain.heading_index;
        let (origin,ray_heading)=match request.delivery {
            ShotDelivery::Heavy{origin,heading}=>(origin,heading),
            ShotDelivery::Pistol=> {
                let hand=match characters.enemy_hand_point_fixed(*character,"GUNIN",3,body.position,brain.heading_index,camera.pose()) {
                    Ok(point)=>point,
                    Err(error)=>{error!("enemy slot {} gun hand point: {error}",request.slot);continue;}
                };
                ([shooter_position.x,hand[1],shooter_position.z],shooter_heading<<5)
            }
        };
        let Ok((player_entity,player_character,player_body, mut player_fighter, mut player_heading, mut stride,
            mut equipment, visual)) = player.single_mut()
        else {
            continue;
        };
        let empty = ActorHitCandidate {
            animation_slot: 0x93,
            root_y: 0,
            height: 0,
            x_fixed: 0,
            z_fixed: 0,
            byte_78: -1,
            byte_7a: -1,
            health: 0,
        };
        let mut candidates = [empty; 8];
        let mut impact_candidates = [ActorImpactCandidate {
            kind: -1,
            action: 0x93,
            health: 0,
            x_fixed: 0,
            z_fixed: 0,
            projectile_immunity: 0,
        }; 8];
        let Some(player_kind)=player_character.player_source_kind() else {error!("enemy shot player source identity invalid");continue;};
        let player_clip = stride
            .reaction
            .map_or(0x45, |reaction| reaction.clip.source_slot());
        candidates[0] = ActorHitCandidate {
            animation_slot: player_clip,
            root_y: 0,
            height: 0,
            x_fixed: player_body.source_position.x,
            z_fixed: player_body.source_position.z,
            byte_78: -1,
            byte_7a: -1,
            health: player_fighter.health as i16,
        };
        impact_candidates[0] = ActorImpactCandidate {
            kind: player_kind,
            action: player_clip,
            health: player_fighter.health as i16,
            x_fixed: player_body.source_position.x,
            z_fixed: player_body.source_position.z,
            projectile_immunity: 0,
        };
        for (entity, slot, other_body, other_fighter, other_brain, _, _, _) in &actors.npcs {
            let index = usize::from(slot.0);
            let clip = actors.side_effects.current_action(entity,other_brain);
            candidates[index] = ActorHitCandidate {
                animation_slot: clip,
                root_y: 0,
                height: actors.side_effects.current_height(entity),
                x_fixed: other_body.source_position.x,
                z_fixed: other_body.source_position.z,
                byte_78: -1,
                byte_7a: -1,
                health: other_fighter.health as i16,
            };
            impact_candidates[index] = ActorImpactCandidate {
                kind: other_brain.source_type,
                action: clip,
                health: other_fighter.health as i16,
                x_fixed: other_body.source_position.x,
                z_fixed: other_body.source_position.z,
                projectile_immunity: other_brain.spawn_grace_remaining as i16,
            };
        }
        let projectile = Projectile {
            model: request.model,
            x: origin[0],
            y: origin[1],
            z: origin[2],
            heading: ray_heading,
            owner: i16::from(request.slot),
        };
        let mut ray = PistolRayWorld {
            collision: &collision,
            records: collision.projectile_records(&active),
            candidates,
            impact: None,
            sparks: Vec::new(),
        };
        let traced=match request.delivery {
            ShotDelivery::Pistol=>{
                sounds.projectile_fire(request.model);
                pc_item_projectile::fire_three_rays(collision.executable(),projectile,&mut ray)
            }
            ShotDelivery::Heavy{..}=>{
                sounds.push(0x13,0xa0,0x1c00);
                let mut single=projectile;
                pc_item_projectile::trace_ray(collision.executable(),&mut single,&mut ray).map(|_|vec![single])
            }
        };
        let attempts=match traced {
            Ok(attempts)=>attempts,
            Err(error)=>{error!("enemy slot {} firearm ray: {error}",request.slot);continue;}
        };
        for point in &ray.sparks {effects.projectile_spark(*point);}
        info!("enemy slot {} firearm tick={} model={:#x} delivery={:?} rays={} origin={origin:?} heading={ray_heading}",request.slot,run.ticks+1,request.model,request.delivery,attempts.len());
        let Some(Impact::Actor { actor, x, z }) = ray.impact else {
            if let Some(Impact::Map { record, x, z }) = ray.impact {
                let outcome = apply_projectile_map_hit(
                    &mut collision, &stage, &mut run, &mut items, &mut effects, &mut combat, &mut sounds, &mut props,
                    record, request.model, [x, projectile.y, z], camera.current,
                    sequence_objects.as_deref_mut(),
                );
                match outcome {
                    Ok(ProjectileMapOutcome::Car { mpd_offset, hit, model, health, pickup_slot }) =>
                        info!("enemy slot {} firearm car MPD {mpd_offset:#x}: {hit:?}, model {model:#x}, hp {health}, pickup {pickup_slot:?}", request.slot),
                    Ok(ProjectileMapOutcome::MetalBox { mpd_offset, model, health, impact_slot, pickup_slot }) =>
                        info!("enemy slot {} firearm metal box MPD {mpd_offset:#x}: model {model:#x}, hp {health}, impact {impact_slot:?}, pickup {pickup_slot:?}", request.slot),
                    Ok(ProjectileMapOutcome::Explosive {mpd_offset,model,health,cleared_script_lock}) =>
                        info!("enemy slot {} firearm explosive MPD {mpd_offset:#x}: model {model:#x}, hp {health}, unlocked={cleared_script_lock}",request.slot),
                    Ok(ProjectileMapOutcome::Fixture {mpd_offset,model,health,collision_code}) =>
                        info!("enemy slot {} firearm fixture MPD {mpd_offset:#x}: model {model:#x}, hp {health}, code {collision_code}",request.slot),
                    Ok(ProjectileMapOutcome::CallbackPending { code, mpd_offset }) =>
                        warn!("enemy slot {} firearm map code {code} MPD {mpd_offset:#x} callback pending", request.slot),
                    Ok(ProjectileMapOutcome::SceneRecord{record,scene_slot,collision_code,callback_result}) =>
                        info!("enemy slot {} firearm scene record{record} slot{scene_slot:?} code{collision_code} result{callback_result}",request.slot),
                    Ok(ProjectileMapOutcome::Terrain) =>
                        info!("enemy slot {} firearm hit terrain record {record}", request.slot),
                    Err(error) => error!("enemy slot {} firearm map contact: {error}", request.slot),
                }
            } else {
                info!("enemy slot {} firearm missed at tick {}", request.slot, run.ticks + 1);
            }
            continue;
        };
        for victim_slot in impact_victims(request.model,x,z,impact_candidates) {
        if victim_slot != 0 {
            let entity=actors.npcs.iter().find(|(_,slot,..)|usize::from(slot.0)==victim_slot)
                .map(|(entity,..)|entity);
            if let Some(entity)=entity {
                let (_,slot,body,mut fighter,mut brain,character,mut equipment,visual)=actors.npcs.get_mut(entity).expect("impact candidate still exists");
                let hit=NpcProjectileHit{owner:request.shooter,owner_slot:ActorSlot(request.slot),victim:entity,victim_slot:*slot,
                    model:request.model,heading:attempts.last().map_or(projectile.heading,|p|p.heading),position:[x,projectile.y,z],tick:run.ticks+1};
                let damage=match projectile_damage(collision.executable(),request.model,request.slot,victim_slot as u8) {
                    Ok(amount)=>amount.unwrap_or(0),
                    Err(error)=>{error!("enemy projectile damage: {error}");continue;}
                };
                if let Err(error)=apply_projectile_npc(hit,damage,Some(shooter_attack),&mut fighter,body,&mut brain,*character,&mut equipment,None,visual,
                    &characters,&camera,&mut items,&mut effects,&mut combat,&mut sounds,&mut actors.side_effects,collision.executable(),actors.rules.difficulty()) {
                    error!("enemy slot {} firearm NPC {victim_slot}: {error}",request.slot);
                }
            }
            continue;
        }
        if dev.god_mode {
            continue;
        }
        let player_hands=||->Result<[[i32;3];2],String>{
            if let Some(points)=actors.side_effects.retained_hands(player_entity,ActorSlot(0),&characters,player_body.source_position,pre_players.get(PlayerSlot::FIRST).heading,camera.pose())?{return Ok(points)}
            let pose=visual.ok_or("player projectile release lacks its cached pose")?;
            characters.enemy_held_release_points(*player_character,&pose.clip,pose.frame,
                pre_players.get(PlayerSlot::FIRST).position,pre_players.get(PlayerSlot::FIRST).heading,camera.pose())
        };
        let damage=match projectile_damage(collision.executable(),request.model,request.slot,0) {
            Ok(amount)=>amount,
            Err(error)=>{error!("enemy firearm player damage: {error}");continue;}
        };
        if equipment.has_special_hand(&items) {
            let points=player_hands();
            match points.and_then(|[right,left]|equipment.release_special_hands(&mut items,right,left).map_err(|_|"player special-hand release failed".to_string())) {
                Ok(())=>{},Err(error)=>error!("enemy firearm: {error}"),
            }
        }
        if let Some(base_damage)=damage {
            let result=apply_damage(DamageInput{
                attacker_index:i32::from(request.slot),victim_index:0,base_damage,
                difficulty: actors.rules.difficulty().source_level(),game_mode:1,game_flags:0,attacker_attack_stat:Some(shooter_attack),
                victim_defense_stat:Some(player_fighter.stats.defense),victim_health:player_fighter.health as i16,
                victim_hit_total:player_fighter.hit_total,
            });
            player_fighter.health=i32::from(result.health);player_fighter.hit_total=result.hit_total;
            player_fighter.last_damage_from=Some(request.slot);
        }
        if !firearm_model(request.model) {
            match fighting_force_pc_core::pc_collision_math::angle_and_distance(collision.executable(),x>>16,z>>16,
                player_body.source_position.x>>16,player_body.source_position.z>>16) {
                Ok(angle)=>player_heading.index=angle.angle_index as u16^0x400,
                Err(error)=>{error!("generic projectile impact heading: {error}");continue;}
            }
            let points=player_hands();
            match points.and_then(|[right,left]|equipment.release_hands(&mut items,right,left).map_err(|_|"player generic hand release failed".to_string())) {
                Ok(())=>{},Err(error)=>error!("generic projectile: {error}"),
            }
            player_fighter.attack=None;stride.moving=false;stride.turn_frame=None;
            equipment.interrupt_pickup_and_use();
            stride.reaction=Some(HitReaction{clip:ReactionClip::FallRear,owner_slot:Some(request.slot),frame:1,entered_tick:run.ticks});
            info!("enemy slot {} model {:#x} knocked down player: hp={} damage_call={damage:?}",request.slot,request.model,player_fighter.health);
            continue;
        }
        // 0040f7f0 applies damage before its early return for an actor
        // already playing the heavy projectile reaction.
        if player_clip == 0xfb {
            continue;
        }
        let hit_heading = attempts.last().map_or(projectile.heading, |p| p.heading);
        player_heading.index = ((hit_heading ^ 0x801f) >> 5) & 0x7ff;
        let position = [x, projectile.y, z];
        let impact_slot = match items.spawn_impact_flash(0x361, position, camera.current) {
            Ok(slot) => slot,
            Err(error) => {
                error!("enemy slot {} firearm impact flash: {error}", request.slot);
                continue;
            }
        };
        let (particles, sound) = match effects.pistol_actor_hit(player_kind, position, hit_heading, &mut combat) {
            Ok(outcome) => outcome,
            Err(error) => {
                error!("enemy slot {} firearm actor effects: {error}", request.slot);
                continue;
            }
        };
        sounds.push(sound.id as i32, sound.volume as i32, sound.pitch as i32);
        player_fighter.hit_total = if request.model==0x1f8 {0x7f}else{player_fighter.hit_total.wrapping_add(0x20)};
        let reaction = if player_fighter.health <= 0 || player_fighter.hit_total >= 0x31 {
            ReactionClip::ShotDead
        } else if combat.shared_random_word() & 1 == 0 {
            ReactionClip::ShotOne
        } else {
            ReactionClip::ShotTwo
        };
        if reaction == ReactionClip::ShotDead
            && (equipment.right.is_some() || equipment.left.is_some())
        {
            let points = player_hands();
            match points.and_then(|[right, left]| equipment.release_hands(&mut items, right, left)) {
                Ok(()) => info!(
                    "Hawk released hand items on projectile heavy hit at tick {}",
                    run.ticks + 1
                ),
                Err(error) => error!("Hawk projectile heavy-hit item release: {error}"),
            }
        }
        player_fighter.attack = None;
        stride.moving = false;
        stride.turn_frame = None;
        equipment.interrupt_pickup_and_use();
        stride.reaction = Some(HitReaction {
            clip: reaction,
            owner_slot: Some(request.slot),
            frame: 1,
            entered_tick: run.ticks,
        });
        info!(
            "enemy slot {} firearm hit Hawk at tick {}: hp={} reaction={} flash={impact_slot:?} particles={particles}",
            request.slot,
            run.ticks + 1,
            player_fighter.health,
            reaction.name()
        );
        }
    }
    actors.side_effects.flush();
}

///Developer setup only. The queued request and all collision/damage/effects
///still pass through the ordinary enemy firearm resolver.
#[derive(Resource,Default)]
struct DeveloperPistolLane {
    seeded:bool,
    observed:bool,
    before:Option<(i32,i32,i32)>,
}

pub fn install_developer_pistol_lane(app:&mut App) {
    app.init_resource::<DeveloperPistolLane>().add_systems(FixedUpdate,(
        seed_developer_pistol_lane.after(super::direct_enemies).before(resolve_enemy_shots),
        observe_developer_pistol_lane.after(resolve_enemy_shots).before(super::decay_actor_hit_totals),
    ).run_if(in_state(super::GamePhase::Playing)));
}

fn seed_developer_pistol_lane(
    mut commands:Commands,run:Res<StageRun>,art:Res<CharacterAssets>,camera:Res<CameraHeading>,
    mut fixture:ResMut<DeveloperPistolLane>,mut pending:ResMut<PendingShots>,mut items:ResMut<WorldItems>,
    mut pair:ResMut<super::enemy_grab::EnemyGrab>,
    mut player:Query<(&mut Body,&mut Fighter,&mut PlayerStride),(With<Player>,Without<Enemy>)>,
    mut enemies:Query<(Entity,&ActorSlot,&CharacterId,&mut Body,&mut Fighter,&mut EnemyBrain,&mut EnemyEquipment),(With<Enemy>,Without<Player>)>,
) {
    if fixture.seeded || !run.started || run.ticks<8 {return;}
    let mut entities=[None,None];
    for (entity,slot,_,_,fighter,_,_) in &enemies {
        if fighter.health>0 && (2..=3).contains(&slot.0) {entities[usize::from(slot.0-2)]=Some(entity);}
    }
    let [Some(shooter),Some(victim)]=entities else {return;};
    let Ok((mut player_body,mut player_fighter,mut stride))=player.single_mut() else {return;};
    let center=player_body.position;
    let shooter_position=center+Vec2::new(0.0,1.5);
    //Validate the real selected actor's GUNIN bank before mutating fixture state.
    let character=*enemies.get(shooter).unwrap().2;
    if let Err(error)=art.enemy_hand_point_fixed(character,"GUNIN",3,shooter_position,0,camera.pose()) {
        error!("enemy pistol lane fixture cannot pose actual slot2 {character:?}: {error}");
        fixture.seeded=true;return;
    }
    let Some(gun)=items.spawn_actor_held_item(499,6,crate::world_collision::FixedPoint::from_world(shooter_position)) else {
        error!("enemy pistol lane fixture has no free held-item slot");fixture.seeded=true;return;
    };
    *pair=super::enemy_grab::EnemyGrab::default();
    player_fighter.attack=None;stride.reaction=None;stride.jump=None;
    player_body.velocity=Vec2::ZERO;
    player_body.source_position=crate::world_collision::FixedPoint::from_world(center);
    let mut health=[0;2];
    for (index,entity) in [shooter,victim].into_iter().enumerate() {
        let (_,slot,_,mut body,mut fighter,mut brain,mut equipment)=enemies.get_mut(entity).unwrap();
        body.position=center+Vec2::new(0.0,if index==0 {1.5}else{0.75});
        body.source_position=crate::world_collision::FixedPoint::from_world(body.position);
        body.velocity=Vec2::ZERO;
        fighter.attack=None;fighter.hit_total=0;
        fighter.facing=crate::enemy_steering::facing(0);
        brain.heading_index=0;brain.spawn_grace_remaining=0;
        brain.birth_frame=None;brain.pickup=None;brain.attack_completion=None;
        brain.weapon_phase=if index==0 {Some(WeaponPhase::Shoot{frame:1})}else{None};
        brain.motion=crate::enemy_navigation::EnemyMotion::Stand;brain.motion_frame=1;
        if index==0 {equipment.right=Some(gun);equipment.left=None;}
        commands.entity(entity).remove::<(EnemyReaction,EnemyStartupAction)>();
        health[index]=fighter.health;
        info!("enemy pistol lane actor slot={} type={} position={:?} heading=0 hp={}",slot.0,brain.source_type,body.source_position,fighter.health);
    }
    pending.0.push(ShotRequest{shooter,slot:2,model:499,delivery:ShotDelivery::Pistol});
    fixture.before=Some((health[0],health[1],player_fighter.health));
    fixture.seeded=true;
    info!("enemy pistol lane seeded tick={} shooter2 victim3 player0; ordinary499 request queued; player_hp={}",run.ticks,player_fighter.health);
}

fn observe_developer_pistol_lane(
    run:Res<StageRun>,mut fixture:ResMut<DeveloperPistolLane>,
    actors:Query<(&ActorSlot,&Fighter,Option<&EnemyReaction>)>,
) {
    if fixture.observed {return;}
    let Some((shooter_before,victim_before,player_before))=fixture.before else {return;};
    let find=|slot|actors.iter().find(|(s,_,_)|s.0==slot).map(|(_,f,r)|(f.health,r.map(|r|r.clip.source_slot()),f.last_damage_from));
    let (Some(shooter),Some(victim),Some(player))=(find(2),find(3),find(0)) else {return;};
    let passed=shooter.0==shooter_before && victim.0<victim_before && player.0==player_before && victim.2==Some(2);
    info!("enemy pistol lane result tick={} passed={} shooter={shooter:?} victim={victim:?} player={player:?} before=({shooter_before},{victim_before},{player_before})",run.ticks,passed);
    if !passed {error!("enemy pistol lane failed: ordinary resolver did not isolate NPC victim3");}
    fixture.observed=true;
}

#[path="enemy_empty_weapon_fixture.rs"]
mod empty_weapon_fixture;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DeveloperWeapon { #[default] EmptyLeft, Pistol, Rocket, Heavy, ComboBox, ComboBat }
pub fn install_developer_weapon_fixture(app: &mut App, kind: DeveloperWeapon) {
    empty_weapon_fixture::install(app, kind);
}

pub(super) fn projectile_damage(exe:&[u8],model:i32,owner:u8,victim:u8)->Result<Option<i32>,String> {
    use fighting_force_pc_core::pc_item_projectile_impacts::{actor_damage_command,DamageCommand};
    match actor_damage_command(model,i16::from(owner),usize::from(victim)) {
        DamageCommand::Fixed{amount,..}=>Ok(Some(amount)),
        DamageCommand::Model{..} if matches!(model,0x23c|0x23e|0x25c|0x198|0x2b7|0x2c4..=0x2c6)
            || ((0x1dc..=0x233).contains(&model)&&owner<=8&&victim<=8)=>
            fighting_force_pc_core::pc_held_item_actor_contact::base_damage(exe,model).map(Some),
        _=>Ok(None),
    }
}

fn firearm_model(model:i32)->bool {(499..=505).contains(&model)||model==0x203}
fn impact_victims(model:i32,x:i32,z:i32,mut candidates:[ActorImpactCandidate;8])->Vec<usize> {
    let mut victims=Vec::new();
    while let Some(victim)=first_actor_impact(x,z,&candidates) {
        victims.push(victim);
        if firearm_model(model){break;}
        candidates[victim].health=0;
    }
    victims
}


#[path="enemy_pickup_fixture.rs"]
mod pickup_fixture;
pub fn install_developer_pickup_fixture(app:&mut App) {pickup_fixture::install(app);}




