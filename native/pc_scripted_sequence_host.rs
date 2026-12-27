//! Shared scripted-object owner. The world supplies objects in source pool order;
//! actor, audio and render services stay outside this sequence state machine.
use crate::{
    pc_helicopter_flight::{self, FlightResponse, ScriptObjectCollision},
    pc_ordered_stage_map::OrderedMapInit,
    pc_rng_stream::RandomWordSource,
    pc_scene_static_initializer::SourceSceneObject,
    pc_scripted_object_commands::SequenceSound,
    pc_scripted_sequence::{ScriptedSequenceState, SequenceCommand},
    pc_vehicle_audio::{ListenerPose, VehicleAudioCommand},
};

#[derive(Clone, Debug, Default)]
pub struct ScriptedSequenceHost {
    pub state: ScriptedSequenceState,
    pub flight_response: FlightResponse,
    pub army_truck: Option<usize>,
    pub helicopter: Option<usize>,
}

/// Services execute synchronously at the original callback boundary. A contact
/// can change actor state/RNG before the next source object is advanced.
pub trait SequenceServices {
    ///Source409750 writes the retained truck model and its first collider
    ///BEFORE audio/flight. Publish those exact writes to existing world owners.
    fn retired_object(&mut self,object_index:usize,collision_index:usize)->Result<(),String>;
    fn audio(&mut self, command: VehicleAudioCommand) -> Result<(), String>;
    fn contact(
        &mut self,
        object_index: usize,
        pose: SourceSceneObject,
        particles: &mut crate::pc_impact_effects::ImpactParticlePool,
        random: &mut dyn RandomWordSource,
    ) -> Result<(), String>;
}

impl ScriptedSequenceHost {
    pub fn from_initialized(initial: &OrderedMapInit) -> Result<Self, String> {
        for (slot, model) in [
            (initial.army_truck_slot, 0x30d),
            (initial.helicopter_slot, 0x155),
        ] {
            if let Some(slot) = slot {
                if initial.objects.get(slot).map(|o| o.model_id) != Some(model) {
                    return Err(format!(
                        "sequence object {slot} does not match model {model:#x}"
                    ));
                }
            }
        }
        Ok(Self {
            army_truck: initial.army_truck_slot,
            helicopter: initial.helicopter_slot,
            ..Self::default()
        })
    }

    pub fn command(
        &mut self,
        command: SequenceCommand,
        objects: &mut [SourceSceneObject],
    ) -> Result<Vec<SequenceSound>, String> {
        self.state.apply(command, objects, self.helicopter)
    }

    /// Call at 0043b770's timer boundary, before the ordered object walk.
    pub fn begin_frame(&mut self) {
        self.state.advance_timer();
    }

    /// Dispatch one object during the shared ordered walk, not in a separate
    /// unordered pass. False means this model belongs to another callback owner.
    /// Caller owns rollback if an external service cannot complete a contact.
    pub fn advance_object(
        &mut self,
        exe: &[u8],
        objects: &mut [SourceSceneObject],
        collisions: &mut [ScriptObjectCollision],
        slot: usize,
        stage_index: i32,
        listener: ListenerPose,
        particles: &mut crate::pc_impact_effects::ImpactParticlePool,
        random: &mut dyn RandomWordSource,
        services: &mut dyn SequenceServices,
    ) -> Result<bool, String> {
        let model = objects
            .get(slot)
            .ok_or("sequence object slot outside pool")?
            .model_id;
        match model {
            0x30d => {
                let result = crate::pc_scripted_truck::advance_departure(
                    exe,
                    &mut objects[slot],
                    &mut self.state,
                )?;
                if result.braking_dust {
                    crate::pc_scripted_truck::spawn_braking_dust(
                        exe,
                        &objects[slot],
                        &mut particles.records,
                        random,
                    )?;
                }
                if let Some(pose) = result.contact_pose {
                    services.contact(slot, pose, particles, random)?;
                }
            }
            0x30e => crate::pc_scripted_truck::advance_wreck(exe, &mut objects[slot])?,
            0x155 => {
                if let Some(collision)=pc_helicopter_flight::retire_army_truck(
                    objects,collisions,self.army_truck,&self.state,stage_index,
                )?{
                    services.retired_object(self.army_truck.ok_or("retired truck owner absent")?,collision)?;
                }
                services.audio(crate::pc_helicopter_audio::update_loop(
                    exe,
                    listener,
                    &mut objects[slot],
                )?)?;
                // Resolve the pre-movement contact before committing flight. The
                // flight computation itself does not consume RNG or actor state.
                let mut next = objects[slot];
                let mut sequence = self.state;
                let mut response = self.flight_response;
                let contact = pc_helicopter_flight::advance(
                    exe,
                    &mut next,
                    &mut sequence,
                    &mut response,
                    stage_index,
                )?;
                if let Some(request) = contact {
                    let collision = collisions
                        .iter_mut()
                        .find(|row| row.object_index == slot)
                        .ok_or("sequence helicopter has no registered collision")?;
                    collision.collision_gate = if request.enabled { 3 } else { 0 };
                    if request.enabled {
                        services.contact(slot, request.pose, particles, random)?;
                    }
                }
                objects[slot] = next;
                self.state = sequence;
                self.flight_response = response;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}
