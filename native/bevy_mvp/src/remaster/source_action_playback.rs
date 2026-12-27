//! Persistent source-action animation for actors with dedicated controllers.
//! The verified decoder stays at this boundary; controllers use named queries.
use crate::{
    character_pose::SimulationPose, character_visual::CharacterAssets, content::CharacterId,
};
use bevy::prelude::*;
use fighting_force_pc_core::pc_actor_animation::ActorAnimationState;

#[derive(Component, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SourceActionPlayback {
    #[serde(with = "AnimationCheckpoint")]
    state: ActorAnimationState,
    #[serde(deserialize_with = "required_checkpoint_option ")]
    pose: Option<SimulationPose>,
    actor_type: i16,
    stage_index: i32,
}
impl SourceActionPlayback {
    pub(crate) fn new(
        art: &CharacterAssets,
        id: CharacterId,
        actor_type: i16,
        stage_index: i32,
        slot: u16,
    ) -> Result<Self, String> {
        let mut playback = Self {
            state: ActorAnimationState {
                slot: -1,
                next_frame: -1,
                roots: [0; 3],
                events: 0,
                field_20: 0,
                field_52: 0,
                field_54: 0,
            },
            pose: None,
            actor_type,
            stage_index,
        };
        playback.select(art, id, slot)?;
        Ok(playback)
    }
    /// Boundary identity for source-derived dedicated actor motion.
    pub(crate) fn source_identity(&self) -> (i16, i32) {
        (self.actor_type, self.stage_index)
    }
    /// Actor+20 is a local-forward pose offset, not world height. Metadata
    /// bit0 accumulates the previous decoded forward root into this field.
    pub(crate) fn local_forward_offset(&self) -> i32 {
        self.state.field_20
    }
    pub(crate) fn accumulate_local_forward_root(&mut self, root: i32) {
        self.state.field_20 = self.state.field_20.wrapping_add(root);
        if let Some(pose) = &mut self.pose {
            pose.local_forward_offset = Some(self.state.field_20);
        }
    }

    ///433780's exhausted carried4D loop writes only actor.next_frame=0.
    ///Keep live events, roots, contact/event counters and cached pose intact.
    pub(crate) fn restart_finished_loop_without_reset(&mut self)->Result<(),String>{
        if !self.finished(){return Err("source loop restart requires an exhausted clip".into())}
        self.state.next_frame=0;Ok(())
    }

    ///Number of action-event callbacks since the last accepted selection.
    ///433780 increments the signed source short after invoking the callback,
    ///so a selection performed inside that callback resets this same owner.
    pub(crate) fn action_event_count(&self)->i16{self.state.field_54}
    pub(crate) fn increment_action_event_count(&mut self)->i16{
        self.state.field_54=self.state.field_54.wrapping_add(1);
        self.state.field_54
    }

    pub(crate) fn action(&self) -> i32 {
        self.state.slot
    }
    /// Source actor+4, including the exhausted -1 sentinel. Separation's
    /// falling-contact window reads this clock, not the displayed pose frame.
    pub(crate) fn next_frame(&self) -> i32 {
        self.state.next_frame
    }
    pub(crate) fn finished(&self) -> bool {
        self.state.next_frame == -1
    }
    pub(crate) fn events(&self) -> u16 {
        self.state.events as u16
    }
    pub(crate) fn roots(&self) -> [i32; 3] {
        self.state.roots
    }
    pub(crate) fn pose(&self) -> Option<&SimulationPose> {
        self.pose.as_ref()
    }
    pub(crate) fn select(
        &mut self,
        art: &CharacterAssets,
        id: CharacterId,
        slot: u16,
    ) -> Result<bool, String> {
        let clip = art.bound_action_clip(id, slot);
        if clip.is_some_and(|clip| clip.frames.is_empty()) {
            return Err(format!("{id:?} action {slot:#x} is empty"));
        }
        let selected = self.state.select_common_with_stage(
            clip,
            i32::from(slot),
            art.action_metadata(slot)?,
            self.actor_type,
            Some(self.stage_index),
        )?;
        if selected {
            if let Some(pose) = &mut self.pose {
                pose.vertical_root = Some(self.state.roots[0]);
                pose.local_forward_offset = Some(self.state.field_20);
            }
        }
        Ok(selected)
    }
    ///Raw4488F0 used by actual42CCE0 bootstrap and38670 decode stage.
    pub(crate) fn decode_for_late_motion(&mut self,art:&CharacterAssets,id:CharacterId)->Result<(),String>{
        let slot=u16::try_from(self.state.slot).map_err(|_|"invalid actor action")?;
        let Some(clip)=art.bound_action_clip(id,slot)else{self.state.next_frame=-1;return Ok(())};
        if self.finished(){return Ok(())}
        let frame=self.state.next_frame as usize;self.state.advance_raw(Some(clip))?;
        self.pose=Some(SimulationPose{clip:clip.name.clone(),frame,vertical_root:Some(self.state.roots[0]),local_forward_offset:Some(self.state.field_20)});Ok(())
    }
    ///42CCE0 invokes38610 after its initial raw decode, without38670's
    ///later held/metadata admission gates. This is not another decode.
    pub(crate) fn apply_primary_stage_height(&mut self){self.apply_normal_motion_stage_height();}
    ///38670's eligible normal-motion branch calls this AFTERdecode.
    pub(crate) fn apply_normal_motion_stage_height(&mut self){
        if self.state.slot==0x10d&&self.state.roots[0]<0{
            self.state.roots[0]=fighting_force_pc_core::pc_actor_animation::scaled_vertical_root(0x10d,self.state.roots[0],self.stage_index);
            if let Some(pose)=self.pose.as_mut(){pose.vertical_root=Some(self.state.roots[0]);}
        }
    }
    pub(crate) fn advance(&mut self, art: &CharacterAssets, id: CharacterId) -> Result<(), String> {
        let slot = u16::try_from(self.state.slot).map_err(|_| "invalid actor action")?;
        let Some(clip) = art.bound_action_clip(id, slot) else {
            // Source frame prefix exhausts null bindings without changing pose.
            self.state.next_frame = -1;
            return Ok(());
        };
        if self.finished() {
            return Ok(());
        }
        let frame = self.state.next_frame as usize;
        self.state
            .advance_with_stage(Some(clip), Some(self.stage_index))?;
        self.pose = Some(SimulationPose {
            clip: clip.name.clone(),
            frame,
            vertical_root: Some(self.state.roots[0]),
            local_forward_offset: Some(self.state.field_20),
        });
        Ok(())
    }
}
/// Runtime-owned Jet and Vulkan decode in the later ordered actor pass, after
/// their controllers and immediately before map/separation (0043b000 ->00438670).
pub(crate) fn advance_early_source_actions(
    art: Res<CharacterAssets>,
    mut actors: Query<(&CharacterId, &mut SourceActionPlayback), (Without<crate::vulkan_runtime::VulkanRuntime>, Without<crate::game::jet_native_controller::JetRuntime>)>,
) {
    for (id, mut playback) in &mut actors {
        if let Err(error) = playback.advance(&art, *id) {
            error!("source actor playback: {error}");
        }
    }
}

pub(crate) fn advance_source_actions(
    art: Res<CharacterAssets>,
    mut actors: Query<(&CharacterId, &mut SourceActionPlayback)>,
) {
    for (id, mut playback) in &mut actors {
        if let Err(error) = playback.advance(&art, *id) {
            error!("source actor playback: {error}");
        }
    }
}



///Only the complete mutable decoder cursor; action banks remain content services.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(remote = "ActorAnimationState", deny_unknown_fields)]
struct AnimationCheckpoint {
    slot: i32,
    next_frame: i32,
    roots: [i32; 3],
    events: i32,
    field_20: i32,
    field_52: i16,
    field_54: i16,
}


fn required_checkpoint_option<'de, D: serde::Deserializer<'de>, T: serde::Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    <Option<T> as serde::Deserialize>::deserialize(d)
}
