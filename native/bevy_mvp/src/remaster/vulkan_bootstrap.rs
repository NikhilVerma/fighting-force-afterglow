//! Dedicated source actor bootstrap. Typed spawn content and shared stage
//! audio are authoritative; no temporary source actor record is simulated.
use crate::actor_contact_history::ActorContactHistory;
use super::{
    enemy_targeting::EnemyTarget,
    world_items::{EnemyEquipment, WorldItems},
};
use crate::{
    character_visual::CharacterAssets,
    content::{CharacterId, SpawnBehavior},
    game_audio::SoundCueQueue,
    source_action_playback::SourceActionPlayback,
    vulkan_close_attack::CloseAttackState,
    vulkan_planning::{self, VulkanPlanningState},
    vulkan_runtime::VulkanRuntime,
};
use bevy::prelude::*;
use fighting_force_pc_core::{pc_actor_spawn, pc_vulkan_controller::AudioState};

///00432680 resets the shared source audio owners. This is stage lifetime
/// state, shared between dedicated actors, and belongs in gameplay snapshots.
#[derive(Resource, Clone, Debug, PartialEq, Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SharedStageAudio {
    #[serde(with="checkpoint::AudioValue")]
    pub(crate) audio: AudioState,
    #[serde(serialize_with="checkpoint::save_index",deserialize_with="checkpoint::load_index")]
    pub(crate) started_for: Option<usize>,
    ///33A41E1A0's actual shared departure-loop handle (C68A10).
    pub(crate) departing_truck_channel:i32,
}
impl Default for SharedStageAudio {
    fn default() -> Self {
        Self {
            audio: AudioState {
                engine: -1,
                intensity: -1,
                contact: -1,
                charge: -1,
            },
            started_for: None,
            departing_truck_channel:-1,
        }
    }
}
impl SharedStageAudio {
    ///Scene callbacks reuse the SAME stage audio channels, never mirrored
    ///into an object-local prediction of the playback return value.
    pub(crate) fn scene_channel(&self,kind:fighting_force_pc_core::pc_ambient_scene_callbacks::SharedChannel)->i32{
        use fighting_force_pc_core::pc_ambient_scene_callbacks::SharedChannel::*;
        match kind{PimpcarEngine=>self.audio.engine,PimpcarDrive=>self.audio.intensity,
            PimpcarSecondary=>self.audio.contact,DepartingTruck=>self.departing_truck_channel}
    }
    pub(crate) fn set_scene_channel(&mut self,kind:fighting_force_pc_core::pc_ambient_scene_callbacks::SharedChannel,value:i32){
        use fighting_force_pc_core::pc_ambient_scene_callbacks::SharedChannel::*;
        match kind{PimpcarEngine=>self.audio.engine=value,PimpcarDrive=>self.audio.intensity=value,
            PimpcarSecondary=>self.audio.contact=value,DepartingTruck=>self.departing_truck_channel=value}
    }
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
    ///00440750 stores the real synchronous play result, not an assumed
    ///successful handle or zero intensity. Callback supports oracle failures.
    pub(crate) fn start_with(&mut self, index: usize, mut play: impl FnMut(u32, u32, u32) -> i32) {
        for (ordinal, request) in fighting_force_pc_core::pc_stage_ambient_audio::startup(index)
            .into_iter()
            .enumerate()
        {
            let handle = play(request.id, request.volume, request.pitch);
            match (index, ordinal) {
                (2 | 16 | 17 | 21, 0) | (14 | 18 | 23, 0) | (20, 1) => self.audio.engine = handle,
                (14 | 18 | 23, 1) => self.audio.intensity = handle,
                _ => {}
            }
        }
        if index == 20 {
            self.audio.intensity = 0;
        }
        self.started_for = Some(index);
    }
    pub(crate) fn start(&mut self, index: usize, sounds: &mut SoundCueQueue) {
        self.start_with(index, |id, volume, pitch| {
            sounds.play(id as i32, volume as i32, pitch as i32)
        });
    }
    pub(crate) fn vulkan(&self) -> AudioState {
        self.audio.clone()
    }
    pub(crate) fn apply_vulkan(&mut self, audio: &AudioState) {
        self.audio = audio.clone();
    }
}

/// Inputs4cce0 writes after the common allocator; native callers retain the
/// exact content selector/target/action rather than reconstructing them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct VulkanSpawnSpec {
    pub behavior: SpawnBehavior,
    pub stage_index: usize,
    pub player_count: i32,
}
pub(crate) struct VulkanComponents {
    pub playback: SourceActionPlayback,
    pub runtime: VulkanRuntime,
    pub contacts:ActorContactHistory,
    pub planning: VulkanPlanningState,
    pub close: CloseAttackState,
    pub pose: crate::character_pose::SimulationPose,
}
impl VulkanSpawnSpec {
    pub(crate) fn build(
        self,
        art: &CharacterAssets,
        exe: &[u8],
        equipment: &EnemyEquipment,
        items: &WorldItems,
        audio: &SharedStageAudio,
    ) -> Result<VulkanComponents, String> {
        if audio.started_for != Some(self.stage_index) {
            return Err("Vulkan spawn precedes actual stage audio startup".into());
        }
        if !(1..=2).contains(&self.player_count) {
            return Err("native source spawn needs one or two players".into());
        }
        let selector = usize::try_from(self.behavior.profile_selector)
            .map_err(|_| "negative Vulkan source profile selector")?;
        let mut mode = i32::from(self.behavior.mode);
        let mut target = i32::from(self.behavior.target);
        if matches!(mode, 1 | 2) && target >= self.player_count {
            mode = 2;
            target = self.player_count - 1;
        }
        let retained_target = if target == -1 {
            None
        } else {
            Some(match mode {
                1 | 2 => EnemyTarget::Player(
                    u8::try_from(target).map_err(|_| "negative Vulkan player target")?,
                ),
                4 => EnemyTarget::Item(
                    usize::try_from(target).map_err(|_| "negative Vulkan item target")?,
                ),
                _ => {
                    return Err(
                        "Vulkan initial target mode has no typed native representation".into(),
                    );
                }
            })
        };
        let [default_action, approach_action] = pc_actor_spawn::default_action_slots(exe, 50)?;
        let mut playback = SourceActionPlayback::new(
            art,
            CharacterId::Vulkan,
            50,
            i32::try_from(self.stage_index).map_err(|_| "stage index outside source clock")?,
            0x45,
        )?;
        let mut runtime = VulkanRuntime::new(audio.vulkan());
        let mut contacts=ActorContactHistory::default();
        let mut planning = VulkanPlanningState {
            target: retained_target,
            secondary_claim: mode == 2,
            selector,
            default_action,
            approach_action,
            next_attack_at: 0,
            avoidance_until: 0,
            avoidance_marker: 0,
            close_attack_pending: false,
        };
        //Sparse source actions are allowed. Only the source inactive sentinel
        //cannot use an active dedicated controller without an explicit owner.
        let action = u16::try_from(self.behavior.action)
            .map_err(|_| "inactive Vulkan spawn requires inactive actor owner")?;
        vulkan_planning::request_action(
            art,
            items,
            equipment,
            &mut planning,
            &mut playback,
            &mut runtime,
            &mut contacts,
            0,
            i32::from(action),
        )?;
        //4cce0 builds the render pose then decodes the spawn frame. This
        //retains a preceding pose for null bindings instead of inventing one.
        playback.advance(art, CharacterId::Vulkan)?;
        let pose = playback
            .pose()
            .cloned()
            .ok_or("Vulkan spawn has no decoded source pose")?;
        Ok(VulkanComponents {
            playback,
            runtime,
            contacts,
            planning,
            close: CloseAttackState::default(),
            pose,
        })
    }
}
/// Queue after the ordinary actor/equipment allocation commands. The closure
///reads actual stage-owned resources after startup rather than capturing a
///fabricated audio seed before the stage ambient callback has run.
pub(crate) fn queue_install(
    commands: &mut Commands,
    entity: Entity,
    behavior: SpawnBehavior,
    stage_index: usize,
) {
    commands.queue(move |world: &mut World| {
        let player_count = world
            .query_filtered::<Entity, With<super::Player>>()
            .iter(world)
            .count() as i32;
        let spec = VulkanSpawnSpec {
            behavior,
            stage_index,
            player_count,
        };
        let result = (|| {
            let art = world
                .get_resource::<CharacterAssets>()
                .ok_or("Vulkan spawn lacks CharacterAssets")?;
            let collision = world
                .get_resource::<crate::world_collision::WorldCollision>()
                .ok_or("Vulkan spawn lacks executable boundary")?;
            let items = world
                .get_resource::<WorldItems>()
                .ok_or("Vulkan spawn lacks shared items")?;
            let equipment = world
                .get::<EnemyEquipment>(entity)
                .ok_or("Vulkan spawn lacks allocated equipment")?;
            let audio = world
                .get_resource::<SharedStageAudio>()
                .ok_or("Vulkan spawn lacks shared stage audio")?;
            if world
                .get_resource::<crate::vulkan_close_attack::CloseAttackTables>()
                .is_none()
            {
                return Err("Vulkan spawn lacks actual stage melee tables".into());
            }
            spec.build(art, collision.executable(), equipment, items, audio)
        })();
        match result {
            Ok(parts) => {
                world
                    .entity_mut(entity)
                    .insert((
                        parts.playback,
                        parts.runtime,
                        parts.contacts,
                        parts.planning,
                        parts.close,
                        parts.pose,
                    ))
                    .remove::<super::EnemyStartupAction>();
            }
            Err(error) => {
                error!("native Vulkan bootstrap failed: {error}");
                if let Some(slot) = world.get::<super::ActorSlot>(entity).copied() {
                    if let Some(mut slots) = world.get_resource_mut::<super::ActorSlots>() {
                        slots.release(slot);
                    }
                }
                if let Some(equipment) = world.get::<EnemyEquipment>(entity).copied() {
                    let Some(mut items) = world.get_resource_mut::<WorldItems>() else {
                        world.entity_mut(entity).despawn();
                        return;
                    };
                    for slot in [equipment.right, equipment.left].into_iter().flatten() {
                        if let Some(item) = items.slots.get_mut(slot) {
                            item.model_id = -1;
                            item.location = super::world_items::ItemLocation::Removed;
                            item.free_motion = None;
                            item.missile = None;
                            item.smoke = None;
                        }
                    }
                }
                world.entity_mut(entity).despawn();
            }
        }
    });
}



#[path="shared_stage_audio_checkpoint.rs"]
mod checkpoint;
