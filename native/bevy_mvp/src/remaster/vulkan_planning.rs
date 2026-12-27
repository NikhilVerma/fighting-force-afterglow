//! Native Vulkan planner bridge. Inventory, collision and animation stay in
//! their existing Bevy services; the recovered planner chooses the behavior.
use crate::actor_contact_history::ActorContactHistory;
use crate::{
    character_visual::CharacterAssets,
    content::CharacterId,
    game::enemy_targeting::{EnemyTarget, EnemyTargetCatalog},
    game::world_items::{EnemyEquipment, WorldItems},
    source_action_playback::SourceActionPlayback,
    world_collision::FixedPoint,
};
use bevy::prelude::Component;
use fighting_force_pc_core::{
    pc_collision::RuntimeShape,
    pc_collision_math::approximate_distance,
    pc_enemy_movement::{self, MovementInput, NearbyActor},
    pc_enemy_target::{occupied_target, ActorClaim, PlayerTarget},
    pc_vulkan_planner::{self, Approach, PlannerHost, Target},
};

#[derive(Component, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct VulkanPlanningState {
    #[serde(deserialize_with="checkpoint::required_option")]
    pub target: Option<EnemyTarget>,
    pub secondary_claim: bool,
    #[serde(with="checkpoint::index")]
    pub selector: usize,
    pub default_action: i32,
    pub approach_action: i32,
    pub next_attack_at: i32,
    pub avoidance_until: i32,
    pub avoidance_marker: i32,
    /// Consumed by the shared close-combat join in the same actor update.
    pub close_attack_pending: bool,
}
pub(crate) struct PlanningInputs<'a> {
    pub art: &'a CharacterAssets,
    pub catalog: &'a EnemyTargetCatalog,
    pub items: &'a WorldItems,
    pub equipment: &'a EnemyEquipment,
    pub shapes: &'a [RuntimeShape],
    pub players: &'a [PlayerTarget],
    pub claims: &'a [ActorClaim; 6],
    pub neighbors: &'a [NearbyActor; 6],
    pub executable: &'a [u8],
    pub slot: u8,
    pub position: FixedPoint,
    pub tick: i32,
    pub claim_limit: i32,
    pub run_available: bool,
}
pub(crate) struct PlanOutput {
    pub sounds: Vec<(i32, i32, i32)>,
    pub oriented_face: Option<u8>,
}
struct NativeHost<'a,'actor> {
    input: PlanningInputs<'a>,
    state: &'actor mut VulkanPlanningState,
    playback: &'actor mut SourceActionPlayback,
    runtime: &'actor mut crate::vulkan_runtime::VulkanRuntime,
    contacts: &'actor mut ActorContactHistory,
    heading: &'actor mut u16,
    sounds: Vec<(i32, i32, i32)>,
    oriented_face: Option<u8>,
    error: Option<String>,
}
impl NativeHost<'_,'_> {
    fn target_position(&self) -> Result<FixedPoint, String> {
        match self.state.target {
            Some(EnemyTarget::Player(slot)) => self
                .input
                .players
                .get(usize::from(slot))
                .map(|p| FixedPoint {
                    x: p.x_fixed_16_16,
                    z: p.z_fixed_16_16,
                })
                .ok_or("Vulkan player target outside roster".into()),
            Some(EnemyTarget::Item(slot)) => self
                .input
                .items
                .slots
                .get(slot)
                .map(|i| i.position)
                .ok_or("Vulkan item target outside pool".into()),
            None => Err("Vulkan navigation without target".into()),
        }
    }
    fn select_action(&mut self, slot: i32) {
        if self.error.is_some() {
            return;
        }
        if let Err(error) = request_action(self.input.art, self.input.items,
            self.input.equipment, self.state, self.playback, self.runtime, self.contacts,
            self.input.tick, slot) {
            self.error = Some(error);
        }
    }
}
impl PlannerHost for NativeHost<'_,'_> {
    fn sound(&mut self, id: i32, volume: i32, pitch: i32) {
        self.sounds.push((id, volume, pitch));
    }
    fn current_action(&mut self) -> i32 {
        fighting_force_pc_core::pc_enemy_attack::effective_slot(
            self.playback.action(),
            self.state.default_action,
            self.state.approach_action,
        )
    }
    fn refresh_target(&mut self) -> Target {
        let chosen = self.input.catalog.choose(
            self.input.executable,
            50,
            self.state.selector,
            self.input.slot,
            [self.input.position.x, self.input.position.z],
            *self.heading,
            [self.input.equipment.left, self.input.equipment.right],
            self.input.players,
            self.input.claims,
            self.input.items,
        );
        let chosen = match chosen {
            Ok(v) => v,
            Err(e) => {
                self.error = Some(e);
                return Target::None;
            }
        };
        self.state.target = chosen;
        match chosen {
            None => Target::None,
            Some(EnemyTarget::Item(_)) => {
                self.state.secondary_claim = false;
                Target::Item
            }
            Some(EnemyTarget::Player(slot)) => {
                self.state.secondary_claim = occupied_target(
                    i32::from(self.input.slot),
                    i32::from(slot),
                    self.input.claim_limit,
                    self.input.claims,
                ) != -1;
                if self.state.secondary_claim {
                    Target::Partner
                } else {
                    Target::Player
                }
            }
        }
    }
    fn navigate(&mut self, approach: Approach) -> bool {
        if self.error.is_some() {
            return false;
        }
        let target = match self.target_position() {
            Ok(v) => v,
            Err(e) => {
                self.error = Some(e);
                return false;
            }
        };
        let (mode, index) = match self.state.target {
            Some(EnemyTarget::Player(slot)) => (
                if self.state.secondary_claim { 2 } else { 1 },
                i32::from(slot),
            ),
            Some(EnemyTarget::Item(slot)) => (4, slot as i32),
            None => unreachable!(),
        };
        let route_flags = match approach {
            Approach::Player => 0x101,
            Approach::ArmedPlayer => 0x105,
            Approach::Partner => 0x106,
            Approach::Item => 0x100,
        };
        let input = MovementInput {
            character_type: 50,
            x_fixed_16_16: self.input.position.x,
            z_fixed_16_16: self.input.position.z,
            target_x_fixed_16_16: target.x,
            target_z_fixed_16_16: target.z,
            heading: *self.heading as i16,
            current_slot: self.playback.action(),
            slot_variant: self.state.default_action,
            frame: if self.playback.finished() { -1 } else { 0 },
            desired_slot: self.state.approach_action,
            target_mode: mode,
            target_index: index,
            flags: route_flags,
            tick: self.input.tick,
            timer_b0: self.state.next_attack_at,
            timer_d0: self.state.avoidance_until,
            marker_d4: self.state.avoidance_marker,
            run_slot_available: self.input.run_available,
        };
        match pc_enemy_movement::plan_with_actors(
            self.input.executable,
            input,
            self.input.shapes,
            usize::from(self.input.slot),
            self.input.neighbors,
        ) {
            Ok(decision) => {
                *self.heading = decision.heading as u16;
                self.oriented_face = decision.oriented_face.or(self.oriented_face);
                if let Some(slot) = decision.requested_slot {
                    self.select_action(slot);
                }
                decision.return_code != 0
            }
            Err(e) => {
                self.error = Some(e);
                false
            }
        }
    }
    fn default_action(&self) -> i32 {
        self.state.default_action
    }
    fn finished(&self) -> bool {
        self.playback.finished()
    }
    fn select(&mut self, slot: i32) {
        self.select_action(slot);
    }
    fn held_model(&self) -> Option<i32> {
        [self.input.equipment.right, self.input.equipment.left]
            .into_iter()
            .flatten()
            .filter_map(|slot| self.input.items.slots.get(slot))
            .map(|i| i.model_id)
            .find(|&model| model != -1)
    }
    fn target_item_model(&self) -> i32 {
        match self.state.target {
            Some(EnemyTarget::Item(slot)) => {
                self.input.items.slots.get(slot).map_or(-1, |i| i.model_id)
            }
            _ => -1,
        }
    }
    fn player_distance(&mut self) -> i32 {
        match self.target_position() {
            Ok(p) => approximate_distance(
                self.input.position.x >> 16,
                self.input.position.z >> 16,
                p.x >> 16,
                p.z >> 16,
            ),
            Err(e) => {
                self.error = Some(e);
                0
            }
        }
    }
    fn finish_attack(&mut self) {
        self.state.close_attack_pending = true;
    }
}
/// Planner callbacks borrow the live actor owners. Accepted selections clear
/// the same contact history immediately; no stale actor copy is restored.
pub(crate) fn plan(
    state: &mut VulkanPlanningState,
    playback: &mut SourceActionPlayback,
    runtime: &mut crate::vulkan_runtime::VulkanRuntime,
    contacts: &mut ActorContactHistory,
    heading: &mut u16,
    input: PlanningInputs<'_>,
) -> Result<PlanOutput, String> {
    let event = playback.events() & 0x4000 != 0;
    let mut host = NativeHost {
        input,
        state, playback, runtime, contacts, heading,
        sounds: Vec::new(),
        oriented_face: None,
        error: None,
    };
    pc_vulkan_planner::plan(event, &mut host);
    if let Some(error) = host.error {
        return Err(error);
    }
    Ok(PlanOutput {
        sounds: host.sounds,
        oriented_face: host.oriented_face,
    })
}

/// All planner requests go through source0042d970, including held-item
/// aliases, absent RUN fallback and sidestep locks. Direct selection bypasses
/// those rules and can restart an unfinished idle every update.
pub(crate) fn request_action(
    art: &CharacterAssets, items: &WorldItems, equipment: &EnemyEquipment,
    state: &mut VulkanPlanningState, playback: &mut SourceActionPlayback,
    runtime: &mut crate::vulkan_runtime::VulkanRuntime,
    contacts: &mut ActorContactHistory,
    tick: i32, slot: i32,
) -> Result<bool, String> {
    use fighting_force_pc_core::pc_actor_spawn::{AnimationRequest, decide_animation};
    let model = |index: Option<usize>| -> Result<Option<i32>, String> {
        let Some(index) = index else { return Ok(None) };
        let item = items.slots.get(index).ok_or("Vulkan held item outside pool")?;
        if item.model_id == -1 { return Err("Vulkan held alias points at a free item".into()); }
        Ok(Some(item.model_id))
    };
    let decision = decide_animation(AnimationRequest {
        character_type: 50, primary_item_id: model(equipment.left)?,
        secondary_item_id: model(equipment.right)?, current_slot: playback.action(),
        current_frame: if playback.finished() { -1 } else { 0 },
        base_slot: state.default_action, alternate_slot: state.approach_action,
        turn_lock_kind: state.avoidance_marker, turn_lock_expiry: state.avoidance_until,
    }, slot, tick, |slot| u16::try_from(slot).ok().is_some_and(|slot|
        art.bound_action_clip(CharacterId::Vulkan, slot).is_some()));
    let selected = if let Some(slot) = decision.selected_slot {
        runtime.select_action(art, playback,contacts,
            u16::try_from(slot).map_err(|_| "invalid Vulkan action")?)?
    } else { false };
    state.avoidance_marker = decision.turn_lock_kind;
    state.avoidance_until = decision.turn_lock_expiry;
    Ok(selected)
}

/// Successful00402fc0 scan's tail: cooldown then00434040. This is only
/// the post-hit route; ordinary planner close_attack_pending must still run
/// the full weapon/melee chooser instead of using this specialization.
pub(crate) fn finish_successful_contact(
    art: &CharacterAssets, executable: &[u8], items: &WorldItems,
    equipment: &EnemyEquipment, state: &mut VulkanPlanningState,
    playback: &mut SourceActionPlayback, runtime: &mut crate::vulkan_runtime::VulkanRuntime,
    contacts: &mut ActorContactHistory, heading: &mut u16,
    position: FixedPoint, target: FixedPoint, tick: i32,
) -> Result<(), String> {
    // With an unwrapped future deadline the source weapon/melee branches
    // cannot execute. Reject that unsupported clock boundary explicitly.
    let cooldown = tick.checked_add(80).ok_or("Vulkan contact clock overflow")?;
    let turned = fighting_force_pc_core::pc_enemy_target::turn_toward_target(
        executable, position.x, position.z, *heading as i16, target.x, target.z)?;
    // The shared weapon chooser returns before reading either hand on this
    // future-deadline route. Reuse its turn-error cooldown rule as well.
    let decision = fighting_force_pc_core::pc_enemy_weapon::choose(
        tick, cooldown, turned.angular_error, None, None);
    state.next_attack_at = decision.cooldown_until;
    //0042aa50 future-deadline branch compares the raw action, not its
    // canonical alias, before asking0042d970 to select the default.
    if playback.action() != state.default_action || playback.finished() {
        let default = state.default_action;
        request_action(art, items, equipment, state, playback, runtime, contacts, tick, default)?;
    }
    *heading = turned.heading_index as u16;
    Ok(())
}



#[path="vulkan_planning_checkpoint.rs"]
mod checkpoint;
