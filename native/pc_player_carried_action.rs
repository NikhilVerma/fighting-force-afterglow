//! Hawk actor-pair transition in PC 0044e970's carried slot 0x4a.

use crate::pc_actor_spawn::ACTOR_BYTES;
use crate::pc_player_facing::digital_input_angle;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CarriedFacing {
    pub front: bool,
    pub rear: bool,
}

/// PC `0044e970` sets these flags before the `STBY7` branch. The strict
/// `0x2000` windows use the actor's pre-turn heading, so a press can release
/// the held enemy before Hawk has visibly turned.
pub fn carried_facing(
    controller_word: u32,
    camera_heading: i16,
    actor_heading: u16,
) -> CarriedFacing {
    let Some(angle) = digital_input_angle(controller_word) else {
        return CarriedFacing::default();
    };
    let desired = angle.wrapping_add(camera_heading);
    let difference = actor_heading.wrapping_mul(0x20) as i16;
    let difference = difference.wrapping_sub(desired);
    let rear_difference = difference.wrapping_sub(i16::MIN);
    CarriedFacing {
        front: (-0x2000..0x2000).contains(&difference),
        rear: (-0x2000..0x2000).contains(&rear_difference),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarriedKind {
    RearRelease,
    XForward,
    XNeutral,
}

pub fn carried_action(facing: CarriedFacing, x_latched: bool) -> Option<CarriedKind> {
    if facing.rear {
        Some(CarriedKind::RearRelease)
    } else if !x_latched {
        None
    } else if facing.front {
        Some(CarriedKind::XForward)
    } else {
        Some(CarriedKind::XNeutral)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarriedRequests {
    pub player_slot: usize,
    pub target_slot: usize,
    pub kind: CarriedKind,
    /// Ordered 0044e320 calls.
    pub animation_slots: [(usize, u32); 2],
}

fn i16_at(actor: &[u8; ACTOR_BYTES], offset: usize) -> i16 {
    i16::from_le_bytes(actor[offset..offset + 2].try_into().unwrap())
}
fn i32_at(actor: &[u8; ACTOR_BYTES], offset: usize) -> i32 {
    i32::from_le_bytes(actor[offset..offset + 4].try_into().unwrap())
}

/// `front`/`rear` are the original 0044e970 facing flags after digital input.
pub fn plan_hawk_carried(
    actors: &[[u8; ACTOR_BYTES]; 8],
    player_slot: usize,
    front: bool,
    rear: bool,
    x_latched: bool,
) -> Result<Option<CarriedRequests>, String> {
    let player = actors
        .get(player_slot)
        .ok_or("PC carried player outside actor pool")?;
    if i16_at(player, 0x34) != 0 {
        return Err("PC carried helper covers Hawk only".into());
    }
    if i32_at(player, 0x0c) != 0x4a {
        return Ok(None);
    }
    let target_slot = player[0x7a] as i8;
    if target_slot < 0 {
        return Ok(None);
    }
    let target_slot = usize::try_from(target_slot).map_err(|_| "negative carried target")?;
    if target_slot >= actors.len() || target_slot == player_slot {
        return Err("PC carried target outside paired actor pool".into());
    }
    let Some(kind) = carried_action(CarriedFacing { front, rear }, x_latched) else {
        return Ok(None);
    };
    let animation_slots = match kind {
        CarriedKind::RearRelease => [(player_slot, 0x45), (target_slot, 0x45)],
        CarriedKind::XForward => [(target_slot, 0xbb), (player_slot, 0xb3)],
        CarriedKind::XNeutral => [(target_slot, 0xab), (player_slot, 0x22)],
    };
    Ok(Some(CarriedRequests {
        player_slot,
        target_slot,
        kind,
        animation_slots,
    }))
}

/// Apply only direct actor-field writes; the caller fulfills animation requests.
pub fn apply_hawk_carried(
    actors: &mut [[u8; ACTOR_BYTES]; 8],
    request: CarriedRequests,
    world_tick: i32,
) {
    let (player, target) = (request.player_slot, request.target_slot);
    actors[player][0x7a] = 0xff;
    actors[target][0x78] = 0xff;
    match request.kind {
        CarriedKind::RearRelease => {}
        CarriedKind::XForward => actors[target][0x81] = player as u8,
        CarriedKind::XNeutral => {
            actors[target][0xb0..0xb4].copy_from_slice(&world_tick.wrapping_add(0xf).to_le_bytes())
        }
    }
}
