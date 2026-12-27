//! Bounded developer setup for the shared thrown-item enemy response.
//! Placement bypasses pickup/animation; those have a separate live input check.
use bevy::prelude::*;
use crate::{game::{ActorSlot, Body, Enemy, EnemyBrain, Fighter, GamePhase, Player, StageRun},
    enemy_reaction::EnemyReaction, world_collision::FixedPoint};
use crate::game::world_items::WorldItems;

#[derive(Resource, Default)]
struct Fixture { seeded: bool, before: Option<(u8, i32, u64)>, observed: bool }
pub fn install(app: &mut App) {
    app.init_resource::<Fixture>().add_systems(FixedUpdate, (
        seed.before(crate::game::missile_runtime::advance_item_pool),
        observe.after(crate::game::missile_runtime::advance_item_pool),
    ).run_if(in_state(GamePhase::Playing)));
}
fn seed(mut fixture: ResMut<Fixture>, run: Res<StageRun>, mut items: ResMut<WorldItems>,
    player: Query<&Body, (With<Player>, Without<Enemy>)>,
    mut enemies: Query<(&ActorSlot, &mut Body, &mut Fighter, &mut EnemyBrain), (With<Enemy>, Without<Player>)>) {
    if fixture.seeded || !run.started || run.ticks < 8 { return; }
    let Ok(player) = player.single() else { return; };
    let Some((slot, mut body, mut fighter, mut brain)) = enemies.iter_mut().find(|(slot,..)|slot.0 == 2) else { return; };
    body.position = player.position + Vec2::new(0.0, 1.5);
    body.source_position = FixedPoint::from_world(body.position);
    body.velocity = Vec2::ZERO;
    fighter.attack = None;
    brain.spawn_grace_remaining = 0;
    brain.birth_frame = None;
    // A normal source throw starts 128 source units before the controlled target.
    let point = [body.source_position.x, -128 << 16, body.source_position.z - (128 << 16)];
    let item = items.spawn_actor_held_item(0x210, 0, FixedPoint { x:point[0], z:point[2] })
        .expect("tire fixture needs a free item slot");
    items.throw_right_item(item, point, 1024, 0x20, 0).expect("tire fixture release");
    fixture.before = Some((slot.0, fighter.health, run.ticks));
    fixture.seeded = true;
    info!("thrown tire fixture seeded actor={} hp={} item={} point={point:?} tick={}", slot.0, fighter.health, item, run.ticks);
}
fn observe(mut fixture: ResMut<Fixture>, run: Res<StageRun>,
    actors: Query<(&ActorSlot, &Fighter, Option<&EnemyReaction>)>, mut exit: MessageWriter<AppExit>) {
    if fixture.observed { return; }
    let Some((slot, before, seeded_at)) = fixture.before else {
        if run.ticks > 20 {
            error!("thrown tire fixture could not seed an enemy by tick {}", run.ticks);
            fixture.observed = true;
            exit.write(AppExit::error());
        }
        return;
    };
    if let Some((_, fighter, Some(reaction))) = actors.iter().find(|(actor,..)|actor.0 == slot) {
        if fighter.health < before {
            info!("thrown tire fixture observed actor={slot} hp={before}->{} reaction={} tick={}", fighter.health, reaction.clip.name(), run.ticks + 1);
            fixture.observed = true;
            return;
        }
    }
    if run.ticks > seeded_at + 4 {
        error!("thrown tire fixture did not observe damage and reaction actor={slot} tick={}", run.ticks);
        fixture.observed = true;
        exit.write(AppExit::error());
    }
}
