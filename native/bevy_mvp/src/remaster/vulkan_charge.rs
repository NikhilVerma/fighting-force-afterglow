//! Native moving-charge callback. The actor's ordinary root-motion
//! pass is later: source00403c10 adds charge motion during the controller,
//! before0043b000/00438670 applies carried roots and collision.
use crate::actor_contact_history::ActorContactHistory;
use crate::{
    character_visual::CharacterAssets, content::CharacterId, game::Body,
    source_action_playback::SourceActionPlayback, world_collision::FixedPoint,
};
use fighting_force_pc_core::{
    pc_collision_math::{self, enemy_angle_and_distance},
    pc_enemy_target::turn_toward_target,
    pc_vulkan_actions::{self, ChargeAim, ChargeRequest, ChargeState},
};

/// Returns whether the source charge-loop volume must be set to zero. The
/// caller owns that live audio channel; no replacement channel is fabricated.
pub(crate) fn advance(
    art: &CharacterAssets,
    exe: &[u8],
    body: &mut Body,
    heading: &mut u16,
    playback: &mut SourceActionPlayback,
    runtime: &mut crate::vulkan_runtime::VulkanRuntime,
    contacts: &mut ActorContactHistory,
    target: Option<(FixedPoint, crate::enemy_claims::ClaimMode)>,
) -> Result<bool, String> {
    let primary_target = target.filter(|(_,claim)| *claim == crate::enemy_claims::ClaimMode::Primary)
        .map(|(position,_)|position);
    let aim = if let Some(target) = primary_target {
        let turned = turn_toward_target(
            exe,
            body.source_position.x,
            body.source_position.z,
            *heading as i16,
            target.x,
            target.z,
        )?;
        let distance = enemy_angle_and_distance(
            exe,
            body.source_position.x >> 16,
            body.source_position.z >> 16,
            target.x >> 16,
            target.z >> 16,
        )?
        .approximate_distance;
        Some(ChargeAim {
            heading: turned.heading_index,
            distance,
            sine: pc_collision_math::sin(exe, turned.heading_index as usize)? as i16,
            cosine: pc_collision_math::cos(exe, turned.heading_index as usize)? as i16,
        })
    } else {
        None
    };
    let mut state = ChargeState {
        position: [body.source_position.x, 0, body.source_position.z],
        heading: *heading as i16,
        finished: playback.finished(),
        has_player_target: aim.is_some(),
    };
    let mut mute = false;
    let mut selected = None;
    pc_vulkan_actions::charge_tick(
        &mut state,
        || aim.expect("targeted charge has aim"),
        |request| match request {
            ChargeRequest::MuteLoop => mute = true,
            ChargeRequest::Select(slot) => selected = Some(slot),
        },
    );
    // Validate selection before committing any world/heading change.
    if let Some(slot) = selected {
        runtime.select_action(art, playback,contacts, slot as u16)?;
    }
    body.source_position = FixedPoint {
        x: state.position[0],
        z: state.position[2],
    };
    body.position = body.source_position.world();
    *heading = state.heading as u16;
    Ok(mute)
}


