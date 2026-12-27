//! Same-stack ordinary NPC firearm contacts through the shared40DE60 world.
//! These are actual borrowed actors/resources, not a second actor simulation.
use super::*;
use super::{scripted_npc_planner::{CloseWorld,ClosePlayer,CloseInputs,CloseServices},
    scripted_recovery::RecoveryActor,vulkan_outgoing::{self,OutgoingNpc,OutgoingPlayer,OutgoingServices,DedicatedNpcState}};

pub(super) struct ScriptedRayWorld<'a,'actors,'w,'s>{
    pub owner_entity:Entity,
    ///Actual pre-controller SimulationPose/cache, independent of live selection.
    pub cached_pose:Option<&'a SimulationPose>,
    pub geometry:super::cached_actor_geometry::GeometryView<'a>,
    pub frame_geometry:Option<&'a super::cached_actor_geometry::ActorFrameGeometry>,
    pub owner_feedback:&'a mut super::npc_hit_feedback::NpcHitFeedback,
    pub owner_pending:&'a mut super::npc_action_state::PendingNpcReaction,
    pub owner_death:Option<&'a mut EnemyDeath>,pub pending_death:&'a mut Option<EnemyDeath>,
    pub npcs:&'a mut [OutgoingNpc<'actors>],pub rules:&'a DamageRules,pub god_mode:bool,
    pub camera:&'a CameraHeading,pub collision:&'a mut WorldCollision,pub run:&'a mut StageRun,
    pub stage:&'a StageBlueprint,pub sequence:Option<&'a mut crate::scripted_object_runtime::SequenceObjects>,
    pub props:&'a mut Query<'w,'s,&'static mut Prop>,
    pub bikes:&'a mut Query<'w,'s,&'static mut BikeActor,Without<Enemy>>,
    pub commands:&'a mut Commands<'w,'s>,
    ///Source root/height/link selectors captured at the actor boundary. The
    ///shared contact world refreshes live action, health and XYZ per impact.
    pub ray_candidates:[fighting_force_pc_core::pc_item_projectile_selectors::ActorHitCandidate;8],
    pub impact_candidates:[fighting_force_pc_core::pc_item_projectile_impacts::ActorImpactCandidate;8],
}
impl CloseWorld for ScriptedRayWorld<'_,'_,'_,'_>{
    fn trace_ray(&mut self,a:&mut RecoveryActor<'_>,players:&mut super::ordinary_players::OrdinaryPlayers<'_>,i:&CloseInputs<'_>,
        s:&mut CloseServices<'_>,projectile:fighting_force_pc_core::pc_item_projectile::Projectile,
    )->Result<crate::vulkan_close_attack::RayResult,String>{
        let mut victims_players=players.outgoing(s.grapple,s.grab,i.art,s.items)?;
        let active=self.collision.active_shapes(self.run.exit_barrier_open(),self.run.section==StageSection::GateOpened,
            self.props.iter().map(|prop|(prop.collision_order,prop.collision_code)))?;
        let map_records=self.collision.projectile_records(&active);
        let character=a.animation.character()?;
        let owner=OutgoingNpc{elevation:a.elevation,contacts:a.contacts,entity:self.owner_entity,slot:a.slot,
            body:a.body,fighter:a.fighter,brain:a.brain,character,equipment:a.equipment,pose:self.cached_pose,
            reaction:None,startup:None,pending_reaction:Some(self.owner_pending),
            dedicated:Some(DedicatedNpcState::Scripted{playback:a.animation}),mounted:None,
            death:self.owner_death.as_deref_mut(),hit_feedback:Some(self.owner_feedback),pending_death:Some(self.pending_death)};
        let mut victims:Vec<_>=self.npcs.iter_mut().map(|npc|OutgoingNpc{
            elevation:&mut *npc.elevation,contacts:&mut *npc.contacts,entity:npc.entity,slot:npc.slot,body:npc.body,
            fighter:&mut *npc.fighter,brain:&mut *npc.brain,character:npc.character,equipment:&mut *npc.equipment,
            pose:npc.pose,reaction:npc.reaction.as_deref_mut(),startup:npc.startup,
            pending_reaction:npc.pending_reaction.as_deref_mut(),dedicated:npc.dedicated.as_mut().map(DedicatedNpcState::reborrow),
            mounted:npc.mounted,death:npc.death.as_deref_mut(),hit_feedback:npc.hit_feedback.as_deref_mut(),
            pending_death:npc.pending_death.as_deref_mut(),
        }).collect();
        let mut world=vulkan_outgoing::OutgoingWorld{owner,npcs:&mut victims,players:&mut victims_players,
            services:OutgoingServices{grapple:Some(s.grapple),frame_geometry:self.frame_geometry,art:i.art,exe:i.executable,rules:self.rules,camera:i.camera,
                items:s.items,effects:s.effects,combat:s.combat,sounds:s.sounds,god_mode:self.god_mode},
            camera:self.camera,map_records,ray_candidates:self.ray_candidates,impact_candidates:self.impact_candidates,
            commands:self.commands,enemy_grab:s.grab,bikes:self.bikes,
            map:vulkan_outgoing::NativeMap{collision:self.collision,stage:self.stage,run:self.run,props:self.props,
                sequence_objects:self.sequence.as_deref_mut()},tick:u64::try_from(i.tick).map_err(|_|"ordinary ray tick negative")?};
        world.trace_ray(projectile)
    }
}
