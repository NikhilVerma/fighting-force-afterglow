//! Source behavior of the model-0x23c missile callback, PC 0040db60.
//! Stage collision, effect pools, damage, and audio are supplied by callers.

use crate::pc_collision_math::{cos, enemy_angle_and_distance, sin};
use crate::pc_missile_spawn::MissileSpawn;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MissileState {
    pub model_id: i32,
    pub position: [i32; 3],
    pub heading: i16,
    pub pitch: i16,
    pub speed: i16,
    pub vertical_speed: i16,
    pub target_actor: i16,
    pub owner: i16,
}

impl From<MissileSpawn> for MissileState {
    fn from(spawn: MissileSpawn) -> Self {
        Self {
            model_id: spawn.model_id,
            position: spawn.position,
            heading: spawn.heading,
            pitch: 0,
            speed: spawn.speed,
            vertical_speed: 0,
            target_actor: spawn.target_actor,
            owner: spawn.owner,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MissileImpact {
    Map(i32),
    Actor(i32),
    Floor,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MissileRequest {
    Smoke([i32; 3]),
    ExplosionSound,
    ExplosionSprite([i32; 3]),
    MapCallback(i32),
    SplashDamage([i32; 3]),
    GroundMark([i32; 3]),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MissileTick {
    pub state: MissileState,
    pub impact: Option<MissileImpact>,
    pub requests: Vec<MissileRequest>,
}

/// The source probes the map before actors at each eligible substep. Negative
/// values mean no contact. A Bevy adapter can use its own typed world state.
pub trait MissileCollisionWorld {
    fn map_record(&mut self, x: i32, z: i32) -> Result<i32, String>;
    fn actor_slot(&mut self, x: i32, z: i32, missile: &MissileState) -> Result<i32, String>;
}

/// Advances the complete motion and impact decision of PC 0040db60 for one
/// game tick. The returned requests preserve callback order for other systems.
pub fn advance(
    exe: &[u8],
    mut missile: MissileState,
    target_position: Option<[i32; 2]>,
    world: &mut impl MissileCollisionWorld,
) -> Result<MissileTick, String> {
    if matches!(missile.model_id, 0x23d | 0x23e) {
        return advance_flare(exe, missile, target_position, world);
    }
    if missile.model_id != 0x23c {
        return Err("0040db60 requires a model-0x23c missile".into());
    }
    let mut requests = vec![MissileRequest::Smoke(missile.position)];
    if missile.target_actor != -1 {
        let [target_x, target_z] = target_position.ok_or("guided missile target missing")?;
        missile.heading = enemy_angle_and_distance(
            exe,
            missile.position[0] >> 16,
            missile.position[2] >> 16,
            target_x >> 16,
            target_z >> 16,
        )?.angle_u16 as i16;
    }
    let heading_index = ((missile.heading as u16 >> 5) & 0x7ff) as usize;
    let pitch_index = ((missile.pitch as u16 >> 5) & 0x7ff) as usize;
    let speed = i32::from(missile.speed);
    let step_x = sin(exe, heading_index)?.wrapping_mul(speed) >> 2;
    let step_z = cos(exe, heading_index)?.wrapping_mul(speed) >> 2;
    let step_y = sin(exe, pitch_index)?.wrapping_mul(speed) >> 2;
    for substep in 0..4 {
        if missile.speed > 100 {
            let record = world.map_record(missile.position[0], missile.position[2])?;
            if record >= 0 {
                requests.extend([
                    MissileRequest::ExplosionSound,
                    MissileRequest::ExplosionSprite(missile.position),
                    MissileRequest::MapCallback(record),
                    MissileRequest::SplashDamage(missile.position),
                ]);
                missile.model_id = -1;
                return Ok(MissileTick { state: missile, impact: Some(MissileImpact::Map(record)), requests });
            }
            let actor = world.actor_slot(missile.position[0], missile.position[2], &missile)?;
            if actor >= 0 || missile.position[1] > 0 {
                requests.extend([
                    MissileRequest::ExplosionSound,
                    MissileRequest::ExplosionSprite(missile.position),
                    MissileRequest::SplashDamage(missile.position),
                ]);
                if missile.position[1] > 0 {
                    requests.push(MissileRequest::GroundMark([
                        missile.position[0], 0, missile.position[2],
                    ]));
                }
                missile.model_id = -1;
                return Ok(MissileTick {
                    state: missile,
                    impact: Some(if actor >= 0 { MissileImpact::Actor(actor) } else { MissileImpact::Floor }),
                    requests,
                });
            }
        }
        missile.position[0] = missile.position[0].wrapping_add(step_x);
        missile.position[1] = missile.position[1].wrapping_sub(step_y);
        missile.position[2] = missile.position[2].wrapping_sub(step_z);
        if substep & 1 == 1 {
            requests.push(MissileRequest::Smoke(missile.position));
        }
    }
    missile.vertical_speed = missile.vertical_speed.wrapping_sub(4);
    missile.speed = missile.speed.wrapping_add(0x40);
    missile.position[1] = missile.position[1]
        .wrapping_sub(i32::from(missile.vertical_speed).wrapping_mul(0x8000));
    Ok(MissileTick { state: missile, impact: None, requests })
}

///0041d1a0: smoke, optional homing, one full horizontal step, contacts,
///then gravity. Floor expiry is silent, unlike the bazooka callback.
fn advance_flare(
    exe: &[u8], mut missile: MissileState, target: Option<[i32; 2]>,
    world: &mut impl MissileCollisionWorld,
) -> Result<MissileTick, String> {
    let mut requests = vec![MissileRequest::Smoke(missile.position)];
    if missile.target_actor != -1 {
        let [x, z] = target.ok_or("guided flare target missing")?;
        missile.heading = enemy_angle_and_distance(exe, missile.position[0] >> 16,
            missile.position[2] >> 16, x >> 16, z >> 16)?.angle_u16 as i16;
    }
    let index = ((missile.heading as u16 >> 5) & 0x7ff) as usize;
    missile.position[0] = missile.position[0].wrapping_add(
        sin(exe, index)?.wrapping_mul(i32::from(missile.speed)));
    missile.position[2] = missile.position[2].wrapping_sub(
        cos(exe, index)?.wrapping_mul(i32::from(missile.speed)));
    let record = world.map_record(missile.position[0], missile.position[2])?;
    let impact = if record >= 0 { Some(MissileImpact::Map(record)) } else {
        let actor = world.actor_slot(missile.position[0], missile.position[2], &missile)?;
        (actor >= 0).then_some(MissileImpact::Actor(actor))
    };
    if let Some(impact) = impact {
        requests.push(MissileRequest::ExplosionSound);
        requests.push(MissileRequest::ExplosionSprite(missile.position));
        if let MissileImpact::Map(record) = impact { requests.push(MissileRequest::MapCallback(record)); }
        requests.push(MissileRequest::SplashDamage(missile.position));
        missile.model_id = -1;
    } else {
        missile.vertical_speed = missile.vertical_speed.wrapping_sub(1);
        missile.position[1] = missile.position[1].wrapping_add(
            i32::from(missile.vertical_speed).wrapping_mul(-0x8000));
        if missile.position[1] > 0 { missile.model_id = -1; }
    }
    Ok(MissileTick { state: missile, impact, requests })
}
