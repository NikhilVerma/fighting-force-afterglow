//! One40E0D0 launch invocation, sharing live aim and the original item pool.
use super::*;

///Identity validated against the actual player actor by the caller.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RocketLaunchIdentity {
    entity: Entity,
    actor: ActorSlot,
    owner: PlayerSlot,
}
impl RocketLaunchIdentity {
    pub(crate) fn new(entity: Entity, actor: ActorSlot, owner: PlayerSlot) -> Result<Self, &'static str> {
        if usize::from(actor.0) != owner.index() {
            return Err("rocket launch player slot does not match actor slot");
        }
        Ok(Self {entity, actor, owner})
    }
    pub(crate) fn owner(self) -> PlayerSlot { self.owner }
}

///Preserves native pending-action/error and allocation order. This service
///reads the shared aim at invocation; it never takes a private aim snapshot.
#[allow(clippy::too_many_arguments)]
pub(crate) fn launch_for_actor(
    identity: RocketLaunchIdentity,
    character: CharacterId,
    heading: &PlayerHeading,
    equipment: &mut PlayerEquipment,
    visual: &SimulationPose,
    prior: &PlayerPoseBeforeUpdate,
    characters: &CharacterAssets,
    frame_geometry: Option<&ActorFrameGeometry>,
    camera: &CameraHeading,
    items: &mut WorldItems,
    sounds: &mut SoundCueQueue,
    aim: &crate::player_aim::PlayerAim,
    target_positions: impl IntoIterator<Item = (u8, crate::world_collision::FixedPoint)>,
    tick: u64,
)->Result<(),String> {
    let Some(mut action) = equipment.held_action else {
        return Ok(());
    };
    if !matches!(action.clip, "SHOOT1" | "SHOOT3") || !action.shot_pending {
        return Ok(());
    }
    let Some(weapon) = equipment.right.and_then(|slot| items.slots.get(slot)) else {
        error!("SHOOT3 has no right-hand weapon at tick {}", tick);
        action.shot_pending = false;
        equipment.held_action = Some(action);
        return Ok(());
    };
    if action.clip == "SHOOT1" && weapon.model_id != 0x1f9 { return Ok(()); }
    if !matches!(weapon.model_id, 0x1f9..=0x1fb) {
        error!("SHOOT3 right-hand model {:#x} is not a missile weapon", weapon.model_id);
        action.shot_pending = false;
        equipment.held_action = Some(action);
        return Ok(());
    }
    let weapon_model = weapon.model_id;
    // 40E0D0 calls 431130 before requesting hand geometry. On a full
    // shared pool the attempt completes without geometry or launch audio.
    if !items.has_free_slot() {
        action.shot_pending = false;
        equipment.held_action = Some(action);
        return Ok(());
    }
    let hand = match pre_input_geometry(frame_geometry, identity.entity, identity.actor, character, Some(visual), prior)
        .and_then(|geometry| geometry.joint(characters, 3, camera.pose())) {
        Ok(hand) => hand,
        Err(error) => {
            return Err(format!("SHOOT3 pre-input hand point: {error}"));
        }
    };
    action.shot_pending = false;
    equipment.held_action = Some(action);
    let target=aim.target_actor();
    let missile = pc_missile_spawn::launch(
        weapon_model, hand, heading.index as i16, i16::from(identity.actor.0),
        target.is_some(), target.map_or(-1,i16::from),
    );
    let target_position=match super::super::missile_target_lifetime::launch_position(target.map(i16::from),
        target_positions){
        Ok(point)=>point,Err(error)=>return Err(format!("rocket launch: {error}"))
    };
    let allocated=match items.spawn_missile_targeted(missile,target_position){
        Ok(slot)=>slot,Err(error)=>return Err(format!("rocket launch: {error}"))
    };
    if let Some(slot) = allocated {
        sounds.push(0x15, 0xff, 0x1800);
        info!("missile launch tick {} item slot {slot} model {:#x} point {:?} target {}; PC sound 0x15",
            tick, missile.model_id, hand, missile.target_actor);
    } else {
        info!("missile launch tick {} found no free PC item slot; no launch sound", tick);
    }
    Ok(())
}
