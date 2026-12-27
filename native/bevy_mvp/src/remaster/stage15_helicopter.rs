//!0040B320 on the sparse scene's actual helicopter, sharing sequence targets.
use super::*;
use fighting_force_pc_core::{
    pc_stage15_helicopter as core,
    pc_vehicle_audio::{ListenerPose, VehicleAudioCommand, spatialize_vehicle_loop},
};
struct Audio<'a> {
    exe: &'a [u8],
    listener: ListenerPose,
    sounds: &'a mut SoundCueQueue,
}
impl core::Audio for Audio<'_> {
    fn start(&mut self) -> Result<i32, String> {
        Ok(self.sounds.play(0xd7, 0, 0x1800))
    }
    fn update(
        &mut self,
        row: &mut fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject,
    ) -> Result<(), String> {
        let (v, pan) =
            spatialize_vehicle_loop(self.exe, self.listener, row.position.x, row.position.z)?;
        let handle = i32::from(row.initializer.at_1e) - 1;
        self.sounds
            .push_vehicle_command(VehicleAudioCommand::UpdateChannel {
                handle,
                volume: v.saturating_add(160).min(255),
                pan,
            });
        self.sounds
            .push_vehicle_command(VehicleAudioCommand::SetChannelFrequency {
                handle,
                frequency: (i32::from(row.initializer.at_18) * 2 + 0x1800) as u32,
            });
        Ok(())
    }
    fn stop(&mut self, handle: i32) -> Result<(), String> {
        self.sounds
            .push_vehicle_command(VehicleAudioCommand::StopChannel { handle });
        Ok(())
    }
}
pub(crate) fn validate(world: &World, slot: usize) -> Result<(), String> {
    let row = world
        .get_resource::<static_scene_rows::StaticSceneRows>()
        .and_then(|s| s.row(slot))
        .ok_or("office helicopter actual sparse row absent")?;
    if fighting_force_pc_core::pc_item_update_registry::callback_address(row.model_id)?
        != Some(0x40b320)
    {
        return Err("office helicopter live callback differs".into());
    }
    if !world.contains_resource::<StageRun>()
        || !world.contains_resource::<CameraHeading>()
        || !world.contains_resource::<SoundCueQueue>()
        || !world.contains_resource::<crate::world_collision::WorldCollision>()
    {
        return Err("office helicopter actual target/camera/audio/executable owner absent".into());
    }
    Ok(())
}
pub(crate) fn advance(world: &mut World, slot: usize) -> Result<(), String> {
    validate(world, slot)?;
    let exe = world
        .resource::<crate::world_collision::WorldCollision>()
        .executable_handle();
    let pose = world.resource::<CameraHeading>().pose();
    let listener = ListenerPose {
        x: pose.offset[0],
        z: pose.offset[2],
        heading: pose.yaw as u16,
    };
    world.resource_scope(|world, mut rows: Mut<static_scene_rows::StaticSceneRows>| {
        world.resource_scope(|world, mut run: Mut<StageRun>| {
            let tick = run.ticks.wrapping_add(1) as i32;
            let target = &mut run.scripted_sequence.state.flight_target;
            let mut sounds = world.resource_mut::<SoundCueQueue>();
            let row = rows
                .row_mut(slot)
                .ok_or("office helicopter row disappeared")?;
            core::advance(
                &exe,
                row,
                target,
                tick,
                &mut Audio {
                    exe: &exe,
                    listener,
                    sounds: &mut sounds,
                },
            )
        })
    })
}
