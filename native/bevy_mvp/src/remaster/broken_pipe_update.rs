//! Publish original broken-pipe motion through the existing physical Prop.
use super::{Prop, world_effects::WorldEffects};
use crate::{camera_heading::CameraPose, enemy_combat::CombatDirector, game_audio::SoundCueQueue};
use fighting_force_pc_core::{
    pc_broken_pipe::{self, BrokenPipe, PipeState, Runtime},
    pc_vehicle_audio::{ListenerPose, VehicleAudioCommand, spatialize_vehicle_loop},
};

struct Host<'a> {
    exe: &'a [u8],
    camera: CameraPose,
    combat: &'a mut CombatDirector,
    effects: &'a mut WorldEffects,
    sounds: &'a mut SoundCueQueue,
}

impl Runtime for Host<'_> {
    fn draw(&mut self) -> u32 {
        self.combat.shared_random_word()
    }

    fn start_loop(&mut self, id: i32, pitch: i32) -> u32 {
        self.sounds.play(id, 0, pitch) as u32
    }

    fn spatial(&mut self, point: [i32; 3]) -> Result<(u32, u32), String> {
        spatialize_vehicle_loop(
            self.exe,
            ListenerPose {
                x: self.camera.offset[0],
                z: self.camera.offset[2],
                heading: self.camera.yaw as u16,
            },
            point[0],
            point[2],
        )
    }

    fn update_loop(&mut self, handle: u32, volume: u32, pan: u32) {
        self.sounds
            .push_vehicle_command(VehicleAudioCommand::UpdateChannel {
                handle: handle as i32,
                volume,
                pan,
            });
    }

    fn steam(&mut self, model: i32, position: [i32; 3], phase: Option<i16>) {
        self.effects
            .spawn_pipe_steam(model, position, phase, self.combat);
    }
}

pub(super) fn advance(
    prop: &mut Prop,
    exe: &[u8],
    camera: CameraPose,
    tick: u32,
    effects: &mut WorldEffects,
    combat: &mut CombatDirector,
    sounds: &mut SoundCueQueue,
) -> Result<(), String> {
    let kind = BrokenPipe::from_model(prop.model_id).ok_or("broken pipe model not registered")?;
    let mut state = PipeState {
        position: [
            prop.source_position.x,
            prop.bounce_y_fixed,
            prop.source_position.z,
        ],
        pitch: prop.tilt_angle,
        impact_timer: prop.impact_ticks,
        // Same source +1E as the car alarm and frame channels. Its existing
        // checkpoint value continues to own the real logical mixer handle.
        channel: prop.car_alarm_sound,
    };
    pc_broken_pipe::advance(
        exe,
        kind,
        tick,
        &mut state,
        &mut Host {
            exe,
            camera,
            combat,
            effects,
            sounds,
        },
    )?;
    prop.bounce_y_fixed = state.position[1];
    prop.tilt_angle = state.pitch;
    prop.impact_ticks = state.impact_timer;
    prop.car_alarm_sound = state.channel;
    Ok(())
}
