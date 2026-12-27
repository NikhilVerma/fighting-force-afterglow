//! One actor's primary firearm request, immediate ray trace and live impact.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct FirearmIdentity { entity: Entity, actor: ActorSlot, owner: PlayerSlot, character: CharacterId }
impl FirearmIdentity {
    pub(crate) fn new(entity: Entity, actor: ActorSlot, character: CharacterId) -> Result<Self, &'static str> {
        let owner = PlayerSlot::new(actor.0)?;
        Ok(Self {entity, actor, owner, character})
    }
    pub(crate) fn owner(self) -> PlayerSlot { self.owner }
}

pub(crate) struct FirearmActor<'a> {
    pub fighter: &'a Fighter,
    pub body: &'a Body,
    pub heading: &'a PlayerHeading,
    pub equipment: &'a mut PlayerEquipment,
    pub visual: Option<&'a SimulationPose>,
    pub prior: &'a PlayerPoseBeforeUpdate,
}

type FirearmEnemies<'w, 's> = Query<'w, 's, (
    Entity, &'static mut Fighter, &'static Body, &'static mut EnemyBrain,
    &'static ActorSlot, &'static CharacterId, &'static mut EnemyEquipment,
    Option<&'static SimulationPose>,
), (With<Enemy>, Without<Player>)>;

///Borrowed live services, never a Resource or copied world/aim state.
pub(crate) struct FirearmServices<'a, 'nw, 'ns, 'sw, 'ss, 'ew, 'es, 'pw, 'ps> {
    pub side_effects: &'a mut super::super::enemy_fire::projectile_npc_hit::NpcProjectileSideEffects<'nw, 'ns>,
    pub run: &'a mut StageRun,
    pub stage: &'a StageBlueprint,
    pub camera: &'a CameraHeading,
    pub collision: &'a mut WorldCollision,
    pub characters: &'a CharacterAssets,
    pub frame_geometry: Option<&'a ActorFrameGeometry>,
    pub combat: &'a mut CombatDirector,
    pub items: &'a mut WorldItems,
    pub effects: &'a mut WorldEffects,
    pub sounds: &'a mut SoundCueQueue,
    pub enemies: &'a mut FirearmEnemies<'ew, 'es>,
    pub props: &'a mut Query<'pw, 'ps, &'static mut Prop>,
    pub target_hud: &'a mut crate::game::TargetSelection,
    pub selector: &'a mut PlayerFirearmSelector<'sw, 'ss>,
    pub player_candidates: &'a [crate::game::player_projectile_receiver::Candidate],
    pub player_pairs: &'a PlayerGrapple,
}

///The selected actor's pending request is consumed before tracing. NPC/map
///callbacks mutate the supplied shared owners at the original callback point.
pub(crate) fn fire_for_actor(
    identity: FirearmIdentity,
    actor: FirearmActor<'_>,
    services: FirearmServices<'_, '_, '_, '_, '_, '_, '_, '_, '_>,
)->Result<Option<crate::game::player_projectile_receiver::OwnedHit>,String> {
    let FirearmActor {fighter: player_fighter, body: player_body, heading,
        mut equipment, visual, prior} = actor;
    let FirearmServices {mut side_effects, mut run, stage, camera, mut collision,
        characters, frame_geometry, mut combat, mut items, mut effects,
        mut sounds, mut enemies, mut props, target_hud, mut selector,player_candidates,player_pairs} = services;
    let character = &identity.character;
    let Some(mut action) = equipment.held_action else {
        return Ok(None);
    };
    if !action.shot_pending {
        return Ok(None);
    }
    let item_slot = equipment.right.or(equipment.left);
    let Some(item) = item_slot.and_then(|slot| items.slots.get(slot)) else {
        return Ok(None);
    };
    let Some(spec) = ShotSpec::for_action(action.clip, item.model_id, *character) else {
        return Ok(None);
    };
    action.shot_pending = false;
    equipment.held_action = Some(action);
    let active = match collision.active_shapes(
        run.exit_barrier_open(),
        run.section == StageSection::GateOpened,
        props
            .iter()
            .map(|prop| (prop.collision_order, prop.collision_code)),
    ) {
        Ok(active) => active,
        Err(error) => {
            return Err(format!("pistol collision state: {error}"));
        }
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
    for player in player_candidates {
        candidates[usize::from(player.actor.0)]=player.ray;
        impact_candidates[usize::from(player.actor.0)]=player.impact;
    }
    for (entity, fighter, body, brain, slot, character, _, pose) in enemies.iter() {
        let index = usize::from(slot.0);
        if index >= candidates.len() { continue; }
        let clip = side_effects.current_action(entity,brain);
        let root=side_effects.selector_root(entity,brain,*character,pose,&characters).map_err(|error|format!("firearm actor{} selector: {error}",slot.0))?;
        let(held_by,holding)=side_effects.selector_links(*slot,player_pairs);
        candidates[index] = ActorHitCandidate {
            animation_slot: clip,
            root_y: root,
            height: side_effects.current_height(entity),
            x_fixed: body.source_position.x,
            z_fixed: body.source_position.z,
            byte_78: held_by,
            byte_7a: holding,
            health: fighter.health as i16,
        };
        impact_candidates[index] = ActorImpactCandidate {
            kind: brain.source_type,
            action: clip,
            health: fighter.health as i16,
            x_fixed: body.source_position.x,
            z_fixed: body.source_position.z,
            projectile_immunity: brain.spawn_grace_remaining as i16,
        };
    }
    //437800 admits the real type51 allocation;40F7F0 independently excludes
    //it. A bike can stop a ray without becoming a fabricated Fighter victim.
    for(slot,body,playback,elevation,integrity)in &selector.bikes{
        if !(2..8).contains(&slot.0)||playback.source_identity().0!=51{return Err("firearm bike selector identity mismatch".into())}
        let(held_by,holding)=side_effects.selector_links(*slot,player_pairs);
        candidates[usize::from(slot.0)]=ActorHitCandidate{animation_slot:playback.action(),root_y:playback.roots()[0],
            height:elevation.source_fixed(),x_fixed:body.source_position.x,z_fixed:body.source_position.z,
            byte_78:held_by,byte_7a:holding,health:integrity.current_integrity()};
    }
    let mut ray = PistolRayWorld {
        collision: &collision,
        records: collision.projectile_records(&active),
        candidates,
        impact: None,
        sparks: Vec::new(),
    };
    let joint = match pre_input_geometry(frame_geometry, identity.entity, identity.actor, *character, visual, prior)
        .and_then(|geometry| geometry.joint(&characters, spec.joint, camera.pose())) {
        Ok(joint) => joint,
        Err(error) => {
            return Err(format!("{} muzzle joint: {error}",spec.clip));
        }
    };
    let projectile = Projectile {
        model: spec.model,
        x: player_body.source_position.x,
        y: joint[1],
        z: player_body.source_position.z,
        heading: heading.index.wrapping_shl(5),
        owner: i16::from(identity.actor.0),
    };
    info!(
        "player firearm tick {} clip={} item_slot={item_slot:?} model={:#x} uses={} origin={:?} heading={} rays={}",
        run.ticks + 1, spec.clip, spec.model, item.use_count,
        [projectile.x, projectile.y, projectile.z], projectile.heading,
        match spec.rays { ShotRays::One => 1, ShotRays::Three => 3 },
    );
    if spec.model == 0x203 {
        sounds.push(0x13, 0xa0, 0x1c00);
    } else {
        sounds.projectile_fire(spec.model);
    }
    let attempts = match spec.rays {
        ShotRays::Three => pc_item_projectile::fire_three_rays(
            collision.executable(), projectile, &mut ray,
        ),
        ShotRays::One => {
            let mut single = projectile;
            pc_item_projectile::trace_ray(collision.executable(), &mut single, &mut ray)
                .map(|_| vec![single])
        }
    };
    let attempts = match attempts {
        Ok(attempts) => attempts,
        Err(error) => {
            return Err(format!("{} ray: {error}",spec.clip));
        }
    };
    for point in &ray.sparks {
        effects.projectile_spark(*point);
    }
    let mut player_hit=None;
    match ray.impact {
        Some(Impact::Actor { x, z, .. }) => {
            // 0040f7f0 rescans the eight actor slots with a different gate
            // than 00437800's ray selector.
            let Some(victim_slot) = first_actor_impact(x, z, &impact_candidates) else {
                return Ok(None);
            };
            if victim_slot<2 {
                player_hit=Some(crate::game::player_projectile_receiver::OwnedHit{
                    owner:identity.actor,owner_stats:player_fighter.stats,victim:ActorSlot(victim_slot as u8),
                    projectile:Projectile{heading:attempts.last().map_or(projectile.heading,|p|p.heading),..projectile},
                    point:[x,projectile.y,z],tick:run.ticks+1});
            }else{
            let victim_slot = victim_slot as i32;
            let Some((entity, mut fighter, victim_body, mut brain, slot,
                character, mut victim_equipment, visual)) = enemies
                .iter_mut()
                .find(|(_, _, _, _, slot, _, _, _)| i32::from(slot.0) == victim_slot)
            else {
                return Ok(None);
            };
            use super::super::enemy_fire::projectile_npc_hit::{NpcProjectileHit,apply_projectile_npc};
            let hit=NpcProjectileHit{owner:identity.entity,owner_slot:identity.actor,victim:entity,victim_slot:*slot,
                model:spec.model,heading:attempts.last().map_or(projectile.heading,|p|p.heading),
                position:[x,projectile.y,z],tick:run.ticks};
            //00438de0 selects the player's HUD victim independently of the
            //shared impact adapter's damage/effects/mounted continuation.
            target_hud.show(*slot);
            match apply_projectile_npc(hit,spec.damage,Some(player_fighter.stats.attack),&mut fighter,victim_body,
                &mut brain,*character,&mut victim_equipment,None,visual,&characters,&camera,&mut items,
                &mut effects,&mut combat,&mut sounds,side_effects,collision.executable(),selector.rules.difficulty()) {
                Ok(outcome)=>info!("{} hit actor{} tick={} hp={} total={} reaction={:?} flash={:?} particles={}",
                    spec.clip,slot.0,run.ticks+1,outcome.health,outcome.hit_total,outcome.reaction,outcome.flash,outcome.particles),
                Err(error)=>return Err(format!("{} actor projectile impact: {error}",spec.clip)),
            }
            }
        }
        Some(Impact::Map { record, x, z }) => {
            let code = ray.records.get(record as usize).map_or(0, |row| row.gate);
            info!(
                "{} hit map record {record} code {code} at tick {}",
                spec.clip,
                run.ticks + 1
            );
            match apply_projectile_map_hit(
                &mut collision, &stage, &mut run, &mut items, &mut effects, &mut combat, &mut sounds, &mut props,
                record, projectile.model, [x, projectile.y, z], camera.current,
                selector.sequence.as_deref_mut(),
            ) {
                Ok(ProjectileMapOutcome::Car { mpd_offset, hit, model, health, pickup_slot }) => {
                    info!("{} car contact at MPD {mpd_offset:#x}: {hit:?}, model {model:#x}, hp {health}, pickup {pickup_slot:?}", spec.clip);
                }
                Ok(ProjectileMapOutcome::MetalBox { mpd_offset, model, health, impact_slot, pickup_slot }) => {
                    info!("{} metal box MPD {mpd_offset:#x}: model {model:#x}, hp {health}, impact {impact_slot:?}, pickup {pickup_slot:?}", spec.clip);
                }
                Ok(ProjectileMapOutcome::Explosive {mpd_offset,model,health,cleared_script_lock}) => {
                    info!("{} explosive MPD {mpd_offset:#x}: model {model:#x}, hp {health}, unlocked={cleared_script_lock}",spec.clip);
                }
                Ok(ProjectileMapOutcome::Fixture {mpd_offset,model,health,collision_code}) => {
                    info!("{} fixture MPD {mpd_offset:#x}: model {model:#x}, hp {health}, code {collision_code}",spec.clip);
                }
                Ok(ProjectileMapOutcome::CallbackPending { code, .. }) => {
                    warn!("pistol map code {code} response is not connected to Bevy yet");
                }
                Ok(ProjectileMapOutcome::SceneRecord{record,scene_slot,collision_code,callback_result}) => {
                    info!("player firearm scene record{record} slot{scene_slot:?} code{collision_code} result{callback_result}");
                }
                Ok(ProjectileMapOutcome::Terrain) => {}
                Err(error) => error!("{} map contact: {error}", spec.clip),
            }
        }
        _ => info!("{} missed at tick {}", spec.clip, run.ticks + 1),
    }
    side_effects.flush();
    Ok(player_hit)
}
