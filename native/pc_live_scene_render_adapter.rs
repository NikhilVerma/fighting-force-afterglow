//! Render-boundary adapter for a live PC stage snapshot.
//!
//! A scene packet belongs to the object slot whose original callback
//! submitted it. The callback's projection and face data remain inputs until
//! the matching native model projector is connected. This module preserves
//! the original shared polygon queue and depth sort across scenery and actors.

use crate::pc_actor_packets::{self, ActorDescriptor, LoadedActorFace};
use crate::pc_scene_frame::StageSceneFrame;
use crate::pc_screen_clip::{ClipViewport, ProjectedVertex};
use crate::pc_tl_draw_stream::TlDrawStream;
use std::collections::HashSet;

pub struct ScenePacketInput<'a> {
    pub slot: usize,
    pub faces: &'a [LoadedActorFace],
    pub projected: &'a [ProjectedVertex],
}

pub struct CharacterPacketInput<'a> {
    pub faces: &'a [LoadedActorFace],
    pub projected: &'a [ProjectedVertex],
}

/// Verify object provenance at PC `00443990`, then submit all visible scene
/// and character faces to the same PC polygon sort and flush functions.
pub fn append_scene_packets(
    stream: &mut TlDrawStream,
    frame: &StageSceneFrame,
    loaded_model_ids: &HashSet<i32>,
    scene: &[ScenePacketInput<'_>],
    characters: &[CharacterPacketInput<'_>],
    descriptors: &[ActorDescriptor],
    depth_bins: &[i16],
    viewport: ClipViewport,
) -> Result<(), String> {
    let dispatches = frame.dispatches(|id| loaded_model_ids.contains(&id));
    let mut last_dispatch = 0;
    let mut polygons = Vec::new();
    for (packet_index, packet) in scene.iter().enumerate() {
        let index = dispatches
            .iter()
            .position(|dispatch| dispatch.slot == packet.slot)
            .ok_or_else(|| format!(
                "scene packet {packet_index} came from undispatched slot {}",
                packet.slot
            ))?;
        if index < last_dispatch {
            return Err(format!(
                "scene packet {packet_index} reversed PC callback traversal at slot {}",
                packet.slot
            ));
        }
        last_dispatch = index;
        polygons.extend(pc_actor_packets::emit_actor_polygons(
            packet.faces,
            packet.projected,
            descriptors,
            viewport,
        ).map_err(str::to_string)?);
    }
    for character in characters {
        polygons.extend(pc_actor_packets::emit_actor_polygons(
            character.faces,
            character.projected,
            descriptors,
            viewport,
        ).map_err(str::to_string)?);
    }
    let ordered = pc_actor_packets::sort_actor_polygons(&polygons, depth_bins)
        .map_err(str::to_string)?;
    stream.scene(pc_actor_packets::flush_actor_polygons(&ordered, -1)
        .map_err(str::to_string)?);
    Ok(())
}
