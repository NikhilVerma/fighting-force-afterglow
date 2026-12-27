//! Native port for the recovered Vulkan controller's ordered audio services.
//! Channel handles are source sound IDs (00442600), already supported by
//! the shared mixer and its checkpoint/loop restoration.
use crate::game_audio::SoundCueQueue;
use fighting_force_pc_core::pc_vulkan_controller::AudioHost;
pub(crate) struct AudioQueueHost<'a>(pub &'a mut SoundCueQueue);
impl AudioHost for AudioQueueHost<'_> {
    fn play(&mut self, id: i32, volume: i32, pitch: i32) -> i32 {
        self.0.push(id, volume, pitch);
        id
    }
    fn pitch(&mut self, channel: i32, pitch: i32) {
        self.0.set_frequency(channel, pitch);
    }
    fn volume(&mut self, channel: i32, volume: i32) {
        self.0.set_volume(channel, volume);
    }
}

