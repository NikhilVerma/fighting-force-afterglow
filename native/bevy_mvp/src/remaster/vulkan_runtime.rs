//! Dedicated boss state not already owned by Fighter, animation playback,
//! planning or equipment. Stage bootstrap supplies the actual shared handles.
use crate::actor_contact_history::ActorContactHistory;
use bevy::prelude::Component;
use fighting_force_pc_core::pc_vulkan_controller::AudioState;

#[derive(Component, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct VulkanRuntime {
    pub flags: u32,
    pub joint_mask: u32,
    pub event_count: i16,
    /// Actor+aC starts at-1 in0042cab0; this counts successful ray fans.
    pub volley_hits: i32,
    pub death_age: i8,
    pub defense_ready_at: i32,
    #[serde(with="checkpoint::AudioValue")]
    pub audio: AudioState,
}
impl VulkanRuntime {
    ///00437a60 resets both actor+52 and+54 only on a real selection.
    pub(crate) fn select_action(
        &mut self, art: &crate::character_visual::CharacterAssets,
        playback: &mut crate::source_action_playback::SourceActionPlayback, contacts: &mut ActorContactHistory, slot: u16,
    ) -> Result<bool, String> {
        let selected = playback.select(art, crate::content::CharacterId::Vulkan, slot)?;
        contacts.clear_on_selection(selected);
        if selected { self.event_count = 0; }
        Ok(selected)
    }

    ///0042cab0 initializes the actor record, including+aC=-1. Audio globals are stage-owned and
    /// must not be replaced with an assumed -1 initialization here.
    pub(crate) fn new(audio: AudioState) -> Self {
        Self {
            flags: 0,
            joint_mask: 0,
            event_count: 0,
            volley_hits: -1,
            death_age: 0,
            defense_ready_at: 0,
            audio,
        }
    }
}

//Compatibility import retains the exact component type for old boss callers.
pub(crate) use crate::actor_contact_effect::ActorContactEffect as ElectricalContactState;



/// Source actor+62, cleared by0042b060. Keep it on the player and include it
/// in snapshots; a temporary local would discard the source state mutation.
#[derive(Component,Clone,Copy,Debug,Default,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(transparent)]
pub(super) struct PlayerContactCounter(pub i16);

#[path="vulkan_runtime_checkpoint.rs"]
mod checkpoint;
