//! Logical actor pose sampled at the fixed gameplay boundary.
//! Mesh generation remains in Bevy Update; combat reads this component.
use super::{
    character_visual::CharacterAssets,
    content::{CharacterId, MotionProfile},
    enemy_life::EnemyDeath,
    enemy_reaction::EnemyReaction,
    game::{ActorSlot, Body, EnemyBrain, EnemyStartupAction, Fighter, MountedRider, PlayerStride, StageRun, VehicleBrain},
    game::player_grapple::{GrapplePhase, PlayerGrapple},
    game::world_items::{PlayerEquipment, WorldItems},
    stage13_drop::Stage13Drop,
};
use bevy::prelude::*;

#[derive(Component, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SimulationPose {
    pub(crate) clip: String,
    #[serde(with = "checkpoint_frame")]
    pub(crate) frame: usize,
    /// The decoded actor +0x10 after source slot and stage rules.
    #[serde(deserialize_with = "checkpoint_frame::required_option ")]
    pub(crate) vertical_root: Option<i32>,
    /// Actor+20 local-Z pose translation; None preserves ordinary clip behavior.
    #[serde(deserialize_with = "checkpoint_frame::required_option ")]
    pub(crate) local_forward_offset: Option<i32>,
}

pub(crate) fn select_simulation_pose(
    art: &CharacterAssets,
    motion: &MotionProfile,
    run: &StageRun,
    items: &WorldItems,
    grapple: &PlayerGrapple,
    slot: ActorSlot,
    id: CharacterId,
    fighter: &Fighter,
    body: &Body,
    stride: Option<&PlayerStride>,
    equipment: Option<&PlayerEquipment>,
    brain: Option<&EnemyBrain>,
    startup: Option<&EnemyStartupAction>,
    reaction: Option<&EnemyReaction>,
    death: Option<&EnemyDeath>,
    drop: Option<&Stage13Drop>,
    _mounted: Option<&MountedRider>,
    previous: Option<&SimulationPose>,
) -> SimulationPose {
    if reaction.is_some_and(|reaction|reaction.progress.animated_frame().is_none()){
        //A known null action retains the decoded pose, with no fabricated
        //reaction cursor. The pre-existing initial visual cache is idle0.
        return previous.cloned().unwrap_or_else(||SimulationPose{clip:CharacterAssets::idle_clip(id).into(),frame:0,vertical_root:None,local_forward_offset:None});
    }
    if let Some(crate::game::enemy_fire::WeaponPhase::Immediate{slot,..})=brain.and_then(|b|b.weapon_phase)
        && motion.for_enemy(id).enemy_weapon_shot(slot).is_none()
        && let Some(previous)=previous {
        return previous.clone();
    }
    if let Some(pickup)=brain.and_then(|b|b.pickup)
        && !pickup.has_pose(motion.for_enemy(id))
        && let Some(previous)=previous {return previous.clone();}
    let (desired, frame) = if let Some(wrench) = equipment.and_then(|equipment|equipment.wrench) {
        ("WRENCH1",wrench.frame.saturating_sub(1))
    } else if brain.is_some() && grapple.releases_to_world_motion(slot) {
        let pair = grapple.released.get(&slot.0).expect("released enemy state");
        (
            pair.kind.victim_clip(),
            run.ticks.saturating_sub(pair.selected_tick) as usize,
        )
    } else if let (Some(_), Some(reaction)) = (death, reaction) {
        // 00438670 keeps decoding the selected ADT after 00438ef0
        // marks the actor dead; the corpse timer is not a pose clock.
        (
            motion
                .for_enemy(id)
                .enemy_reaction_name(reaction.clip)
                .unwrap_or("STBY1"),
            reaction.progress.animated_frame().expect("null reaction retained cached pose").saturating_sub(1),
        )
    } else if let Some(death) = death {
        // PC animation slot 0x93 maps to FALL1 in the executable table.
        ("FALL1", death.animation_frame())
    } else if brain.is_some() && let Some(pair) = grapple.victim_pair(slot) {
        //44EC9F can clear holder7A while this victim retains78. A later
        //grab may replace the active pair without replacing this relation.
        if pair.escaping && let Some(attack) = fighter.attack {
            (attack.clip.name(motion.for_enemy(id)), usize::from(attack.frame.saturating_sub(1)))
        } else { match pair.phase {
            GrapplePhase::RearRelease { .. } => ("STBY1", 0),
            _ => (
                "GRAB-1",
                run.ticks.saturating_sub(pair.selected_tick) as usize,
            ),
        } }
    } else if stride.is_some() && fighter.attack.is_none()
        && let Ok(owner) = crate::game::PlayerSlot::new(slot.0)
        && let Some(pair) = grapple.active_for(owner)
            .filter(|pair|pair.attachment.holder_holds_victim()&&pair.phase==GrapplePhase::Holding)
    {
        (
            "STBY7",
            run.ticks
                .saturating_sub(pair.phase_tick)
                as usize,
        )
    } else if let Some(action) = startup {
        let clip = motion.for_enemy(id).startup_action(action.pose_slot);
        (clip.map_or("STBY1", |clip| clip.name.as_str()), action.frame)
    } else if let Some(frame) = brain.and_then(|brain| brain.birth_frame) {
        ("BSBRTH", frame as usize)
    } else if let Some(reaction) = reaction {
        (
            motion
                .for_enemy(id)
                .enemy_reaction_name(reaction.clip)
                .unwrap_or("STBY1"),
            reaction.progress.animated_frame().expect("null reaction retained cached pose").saturating_sub(1),
        )
    } else if let Some(drop) = drop {
        drop.clip_and_frame()
    } else if let Some(phase) = brain.and_then(|brain| brain.weapon_phase) {
        if let crate::game::enemy_fire::WeaponPhase::Immediate {slot,frame}=phase {
            motion.for_enemy(id).enemy_weapon_shot(slot).map_or_else(
                || phase.clip_and_frame(), |clip|(clip.name.as_str(),frame))
        } else { phase.clip_and_frame() }
    } else if let Some(action) = brain.and_then(|brain| brain.pickup) {
        motion
            .for_enemy(id)
            .enemy_pickup(action.source_slot())
            .map_or(("STBY1", 0), |clip| (clip.name.as_str(), action.frame))
    } else if let Some(attack) = fighter.attack {
        (
            attack.clip.name(motion.for_enemy(id)),
            attack.frame as usize,
        )
    } else if let Some(animation) = equipment.and_then(|equipment| equipment.animation) {
        (animation.clip, animation.frame)
    } else if let Some(action) = equipment.and_then(|equipment| equipment.held_action) {
        (action.clip, action.frame)
    } else if let Some(brain) = brain {
        (brain.motion_clip(), brain.motion_frame)
    } else if let Some(reaction) = stride.and_then(|stride| stride.reaction) {
        (reaction.clip.name(), reaction.frame.saturating_sub(1))
    } else if let Some(jump) = stride.and_then(|stride| stride.jump) {
        ("JUMP1", jump.frame)
    } else if let Some(frame) = stride.and_then(|stride| stride.turn_frame) {
        (
            equipment.map_or("ROT1", |equipment| equipment.held_turn_clip(&items)),
            frame.saturating_sub(1),
        )
    } else if body.velocity.length_squared() > 0.001 {
        (
            if stride.is_some_and(|stride| stride.running) {
                equipment.map_or("RUN", |equipment| equipment.held_run_clip(&items))
            } else {
                equipment.map_or("WALK", |equipment| equipment.held_walk_clip(&items))
            },
            stride.map_or(run.ticks as usize, |stride| stride.frame),
        )
    } else {
        // PC 00438670 renders the frame preceding `next_frame`.
        // STBY1 starts at ADT frame zero whenever Hawk returns to idle;
        // a global stage tick would jump into the middle of that clip.
        let held_idle=if let Some(equipment)=equipment{
            match equipment.idle_action(items,motion){Ok(action)=>action.clip,Err(error)=>{
                error!("selected equipment idle pose: {error}");
                return previous.cloned().unwrap_or_else(||SimulationPose{clip:CharacterAssets::idle_clip(id).into(),frame:0,vertical_root:None,local_forward_offset:None});
            }}
        }else{"STBY1"};
        let idle_frame = if stride.is_some() && previous.is_some_and(|pose| pose.clip == held_idle)
        {
            stride
                .and_then(|stride| stride.stand_frame)
                .map_or(0, |cursor| {
                    if cursor == 0 {
                        art.clip(id, held_idle)
                            .map_or(0, |clip| clip.frames.len().saturating_sub(1))
                    } else {
                        cursor - 1
                    }
                })
        } else {
            0
        };
        (held_idle, idle_frame)
    };
    // A null PC action slot retains the last decoded pose. This state is
    // independent of render frequency and remains valid without a mesh.
    if reaction.is_some_and(|reaction| {
        motion
            .for_enemy(id)
            .enemy_reaction_name(reaction.clip)
            .is_none()
    }) {
        return previous.cloned().unwrap_or_else(|| SimulationPose {
            clip: CharacterAssets::idle_clip(id).to_owned(),
            frame: 0,
            vertical_root: None,
            local_forward_offset: None,
        });
    }
    //The player reaction enum stores logical source names. Resolve them
    //through the selected bank before testing availability (HIT1A/B -> HIT1).
    let desired = if stride.is_some() {
        motion.player_clip_name(desired).unwrap_or(desired)
    } else { desired };
    let desired = if art.clip(id, desired).is_ok() {
        desired
    } else {
        CharacterAssets::idle_clip(id)
    };
    let Ok(clip) = art.clip(id, desired) else {
        return previous.cloned().unwrap_or_else(|| SimulationPose {
            clip: desired.to_owned(),
            frame: 0,
            vertical_root: None,
            local_forward_offset: None,
        });
    };
    let frame = if death.is_some() || grapple.releases_to_world_motion(slot) || desired == "BSBRTH"
    {
        frame.min(clip.frames.len().saturating_sub(1))
    } else {
        frame % clip.frames.len().max(1)
    };
    SimulationPose {
        clip: desired.to_owned(),
        frame,
        vertical_root: startup.and_then(|action| {
            let action_clip = motion.for_enemy(id).startup_action(action.pose_slot)?;
            if desired != action_clip.name.as_str() { return None; }
            Some(action.vertical_root)
        }),
        local_forward_offset: None,
    }
}

///438670 selects the current actor's bank; NPCs retain the stage catalog.
#[derive(Debug)]
pub(crate) enum PoseMotionError {
    MissingStage,
    InvalidPlayerSlot,
    Motion(crate::player_motion::PlayerMotionError),
}
pub(crate) fn motion_for_pose_actor<'a>(
    primary:&'a MotionProfile,
    secondary:Option<&'a crate::player_motion::SecondaryPlayerMotion>,
    stage:Option<&crate::stage_catalog::StageId>,
    is_player:bool, slot:ActorSlot, character:CharacterId,
)->Result<&'a MotionProfile,PoseMotionError>{
    if !is_player{return Ok(primary)}
    let owner=crate::game::PlayerSlot::new(slot.0).map_err(|_|PoseMotionError::InvalidPlayerSlot)?;
    let stage=stage.ok_or(PoseMotionError::MissingStage)?;
    crate::player_motion::motion_for_player(primary,secondary,stage,owner,slot,character)
        .map_err(PoseMotionError::Motion)
}

/// Per-actor animation inputs shared by fixed sampling and rendering.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct PoseMotionParams<'w> {
    primary: Res<'w, MotionProfile>,
    secondary: Option<Res<'w, crate::player_motion::SecondaryPlayerMotion>>,
    stage: Option<Res<'w, crate::content::StageBlueprint>>,
}
impl PoseMotionParams<'_> {
    /// Stage NPC data remains independent of the selected player banks.
    pub(crate) fn npc_catalog(&self) -> &MotionProfile { &self.primary }
    pub(crate) fn for_actor(&self, is_player: bool, slot: ActorSlot, character: CharacterId)
        -> Result<&MotionProfile, PoseMotionError>
    {
        motion_for_pose_actor(&self.primary, self.secondary.as_deref(),
            self.stage.as_deref().map(|stage| &stage.stage_id), is_player, slot, character)
    }
}

pub(crate) fn sample_simulation_poses(
    mut commands: Commands,
    art: Res<CharacterAssets>,
    motion: PoseMotionParams,
    run: Res<StageRun>,
    items: Res<WorldItems>,
    grapple: Res<PlayerGrapple>,
    enemy_grab: Res<super::game::enemy_grab::EnemyGrab>,
    mut fighters: Query<
        (
            Entity,
            &ActorSlot,
            Has<crate::game::Player>,
            &CharacterId,
            &Fighter,
            &Body,
            Option<&PlayerStride>,
            Option<&PlayerEquipment>,
            Option<&EnemyBrain>,
            Option<&EnemyStartupAction>,
            Option<&EnemyReaction>,
            Option<&EnemyDeath>,
            Option<&Stage13Drop>,
            Option<&MountedRider>,
            (Option<&crate::source_action_playback::SourceActionPlayback>,
             Option<&super::game::scripted_movement_owner::ScriptedActorPlayback>,
             Option<&mut SimulationPose>,Option<&super::game::player_action_completion::PlayerActionCompletion>),
        ),
        Without<VehicleBrain>,
    >,
) {
    for (
        entity,
        slot,
        is_player,
        id,
        fighter,
        body,
        stride,
        equipment,
        brain,
        startup,
        reaction,
        death,
        drop,
        mounted,
        (playback,scripted,mut previous,completion),
    ) in &mut fighters
    {
        if is_player&&scripted.is_none()&&playback.is_none(){
            match super::game::player_action_completion::preserves_decoded(completion,*slot){
                Ok(true)=>{if previous.is_none(){error!("completed player lacks prior decoded pose");}continue;},
                Ok(false)=>{},Err(error)=>{error!("completed player pose: {error}");continue;}
            }
        }
        let mut selected = if let Some(pose)=scripted.and_then(|p|p.pose()).or_else(||playback.and_then(|p|p.pose())) {
            pose.clone()
        }else{
            let selected_motion=match motion.for_actor(is_player, *slot, *id){
                Ok(profile)=>profile,
                Err(error)=>{error!("pose motion slot{} {id:?}: {error:?}",slot.0);continue;}
            };
            select_simulation_pose(
            &art,
            selected_motion,
            &run,
            &items,
            &grapple,
            *slot,
            *id,
            fighter,
            body,
            stride,
            equipment,
            brain,
            startup,
            reaction,
            death,
            drop,
            mounted,
            previous.as_deref(),
        )};
        // A newly applied hit/death supersedes the paired pose immediately.
        if (fighter.health > 0 || slot.0 == 0) && reaction.is_none()
            && stride.is_none_or(|stride| stride.reaction.is_none()) {
            if let Some(pose) = enemy_grab.pose_for_character(*slot, &art,*id) { selected = pose; }
        }
        if let Some(previous) = previous.as_deref_mut() {
            *previous = selected;
        } else {
            commands.entity(entity).insert(selected);
        }
    }
}



//An explicit fixed-width wire index, independent of the host usize width.
mod checkpoint_frame {
    pub(super) fn required_option<'de, D: serde::Deserializer<'de>, T: serde::Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
        <Option<T> as serde::Deserialize>::deserialize(d)
    }
    use serde::{Deserialize, Serializer, Deserializer};
    pub(super) fn serialize<S: Serializer>(frame: &usize, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u64(u64::try_from(*frame).map_err(serde::ser::Error::custom)?)
    }
    pub(super) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<usize, D::Error> {
        usize::try_from(u64::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}


