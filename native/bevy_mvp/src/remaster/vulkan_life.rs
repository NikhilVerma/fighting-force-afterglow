//! Native00438ef0 entry and004032a0 signed corpse age. Register as a child
//! of game so this service shares the existing inventory/score/slot owners.
use super::*;
use bevy::ecs::system::SystemParam;
use crate::vulkan_runtime::VulkanRuntime;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum LifeStep { Alive, Entered, Retained, Retired }

/// Call once after the alive contact scan00402fc0, engine/contact audio
/// and electrical flags/effects, BEFORE grace/events, defensive_response
///00435270 and action dispatch. Any result except Alive ends that actor callback.
/// Do not also call generic retire_defeated or33780 corpse-drop service.
#[derive(SystemParam)]
pub(super) struct VulkanLifeServices<'w,'s> {
    pub(super) frame_geometry:Option<Res<'w,super::cached_actor_geometry::ActorFrameGeometry>>,
    pub(super) commands:Commands<'w,'s>,
    pub(super) run:ResMut<'w,StageRun>,
    pub(super) lives:ResMut<'w,PlayerLives>,
    pub(super) combat:ResMut<'w,CombatDirector>,
    pub(super) sounds:ResMut<'w,SoundCueQueue>,
    pub(super) items:ResMut<'w,WorldItems>,
    pub(super) slots:ResMut<'w,ActorSlots>,
    pub(super) grapple:ResMut<'w,PlayerGrapple>,
    pub(super) enemy_grab:ResMut<'w,enemy_grab::EnemyGrab>,
}
fn advance_retired_age(age:&mut i8)->bool {
    *age=age.wrapping_add(1);
    *age>60
}

impl VulkanLifeServices<'_,'_> {
    pub(super) fn advance(
        &mut self,entity:Entity,slot:ActorSlot,character:CharacterId,
        body:&Body,brain:&EnemyBrain,pose:Option<&SimulationPose>,
        fighter:&mut Fighter,runtime:&mut VulkanRuntime,equipment:&mut EnemyEquipment,
        art:&CharacterAssets,camera:super::super::camera_heading::CameraPose,
    )->Result<LifeStep,String> {
        if runtime.death_age!=0 {
            if advance_retired_age(&mut runtime.death_age) {
                //004032a0 clears active/type directly, without00433780's drops.
                self.grapple.forget_actor(slot);
                self.slots.release(slot);
                self.commands.entity(entity).despawn();
                return Ok(LifeStep::Retired);
            }
            return Ok(LifeStep::Retained);
        }
        if fighter.health>0 {return Ok(LifeStep::Alive)}
        //Prepare transforms without consuming RNG or mutating owners. Source
        //effects below remain sound -> hands -> credit -> age/link writes.
        let points=if equipment.right.is_some()||equipment.left.is_some() {
            Some(if let Some(cache)=self.frame_geometry.as_deref(){let view=cache.view(entity,slot);[view.joint(art,3,camera)?,view.joint(art,2,camera)?]}else{dedicated_hand_release_points(art,character,
                pose.ok_or("dedicated death has no sampled pose")?,body,brain.heading_index,camera)?})
        } else {None};
        //004032a0 unlinks an actor-owned victim before00438ef0; the latter
        //also unlinks its holder. These native resources own both directions.
        if self.enemy_grab.pair_for_holder(slot).is_some() {
            self.enemy_grab.forget_holder(slot);
        }
        if self.grapple.active_for(crate::game::PlayerSlot::FIRST).is_some_and(|pair|pair.slot==slot) {
            self.grapple.clear_active_for(crate::game::PlayerSlot::FIRST);
        }
        fighter.health=0;
        let sound=self.combat.actor_death_sound(brain.source_type);
        self.sounds.push(sound.id as i32,sound.volume as i32,sound.pitch as i32);
        if let Some([right,left])=points {
            equipment.release_hands(&mut self.items,right,left)?;
        }
        //Actor slots0/1 do not enter the NPC age/accounting block in438ef0.
        if slot.0>1 {
            super::npc_death::credit_last_player(&mut self.lives,brain.source_type,fighter.last_damage_from);
            self.run.kills=self.run.kills.wrapping_add(1);
            runtime.death_age=1;
        }
        fighter.attack=None;
        Ok(LifeStep::Entered)
    }
}


