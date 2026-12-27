//! One player's authored melee contacts, completed in source joint order.
//!43A720 samples a cached joint then immediately dispatches39A60.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(super) struct PlayerMeleeIdentity { entity: Entity, actor: ActorSlot, owner: PlayerSlot }
impl PlayerMeleeIdentity {
    pub(super) fn new(entity: Entity, actor: ActorSlot) -> Result<Self, &'static str> {
        let owner = PlayerSlot::new(actor.0)?;
        Ok(Self {entity, actor, owner})
    }
    pub(super) fn entity(self) -> Entity { self.entity }
    pub(super) fn actor(self) -> ActorSlot { self.actor }
    pub(super) fn owner(self) -> PlayerSlot { self.owner }
}

///The host borrows the live shared world. Each dispatch commits its existing
///damage/reaction/history changes before the next eligibility read.
pub(super) trait ActorContactHost {
    fn current_attack(&self, identity: PlayerMeleeIdentity) -> Option<Attack>;
    fn dispatch_joint(&mut self, identity: PlayerMeleeIdentity, joint: u8);
}

pub(super) fn dispatch_actor_contacts(
    identity: PlayerMeleeIdentity,
    motion: &MotionProfile,
    host: &mut impl ActorContactHost,
) {
    let Some(attack) = host.current_attack(identity).filter(|attack| attack.frame > 0) else { return; };
    let events = motion.player_event(attack.clip.name(motion), usize::from(attack.frame - 1));
    //Read the initial authored bits once, then recheck the live attack after
    //each nested callback. Never combine event words from different actors.
    for joint in crate::player_contacts::ordered_joints(u32::from(events)) {
        let active = host.current_attack(identity).is_some_and(|attack|
            player_contact_joint(motion, attack, Some(joint)).is_some());
        if active { host.dispatch_joint(identity, joint); }
    }
}

///Original43A720's point preparation. Geometry is the common pre-player
///capture; CPU fallback uses the caller's retained pose, never current Body.
#[allow(clippy::too_many_arguments)]
pub(super) fn sample_contact_point(
    entity: Entity,
    actor: ActorSlot,
    character:CharacterId,
    clip: &str,
    frame_index: usize,
    joint: u8,
    characters: &CharacterAssets,
    cache: Option<&cached_actor_geometry::ActorFrameGeometry>,
    prior: &PlayerPoseBeforeUpdate,
    camera: super::super::camera_heading::CameraPose,
) -> Result<[i32; 3], String> {
    if let Some(cache) = cache {
        cache.view(entity, actor).joint(characters, joint, camera)
    } else {
        let origin=FixedPoint::from_world(prior.position);
        characters.simulation_joint_point_fixed(character,&SimulationPose{clip:clip.into(),frame:frame_index,
            vertical_root:None,local_forward_offset:None},joint,[origin.x,0,origin.z],prior.heading,camera)
    }
}
