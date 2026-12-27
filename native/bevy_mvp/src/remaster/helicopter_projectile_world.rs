//! Immediate437800/40F7F0 environmental gunshot services.
//! Native repair: undefined stack Y/heading become ground0/computed shot yaw;
//! owner-1 is typed unowned and never indexes an actor before the allocation.
use super::*;
use crate::hit_reaction::ReactionClip;
use fighting_force_pc_core::{
    pc_item_projectile_impacts::{ActorImpactCandidate, first_actor_impact},
    pc_item_projectile_selectors::{ActorHitCandidate, select_actor},
    pc_stage21_streaming_helicopter::ShotData,
};
fn entity(world: &World, slot: u8) -> Result<Option<Entity>, String> {
    super::actor_presence::slot(world,slot)
}
fn kind(world: &World, e: Entity) -> Result<i16, String> {
    super::actor_presence::entity(world,e)?.map(|a|a.kind).ok_or("helicopter selected inactive source actor".into())
}
fn health(world: &World, e: Entity) -> Result<i16, String> {
    if let Some(f) = world.get::<Fighter>(e) {
        return i16::try_from(f.health).map_err(|_| "heli health exceeds source short".into());
    }
    world
        .get::<bike_integrity::BikeIntegrity>(e)
        .map(|b| b.current_integrity())
        .ok_or("heli selector actor vitality missing".into())
}
fn action(world: &World, e: Entity) -> Result<i32, String> {
    if let Some(v) = world.get::<VehicleBrain>(e) {
        return Ok(v.motion.source_action_clock().0);
    }
    bike_actor_contact::raw_action(world, e)
}
fn links(world: &World, slot: ActorSlot) -> Result<player_grapple::ActorPairLinks, String> {
    let a = world.resource::<PlayerGrapple>().links(slot);
    let b = world.resource::<enemy_grab::EnemyGrab>().links(slot);
    if a.is_linked() && b.is_linked() && a != b {
        return Err("heli actor has conflicting directed pair owners".into());
    }
    Ok(if a.is_linked() { a } else { b })
}
/// Read the current action owner's root, not a presentation pose left from
/// before this tick's controller. Null actions retain their decoded pose via
/// the shared projection boundary; dedicated playback exposes its live root.
fn selector_root(world: &World, entity: Entity) -> Result<i32, String> {
    if let Some(playback) = world.get::<ScriptedActorPlayback>(entity) {
        return Ok(playback.roots()[0]);
    }
    if let Some(playback) = world.get::<crate::source_action_playback::SourceActionPlayback>(entity)
    {
        return Ok(playback.roots()[0]);
    }
    if world.get::<VehicleBrain>(entity).is_some() {
        return Ok(0);
    }
    let brain = world.get::<EnemyBrain>(entity);
    // The nonanimated type17 allocation has no decoded action root.
    if brain.is_some_and(|brain| brain.source_type == 17) {
        return Ok(0);
    }
    let slot = *world
        .get::<ActorSlot>(entity)
        .ok_or("heli root actor slot missing")?;
    let character = *world
        .get::<CharacterId>(entity)
        .ok_or("heli root character missing")?;
    let fighter = world
        .get::<Fighter>(entity)
        .ok_or("heli root Fighter missing")?;
    let body = world.get::<Body>(entity).ok_or("heli root Body missing")?;
    let pending = world.get::<npc_action_state::PendingNpcReaction>(entity);
    let startup = world
        .get::<EnemyStartupAction>(entity)
        .filter(|_| !pending.is_some_and(|pending| pending.startup_cleared));
    let reaction = npc_action_state::current_reaction(world.get::<EnemyReaction>(entity), pending);
    let art = world.resource::<CharacterAssets>();
    let motion = crate::character_pose::motion_for_pose_actor(
        world.resource::<MotionProfile>(),
        world.get_resource::<crate::player_motion::SecondaryPlayerMotion>(),
        world.get_resource::<StageBlueprint>().map(|stage| &stage.stage_id),
        world.get::<Player>(entity).is_some(),
        slot,
        character,
    ).map_err(|error| format!("heli selector pose motion: {error:?}"))?;
    let projected = crate::character_pose::select_simulation_pose(
        art,
        motion,
        world.resource::<StageRun>(),
        world.resource::<WorldItems>(),
        world.resource::<PlayerGrapple>(),
        slot,
        character,
        fighter,
        body,
        world.get::<PlayerStride>(entity),
        world.get::<PlayerEquipment>(entity),
        brain,
        startup,
        reaction,
        world.get::<crate::enemy_life::EnemyDeath>(entity),
        world.get::<crate::stage13_drop::Stage13Drop>(entity),
        world.get::<MountedRider>(entity),
        world.get::<SimulationPose>(entity),
    );
    missile_runtime::pose_root_y(art, character, &projected)
}

///Source437800 does not exclude type51; its real integrity and one clock apply.
pub(crate) fn query(world: &mut World, shot: ShotData) -> Result<i32, String> {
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
    let mut rows = [empty; 8];
    for slot in 0..8 {
        let Some(e) = super::actor_presence::raw_slot(world,slot)? else {
            continue;
        };
        let raw = action(world, e)?;
        if fighting_force_pc_core::pc_item_projectile_selectors::excluded_animation(raw) {
            continue;
        }
        let hp = health(world, e)?;
        if hp <= 0 {
            continue;
        }
        let body = world.get::<Body>(e).ok_or("heli selector Body missing")?;
        let pair = links(world, ActorSlot(slot))?;
        let root = selector_root(world, e)?;
        let elevation = world
            .get::<crate::actor_elevation::ActorElevation>(e)
            .ok_or("heli selector canonical elevation missing")?
            .source_fixed();
        rows[slot as usize] = ActorHitCandidate {
            animation_slot: raw,
            root_y: root,
            height: elevation,
            x_fixed: body.source_position.x,
            z_fixed: body.source_position.z,
            byte_78: pair.held_by.map_or(-1, |s| s.0 as i8),
            byte_7a: pair.holding.map_or(-1, |s| s.0 as i8),
            health: hp,
        };
    }
    Ok(select_actor(shot.point[0], shot.point[1], Some(-1), &rows))
}
fn release(world: &mut World, e: Entity, special: bool) -> Result<(), String> {
    let occupied = {
        let items = world.resource::<WorldItems>();
        world.get::<PlayerEquipment>(e).is_some_and(|x| {
            if special {
                x.has_special_hand(items)
            } else {
                x.right.is_some() || x.left.is_some()
            }
        }) || world.get::<EnemyEquipment>(e).is_some_and(|x| {
            if special {
                x.has_special_hand(items)
            } else {
                x.right.is_some() || x.left.is_some()
            }
        })
    };
    if !occupied {
        return Ok(());
    }
    let slot = *world
        .get::<ActorSlot>(e)
        .ok_or("heli held actor slot missing")?;
    let points = {
        let cache = world.resource::<cached_actor_geometry::ActorFrameGeometry>();
        let view = cache.view(e, slot);
        let art = world.resource::<CharacterAssets>();
        let camera = world.resource::<CameraHeading>().pose();
        [view.joint(art, 3, camera)?, view.joint(art, 2, camera)?]
    };
    world.resource_scope(|world, mut items: Mut<WorldItems>| {
        if let Some(mut eq) = world.get_mut::<PlayerEquipment>(e) {
            if special {
                eq.release_special_hands(&mut items, points[0], points[1])
            } else {
                eq.release_hands(&mut items, points[0], points[1])
            }
        } else if let Some(mut eq) = world.get_mut::<EnemyEquipment>(e) {
            if special {
                eq.release_special_hands(&mut items, points[0], points[1])
            } else {
                eq.release_hands(&mut items, points[0], points[1])
            }
        } else {
            Err("heli held actor equipment owner missing".into())
        }
    })
}
fn select(world: &mut World, e: Entity, raw: u16, tick: u64) -> Result<(), String> {
    if !super::actor_presence::active(world,e)?{return Ok(())}
    if world.get::<Player>(e).is_none() {
        incoming_npc_action::select(
            world,
            e,
            raw,
            incoming_npc_action::Attribution::Unattributed,
            tick,
        )?;
        return Ok(());
    }
    let action = action(world, e)?;
    world.resource_scope(|world, art: Mut<CharacterAssets>| {
        let mut q = world.query::<(
            &mut Fighter,
            &mut PlayerStride,
            &mut PlayerEquipment,
            &mut ActorContactHistory,
            &CharacterId,
        )>();
        let (mut fighter, mut stride, mut eq, mut contacts, character) = q
            .get_mut(world, e)
            .map_err(|_| "heli player selection owners absent")?;
        if !vulkan_outgoing::player_selection_accepted_for(action, &stride, &art, *character)? {
            return Ok(());
        }
        let clip = match raw {
            0xf9 => ReactionClip::ShotOne,
            0xfa => ReactionClip::ShotTwo,
            0xfb => ReactionClip::ShotDead,
            _ => return Err("heli invalid player firearm reaction".into()),
        };
        fighter.attack = None;
        stride.moving = false;
        stride.turn_frame = None;
        stride.jump = None;
        eq.held_action = None;
        eq.animation = None;
        eq.pending = None;
        contacts.clear();
        stride.reaction = Some(HitReaction {
            clip,
            owner_slot: None,
            frame: 1,
            entered_tick: tick,
        });
        Ok(())
    })
}
fn mounted_tail(world: &mut World, e: Entity) -> Result<(), String> {
    let Some(mounted) = world.get::<MountedRider>(e).copied() else {
        return Ok(());
    };
    world
        .get_mut::<BikeActor>(mounted.bike)
        .ok_or("heli mounted rider bike owner absent")?
        .motion
        .unlink();
    world.entity_mut(e).remove::<MountedRider>();
    world.resource_scope(|world, art: Mut<CharacterAssets>| {
        let mut q = world.query::<(&mut ScriptedActorPlayback, &mut ActorContactHistory)>();
        let (mut p, mut h) = q
            .get_mut(world, e)
            .map_err(|_| "heli mounted rider single clock absent")?;
        p.select_source_action(&art, &mut h, 0x119)?;
        Ok(())
    })
}
///Independent40F7F0 victim scan; never trust the earlier selector's victim.
pub(crate) fn hit(world: &mut World, shot: ShotData) -> Result<(), String> {
    let empty = ActorImpactCandidate {
        kind: -1,
        action: 0,
        health: 0,
        x_fixed: 0,
        z_fixed: 0,
        projectile_immunity: 0,
    };
    let mut rows = [empty; 8];
    for slot in 0..8 {
        let Some(e) = entity(world, slot)? else {
            continue;
        };
        let k = kind(world, e)?;
        if matches!(k, -1 | 17 | 51) {
            continue;
        }
        let hp = health(world, e)?;
        if hp <= 0 {
            continue;
        }
        let raw = action(world, e)?;
        let body = world.get::<Body>(e).ok_or("heli impact Body missing")?;
        rows[slot as usize] = ActorImpactCandidate {
            kind: k,
            action: raw,
            health: hp,
            x_fixed: body.source_position.x,
            z_fixed: body.source_position.z,
            projectile_immunity: world
                .get::<EnemyBrain>(e)
                .map_or(0, |b| b.spawn_grace_remaining as i16),
        };
    }
    let Some(slot) = first_actor_impact(shot.point[0], shot.point[1], &rows) else {
        return Ok(());
    };
    let e = entity(world, slot as u8)?.ok_or("heli selected impact actor vanished")?;
    let tick = world.resource::<StageRun>().ticks + 1;
    release(world, e, true)?;
    let result = {
        let f = world
            .get::<Fighter>(e)
            .ok_or("heli impact vitality owner missing")?;
        world.resource::<DamageRules>().unowned_impact(
            slot as u8,
            f.stats,
            f.health,
            f.hit_total,
            -60,
        )?
    };
    let god = slot < 2 && world.resource::<DevStart>().god_mode;
    {
        let mut f = world.get_mut::<Fighter>(e).unwrap();
        if !god {
            f.health = i32::from(result.health);
        }
        f.hit_total = result.hit_total;
        f.last_damage_from = None;
    }
    world
        .resource_mut::<PlayerGrapple>()
        .damage_holder_link(ActorSlot(slot as u8));
    //Native repair: environmental ownerNone skips invalid actor[-1] bookkeeping.
    if action(world, e)? == 0xfb {
        return mounted_tail(world, e);
    }
    let heading = ((shot.heading ^ 0x801f) >> 5) & 2047;
    if let Some(mut h) = world.get_mut::<PlayerHeading>(e) {
        h.index = heading;
    }
    if let Some(mut b) = world.get_mut::<EnemyBrain>(e) {
        b.heading_index = heading;
    }
    if let Some(mut f) = world.get_mut::<Fighter>(e) {
        f.facing = enemy_steering::facing(heading);
    }
    let point = [shot.point[0], 0, shot.point[1]];
    let camera = world.resource::<CameraHeading>().current;
    world
        .resource_mut::<WorldItems>()
        .spawn_impact_flash(0x361, point, camera)?;
    let actor_kind = kind(world, e)?;
    world.resource_scope(|world, mut combat: Mut<CombatDirector>| {
        let (_, cue) = world
            .resource_mut::<world_effects::WorldEffects>()
            .pistol_actor_hit(actor_kind, point, shot.heading, &mut combat)?;
        world.resource_mut::<SoundCueQueue>().push(
            cue.id as i32,
            cue.volume as i32,
            cue.pitch as i32,
        );
        Ok::<(), String>(())
    })?;
    {
        let mut f = world.get_mut::<Fighter>(e).unwrap();
        f.hit_total = f.hit_total.wrapping_add(32);
    }
    let dead = {
        let f = world.get::<Fighter>(e).unwrap();
        f.health <= 0 || f.hit_total >= 49
    };
    let raw = if dead {
        release(world, e, false)?;
        0xfb
    } else if world.resource_mut::<CombatDirector>().shared_random_word() & 1 == 0 {
        0xf9
    } else {
        0xfa
    };
    select(world, e, raw, tick)?;
    mounted_tail(world, e)
}

