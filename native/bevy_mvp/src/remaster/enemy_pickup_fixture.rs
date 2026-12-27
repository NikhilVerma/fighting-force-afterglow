//! Controlled acquisition lane: real Stage11 type6/profile0, one ground pistol,
//! empty hands and no assigned target. The ordinary scorer/planner/pickup/fire
//! systems must perform every transition. No encounter clear is scripted.
use super::*;
use crate::{enemy_claims::ClaimMode, world_collision::FixedPoint};
#[derive(Resource, Default)]
struct AcquisitionFixture {
    seeded_at: Option<u64>,
    saw_target: bool,
    saw_reach: bool,
    saw_owned: bool,
    saw_gun_in: bool,
    finished: bool,
}
pub(super) fn install(app: &mut App) {
    app.init_resource::<AcquisitionFixture>().add_systems(
        FixedUpdate,
        (
            seed.before(cache_firing_origins),
            observe.after(resolve_enemy_shots),
        )
            .run_if(in_state(crate::game::GamePhase::Playing)),
    );
}
fn seed(world: &mut World) {
    let tick = world.resource::<StageRun>().ticks;
    if tick < 8 || world.resource::<AcquisitionFixture>().seeded_at.is_some() {
        return;
    }
    let actors: Vec<_> = world
        .query::<(Entity, &ActorSlot, &EnemyBrain)>()
        .iter(world)
        .map(|(entity, slot, brain)| (entity, *slot, brain.source_type, brain.melee_selector))
        .collect();
    let Some((actor, _, kind, profile)) = actors.iter().copied().find(|(_, slot, ..)| slot.0 == 4)
    else {
        return;
    };
    if kind != 6 || profile != 0 {
        error!(
            "acquisition fixture requires original Stage11 slot4/type6/profile0; got type{kind}/profile{profile}"
        );
        world.write_message(AppExit::error());
        return;
    }
    let player = world
        .query_filtered::<Entity, With<Player>>()
        .single(world)
        .expect("one player");
    for (entity, slot, ..) in actors {
        if slot.0 >= 2 && entity != actor {
            crate::game::retire_script_initialized_actor(world, entity);
        }
    }
    let actor_position = Vec2::new(-1.0, -9.5);
    let player_position = actor_position + Vec2::new(4.0, 0.0);
    let item_position = FixedPoint::from_world(actor_position + Vec2::new(0.0, -200.0 / 256.0));
    world
        .resource_mut::<WorldItems>()
        .reset(&[crate::game::world_items::GroundItemSpawn {
            model_id: 499,
            position: item_position,
            use_count: 6,
            heading: 0,
        }]);
    *world.get_mut::<EnemyEquipment>(actor).unwrap() = EnemyEquipment::default();
    {
        let mut body = world.get_mut::<Body>(actor).unwrap();
        body.position = actor_position;
        body.source_position = FixedPoint::from_world(actor_position);
        body.velocity = Vec2::ZERO;
    }
    {
        let mut body = world.get_mut::<Body>(player).unwrap();
        body.position = player_position;
        body.source_position = FixedPoint::from_world(player_position);
        body.velocity = Vec2::ZERO;
    }
    let idle_len = {
        let brain = world.get::<EnemyBrain>(actor).unwrap();
        let character = *world.get::<CharacterId>(actor).unwrap();
        brain
            .idle_clip
            .steps(
                world
                    .resource::<crate::content::MotionProfile>()
                    .for_enemy(character),
            )
            .len()
    };
    {
        let mut brain = world.get_mut::<EnemyBrain>(actor).unwrap();
        brain.target = None;
        brain.claim = ClaimMode::Unassigned;
        brain.heading_index = 0;
        brain.spawn_grace_remaining = 0;
        brain.birth_frame = None;
        brain.pickup = None;
        brain.weapon_phase = None;
        brain.attack_completion = None;
        brain.motion = crate::enemy_navigation::EnemyMotion::Stand;
        brain.motion_frame = idle_len;
        brain.last_root = crate::content::RootStep::ZERO;
    }
    world.get_mut::<Fighter>(actor).unwrap().attack = None;
    *world.get_mut::<crate::game::ComboState>(actor).unwrap() = crate::game::ComboState::default();
    world
        .entity_mut(actor)
        .remove::<(EnemyReaction, EnemyStartupAction)>();
    {
        let mut fixture = world.resource_mut::<AcquisitionFixture>();
        fixture.seeded_at = Some(tick);
    }
    info!(
        "acquisition fixture seeded tick={tick} actor4 type6/profile0: pistol distance200 player distance1024; source mask4/bonus38; target and hand links unset"
    );
}
fn observe(world: &mut World) {
    let tick = world.resource::<StageRun>().ticks;
    let Some(start) = world.resource::<AcquisitionFixture>().seeded_at else {
        return;
    };
    if world.resource::<AcquisitionFixture>().finished {
        return;
    }
    let actor = world
        .query_filtered::<(Entity, &ActorSlot), With<Enemy>>()
        .iter(world)
        .find(|(_, slot)| slot.0 == 4)
        .map(|(entity, _)| entity);
    let Some(brain) = actor.and_then(|entity| world.get::<EnemyBrain>(entity)) else {
        error!("acquisition actor disappeared");
        world.write_message(AppExit::error());
        return;
    };
    let selected = brain.target == Some(crate::game::enemy_targeting::EnemyTarget::Item(0));
    let reaching = brain.pickup.is_some();
    let gun_in = matches!(brain.weapon_phase, Some(WeaponPhase::GunIn { .. }));
    let owned = actor
        .and_then(|entity| world.get::<EnemyEquipment>(entity))
        .is_some_and(|e| e.right == Some(0));
    let fired = owned
        && world.resource::<WorldItems>().slots[0].use_count == 5
        && matches!(brain.weapon_phase, Some(WeaponPhase::Shoot { .. }));
    let hp = world
        .query_filtered::<&Fighter, With<Player>>()
        .single(world)
        .map_or(0, |f| f.health);
    let mut fixture = world.resource_mut::<AcquisitionFixture>();
    fixture.saw_target |= selected;
    fixture.saw_reach |= reaching;
    fixture.saw_owned |= owned;
    fixture.saw_gun_in |= gun_in;
    if fired {
        let passed =
            fixture.saw_target && fixture.saw_reach && fixture.saw_owned && fixture.saw_gun_in;
        info!(
            "natural pistol acquisition result tick={tick} passed={passed} selected={} reach={} owned={} gun_in={} uses5 player_hp={hp}",
            fixture.saw_target, fixture.saw_reach, fixture.saw_owned, fixture.saw_gun_in
        );
        fixture.finished = true;
        if !passed {
            world.write_message(AppExit::error());
        }
    } else if tick > start + 180 {
        error!(
            "natural pistol acquisition timed out tick={tick}: selected={} reach={} owned={} gun_in={}",
            fixture.saw_target, fixture.saw_reach, fixture.saw_owned, fixture.saw_gun_in
        );
        fixture.finished = true;
        world.write_message(AppExit::error());
    }
}
