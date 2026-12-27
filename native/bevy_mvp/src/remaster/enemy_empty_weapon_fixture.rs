//! A bounded developer setup for the ordinary empty-left-weapon AI path.
use super::*;
use crate::{content::MotionProfile, enemy_claims::ClaimMode, game::enemy_targeting::EnemyTarget};
#[derive(Resource, Default)]
struct Fixture {
    kind: DeveloperWeapon,
    seeded: bool,
    actor_slot: Option<u8>,
    item: Option<usize>,
    saw_windup: bool,
    observed: bool,
    deadline: Option<u64>,
}
pub(super) fn install(app: &mut App, kind: DeveloperWeapon) {
    app.insert_resource(Fixture {
        kind,
        ..default()
    })
    .add_systems(
        FixedUpdate,
        (
            seed.before(super::cache_firing_origins),
            observe.after(super::super::resolve_enemy_swing_sounds).before(super::super::missile_runtime::advance_item_pool),
        )
            .run_if(in_state(super::super::GamePhase::Playing)),
    );
}
fn seed(
    mut commands: Commands,
    mut fixture: ResMut<Fixture>,
    run: Res<StageRun>,
    motion: Res<MotionProfile>,
    motion_math: Res<crate::motion_math::MotionMath>,
    mut items: ResMut<WorldItems>,
    player: Query<&Body, (With<Player>, Without<Enemy>)>,
    mut enemies: Query<
        (
            Entity,
            &ActorSlot,
            &mut Body,
            &mut Fighter,
            &mut EnemyBrain,
            &mut EnemyEquipment,
            &mut super::super::ComboState,
            &CharacterId,
            &mut crate::actor_contact_history::ActorContactHistory,
        ),
        (With<Enemy>, Without<Player>),
    >,
) {
    if fixture.seeded || run.ticks < 8 {
        return;
    }
    let Ok(player) = player.single() else {
        return;
    };
    let Some((entity, actor_slot, mut body, mut fighter, mut brain, mut equipment, mut combo, character, mut contacts)) =
        enemies.iter_mut().find(|(_,slot,_,_,_,_,_,character,_)| if fixture.kind==DeveloperWeapon::ComboBat {**character==CharacterId::BigBlack} else {slot.0==2})
    else {
        return;
    };
    body.position = player.position + Vec2::new(0.0, 0.5);
    body.source_position = crate::world_collision::FixedPoint::from_world(body.position);
    body.velocity = Vec2::ZERO;
    let Some(item) = items.spawn_actor_held_item(
        match fixture.kind {DeveloperWeapon::Pistol=>499,DeveloperWeapon::Rocket=>0x1fa,DeveloperWeapon::EmptyLeft|DeveloperWeapon::Heavy=>0x203,DeveloperWeapon::ComboBox=>0x20e,DeveloperWeapon::ComboBat=>0x1dd},
        if fixture.kind == DeveloperWeapon::EmptyLeft {0}else{6},
        body.source_position,
    ) else {
        return;
    };
    equipment.right = matches!(fixture.kind,DeveloperWeapon::Pistol|DeveloperWeapon::Rocket|DeveloperWeapon::ComboBox|DeveloperWeapon::ComboBat).then_some(item);
    equipment.left = matches!(fixture.kind,DeveloperWeapon::EmptyLeft|DeveloperWeapon::Heavy).then_some(item);
    fighter.attack = None;
    brain.claim = ClaimMode::Primary;
    brain.target = Some(EnemyTarget::Player(0));
    brain.heading_index = 0;
    brain.spawn_grace_remaining = 0;
    brain.birth_frame = None;
    brain.pickup = None;
    brain.weapon_phase = None;
    brain.attack_completion = None;
    brain.motion = crate::enemy_navigation::EnemyMotion::Stand;
    brain.motion_frame = brain.idle_clip.steps(motion.for_enemy(*character)).len();
    brain.last_root = crate::content::RootStep::ZERO;
    *combo = super::super::ComboState::default();
    commands
        .entity(entity)
        .remove::<(EnemyReaction, EnemyStartupAction)>();
    let profile=motion.for_enemy(*character);
    let frames=match fixture.kind {
        DeveloperWeapon::EmptyLeft=>profile.suit_throw_empty.as_ref().map_or(0,Vec::len),
        DeveloperWeapon::Pistol=>profile.suit_gun_in.as_ref().map_or(0,Vec::len),
        DeveloperWeapon::Rocket|DeveloperWeapon::Heavy=>0,
        DeveloperWeapon::ComboBox=>profile.suit_strikes.get(&0xa1).map_or(0,|action|action.steps.len()),
        DeveloperWeapon::ComboBat=>profile.suit_strikes.get(&0x23).map_or(0,|action|action.steps.len()),
    };
    if matches!(fixture.kind,DeveloperWeapon::ComboBox|DeveloperWeapon::ComboBat) {
        let action=if fixture.kind==DeveloperWeapon::ComboBox {0xa1}else{0x23};
        super::super::apply_enemy_melee_action(crate::enemy_combat::MeleeAction::Strike(action),
            entity,&mut fighter,&mut body,&mut brain,&equipment,&items,profile,&motion_math,run.ticks,1.0/30.0,&mut contacts);
    }
    fixture.deadline=Some(run.ticks+frames as u64+3);
    fixture.seeded = true;
    fixture.actor_slot = Some(actor_slot.0);
    fixture.item = Some(item);
    info!("enemy weapon fixture seeded slot2 kind={:?} item{item}; combo-box invokes the shared source action adapter, other cases use ordinary weapon choice",fixture.kind);
}
fn observe(
    mut fixture: ResMut<Fixture>,
    run: Res<StageRun>,
    actors: Query<(&ActorSlot, &EnemyBrain, &EnemyEquipment)>,
    items: Res<WorldItems>,
    sounds: Res<SoundCueQueue>,
    mut exit: MessageWriter<AppExit>,
) {
    if fixture.observed {
        return;
    }
    if fixture.deadline.is_some_and(|at|run.ticks>at) {
        error!("enemy weapon fixture {:?} did not exercise its expected action by tick {}",fixture.kind,run.ticks);
        fixture.observed=true;exit.write(AppExit::error());return;
    }
    let Some(source_slot) = fixture.actor_slot else { return; };
    let Some((_,brain,equipment))=actors.iter().find(|(slot,..)|slot.0==source_slot) else {return;};
    if fixture.kind==DeveloperWeapon::ComboBat {
        if sounds.pending().iter().any(|command|matches!(command,crate::game_audio::SoundCommand::Play(sound) if sound.id==0x16)) {
            info!("enemy combo bat frame sound observed actor={source_slot} tick={}",run.ticks+1);
            fixture.observed=true;
        }
        return;
    }
    if fixture.kind==DeveloperWeapon::ComboBox {
        fixture.saw_windup |= matches!(brain.weapon_phase,Some(WeaponPhase::ThrowWindup{style:ItemThrowStyle::Heavy,..}));
        if equipment.right.is_none() {
            let item=&items.slots[fixture.item.unwrap()];
            let passed=fixture.saw_windup
                && matches!(brain.weapon_phase,Some(WeaponPhase::ThrowFollowup{style:ItemThrowStyle::Heavy,..}))
                && item.location==super::super::world_items::ItemLocation::Dropped
                && item.free_motion.as_ref().is_some_and(|motion|motion.owner_slot()==2 && motion.speed()==128 && motion.vertical_speed()==64);
            // Source +0x18 launch speed is128; +0x20 impulse strength is64.
            info!("enemy combo box result tick={} passed={passed} phase={:?} item{} position={:?} y={}",run.ticks,brain.weapon_phase,fixture.item.unwrap(),item.position,item.y_fixed);
            if !passed {error!("enemy combo box fixture failed");exit.write(AppExit::error());}
            fixture.observed=true;
        }
        return;
    }
    if fixture.kind == DeveloperWeapon::Heavy {
        if matches!(brain.weapon_phase,Some(WeaponPhase::Immediate{slot:0xc1,..})) {
            let item=fixture.item.unwrap();let passed=equipment.left==Some(item)&&items.slots[item].use_count==5;
            info!("enemy heavy entry result tick={} passed={passed} item{item} uses={}",run.ticks,items.slots[item].use_count);
            if !passed {error!("enemy heavy entry fixture failed");}fixture.observed=true;
        }
        return;
    }
    if fixture.kind == DeveloperWeapon::Rocket {
        if matches!(brain.weapon_phase,Some(WeaponPhase::Immediate{slot:0xc3,..})) {
            let item=fixture.item.unwrap();
            let missile=items.slots.iter().any(|i|i.missile.is_some_and(|m|m.owner==2));
            let passed=equipment.right==Some(item)&&items.slots[item].use_count==5&&missile;
            info!("enemy rocket entry result tick={} passed={passed} item{item} uses={} missile={missile}",run.ticks,items.slots[item].use_count);
            if !passed {error!("enemy rocket entry fixture failed");}
            fixture.observed=true;
        }
        return;
    }
    if fixture.kind == DeveloperWeapon::Pistol {
        fixture.saw_windup |= matches!(brain.weapon_phase, Some(WeaponPhase::GunIn { .. }));
        if matches!(brain.weapon_phase, Some(WeaponPhase::Shoot { .. })) {
            let item = fixture.item.unwrap();
            let passed = fixture.saw_windup
                && equipment.right == Some(item)
                && items.slots[item].use_count == 5;
            info!(
                "enemy pistol entry result tick={} passed={passed} item{item} uses={}",
                run.ticks, items.slots[item].use_count
            );
            if !passed {
                error!("enemy pistol entry fixture failed");
            }
            fixture.observed = true;
        }
        return;
    }
    fixture.saw_windup |= matches!(brain.weapon_phase, Some(WeaponPhase::ThrowWindup { .. }));
    if equipment.left.is_none() {
        let item = fixture.item.unwrap();
        let passed = fixture.saw_windup
            && matches!(brain.weapon_phase, Some(WeaponPhase::ThrowFollowup { .. }))
            && items.slots[item].location != super::super::world_items::ItemLocation::Held;
        info!("empty enemy weapon result tick={} passed={passed} left={:?} phase={:?} item{item} location={:?}",run.ticks,equipment.left,brain.weapon_phase,items.slots[item].location);
        if !passed {
            error!("empty enemy weapon fixture failed");
        }
        fixture.observed = true;
    }
}
