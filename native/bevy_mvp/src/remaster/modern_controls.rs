//! Modern controls are an input policy over the authored PC moves.
use crate::game::{PlayerIntents, PlayerSlot};

use bevy::prelude::*;
use super::{
    camera_heading::CameraHeading,
    character_visual::CharacterAssets,
    content::CharacterId,
    game::{ActorSlot,AttackClip, AttackKind, Body, Fighter, Player, PlayerStride},
    game::player_grapple::PlayerGrapple,
    game::world_items::PlayerEquipment,
    player_heading::PlayerHeading,
    player_life::PlayerLives,
    stage_flow::StageRun,
    telemetry::Telemetry,
};

/// The PC simulation clock stays independent of the rendering frame rate.
pub(crate) const SIMULATION_HZ: u64 = 30;
pub(crate) fn steps_for_ms(ms: u32) -> u64 {
    (u64::from(ms) * SIMULATION_HZ).div_ceil(1000)
}

#[derive(Resource, Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct ModernControlsSettings {
    pub enabled: bool,
    pub walk_speed_scale: f32,
    pub run_speed_scale: f32,
    pub action_buffer_ms: u32,
    pub animation_cancels: bool,
    pub hold_to_chain: bool,
    pub toggle_run: bool,
    pub precision_stick: bool,
    pub newest_direction: bool,
    pub separate_interact: bool,
    pub hit_grace_ms: u32,
    pub action_hints: bool,
}

impl From<&crate::user_settings::Settings> for ModernControlsSettings {
    fn from(s: &crate::user_settings::Settings) -> Self {
        Self {
            enabled: s.responsive_controls,
            walk_speed_scale: s.walk_scale,
            run_speed_scale: s.run_scale,
            action_buffer_ms: s.action_buffer_ms,
            animation_cancels: s.animation_cancels,
            hold_to_chain: s.hold_to_chain,
            toggle_run: s.toggle_run,
            precision_stick: s.precision_stick,
            newest_direction: s.newest_direction,
            separate_interact: s.separate_interact,
            hit_grace_ms: s.hit_grace_ms,
            action_hints: s.action_hints,
        }
    }
}

impl Default for ModernControlsSettings {
    fn default() -> Self {
        // Source comparisons opt into enhancements explicitly. The interactive
        // desktop uses the user's preferences, including their enabled flag.
        Self { enabled: false, ..Self::from(&crate::user_settings::Settings::default()) }
    }
}

impl ModernControlsSettings {
    /// Exclusive deadline relative to the upcoming fixed step. Zero disables
    /// retention only. A newly pressed key always gets its first chance.
    pub(crate) fn attack_steps(self) -> u64 {
        if self.enabled { steps_for_ms(self.action_buffer_ms).max(1) } else { 12 }
    }

    pub(crate) fn jump_steps(self) -> u64 {
        // Preserve the existing source comparison route's jump convention.
        if self.enabled { self.attack_steps() } else { 13 }
    }
}

#[derive(Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModernInputMemory {
    #[serde(with = "checkpoint::movement")]
    previous_movement: Vec2,
    #[serde(deserialize_with = "checkpoint::required_option")]
    changed_tick: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pending_turn: Option<recovery::PendingTurn>,
}

/// Actor-local optional-control memory. Solo callbacks explicitly use FIRST;
/// the plain value above remains the unchanged checkpoint payload.
#[derive(Resource, Default)]
pub(crate) struct PlayerModernInputMemories([ModernInputMemory; 2]);

impl PlayerModernInputMemories {
    pub(crate) fn get(&self, slot: PlayerSlot) -> &ModernInputMemory {
        &self.0[slot.index()]
    }

    pub(crate) fn get_mut(&mut self, slot: PlayerSlot) -> &mut ModernInputMemory {
        &mut self.0[slot.index()]
    }

    pub(crate) fn from_solo(memory: ModernInputMemory) -> Self {
        let mut memories = Self::default();
        *memories.get_mut(PlayerSlot::FIRST) = memory;
        memories
    }
}

#[path = "modern_recovery.rs"]
mod recovery;

// Only a new heading starts a turn. A thumb moving in or out along the
// same sector changes walk speed without restarting the animation.
fn direction(v: Vec2) -> (std::cmp::Ordering, std::cmp::Ordering) {
    let axis = |a: f32| (a > 0.0).cmp(&(a < 0.0));
    (axis(v.x), axis(v.y))
}

fn walk_strength(precision: bool, movement: Vec2) -> f32 {
    let amount = movement.length();
    if !precision || amount >= 1.0 - 4.0 * f32::EPSILON { 1.0 } else { amount }
}

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct ModernBeforeParams<'w, 's> {
    settings: Res<'w, ModernControlsSettings>,
    memories: ResMut<'w, PlayerModernInputMemories>,
    intents: Res<'w, PlayerIntents>,
    run: Res<'w, StageRun>,
    camera: Res<'w, CameraHeading>,
    lives: Res<'w, PlayerLives>,
    grapple: Res<'w, PlayerGrapple>,
    enemy_grab: Res<'w, super::game::enemy_grab::EnemyGrab>,
    art: Res<'w, CharacterAssets>,
    telemetry: ResMut<'w, Telemetry>,
    player: Query<'w, 's, (Entity,
        &'static CharacterId, &'static mut Fighter, &'static mut Body, &'static mut PlayerStride, &'static mut PlayerHeading,
        &'static mut PlayerEquipment,
    ), With<Player>>,
}
pub(crate) fn before_player(params:ModernBeforeParams<'_, '_>) {
    let mut actors=params.player.iter().map(|(entity,..)|entity);
    let subject=actors.next().filter(|_|actors.next().is_none());
    drop(actors);
    before_for(subject,params);
}

pub(crate) fn before_for(subject:Option<Entity>, params:ModernBeforeParams<'_, '_>) {
    before_for_owner(subject,PlayerSlot::FIRST,params);
}

pub(crate) fn before_for_owner(subject:Option<Entity>, owner:PlayerSlot, params:ModernBeforeParams<'_, '_>) {
    let ModernBeforeParams { settings, mut memories, intents, run, camera, lives, grapple, enemy_grab, art, mut telemetry, mut player } = params;
    let intent = intents.get(owner);
    let memory = memories.get_mut(owner);
    if !settings.enabled {
        *memory = default();
        return;
    }
    let movement = intent.movement;
    let previous = std::mem::replace(&mut memory.previous_movement, movement);
    let changed = direction(movement) != direction(previous);
    let pending = memory.pending_turn.take();
    let tick = run.ticks + 1;
    if changed {
        telemetry.record_event(tick, "modern_input_changed",
            &format!("from={previous:?} to={movement:?} player={}", owner.index()+1));
        memory.changed_tick = Some(tick);
    } else if pending.is_none() && (!settings.animation_cancels ||
        (!intent.queued_jump && intent.queued_attack.is_none())) {
        return;
    }
    let Some(subject) = subject else { return; };
    let Ok((_entity, character, mut fighter, mut body, mut stride, mut heading, mut equipment)) = player.get_mut(subject) else {
        return;
    };
    if lives.get(owner).is_dying() || fighter.health <= 0 || grapple.links(ActorSlot(owner.index() as u8)).holding.is_some()
        || enemy_grab.links(ActorSlot(owner.index() as u8)).held_by.is_some()
        || stride.reaction.is_some() || fighter.stagger > 0.0
        || stride.jump.is_some() || equipment.animation.is_some() || equipment.wrench.is_some()
    {
        return;
    }
    if fighter.attack.is_some() || equipment.held_action.is_some() {
        if !settings.animation_cancels { return; }
        let Some(strike) = recovery::ActiveStrike::current(&fighter, &equipment) else { return };
        let deferred = strike.resumes(pending, tick);
        let turn = movement != Vec2::ZERO && !intent.primary_held && (changed || deferred);
        let follow_up = strike.follow_up(intent, tick);
        if !turn && !follow_up { return; }
        match strike.phase(&art, *character) {
            Some(recovery::Phase::Recovery) => {}
            Some(recovery::Phase::Windup) if turn => {}
            Some(recovery::Phase::Contact) if turn => {
                // Keep this direction only while it is physically held on
                // this move. No timed action gets an extra tick of life.
                memory.pending_turn = Some(strike.defer(tick));
                return;
            }
            _ => return,
        }
        let event = if strike.held {
            equipment.held_action = None;
            "modern_cancel_held_melee"
        } else {
            fighter.attack = None;
            "modern_cancel_melee"
        };
        let reason = if follow_up { "action" } else if deferred { "deferred_turn" } else { "turn" };
        telemetry.record_event(tick, event, &format!("clip={} frame={} reason={reason} player={}",
            strike.clip, strike.frame, owner.index()+1));
    } else if !changed {
        return;
    }
    if stride.turn_frame.take().is_some() {
        telemetry.record_event(tick, "modern_cancel_turn", "ROT1");
    }
    stride.moving = false;
    stride.stand_frame = None;
    if movement == Vec2::ZERO {
        body.velocity = Vec2::ZERO;
    } else {
        heading.snap_camera_relative(movement, camera.current);
        fighter.facing = super::enemy_steering::facing(heading.index);
    }

}


#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct ModernAfterParams<'w, 's> {
    settings: Res<'w, ModernControlsSettings>,
    memories: ResMut<'w, PlayerModernInputMemories>,
    intents: Res<'w, PlayerIntents>,
    run: Res<'w, StageRun>,
    lives: Res<'w, PlayerLives>,
    grapple: Res<'w, PlayerGrapple>,
    enemy_grab: Res<'w, super::game::enemy_grab::EnemyGrab>,
    telemetry: ResMut<'w, Telemetry>,
    player: Query<'w, 's, (Entity,&'static Fighter, &'static mut Body, &'static PlayerStride, &'static PlayerEquipment), With<Player>>,
}
pub(crate) fn after_player(params:ModernAfterParams<'_, '_>) {
    let mut actors=params.player.iter().map(|(entity,..)|entity);
    let subject=actors.next().filter(|_|actors.next().is_none());
    drop(actors);
    after_for(subject,params);
}

pub(crate) fn after_for(subject:Option<Entity>, params:ModernAfterParams<'_, '_>) {
    after_for_owner(subject,PlayerSlot::FIRST,params);
}

pub(crate) fn after_for_owner(subject:Option<Entity>, owner:PlayerSlot, params:ModernAfterParams<'_, '_>) {
    let ModernAfterParams { settings, mut memories, intents, run, lives, grapple, enemy_grab, mut telemetry, mut player } = params;
    let intent = intents.get(owner);
    if !settings.enabled { return; }
    let memory = memories.get_mut(owner);
    let Some(subject) = subject else { return; };
    let Ok((_entity, fighter, mut body, stride, equipment)) = player.get_mut(subject) else { return };
    let free_locomotion = !lives.get(owner).is_dying() && fighter.health > 0 && grapple.links(ActorSlot(owner.index() as u8)).holding.is_none()
        && enemy_grab.links(ActorSlot(owner.index() as u8)).held_by.is_none()
        && fighter.attack.is_none() && stride.reaction.is_none()
        && stride.jump.is_none() && stride.turn_frame.is_none()
        && equipment.animation.is_none() && equipment.held_action.is_none()
        && stride.moving && intent.movement != Vec2::ZERO;
    if free_locomotion {
        let speed = if stride.running { settings.run_speed_scale }
            else { settings.walk_speed_scale * walk_strength(settings.precision_stick, intent.movement) };
        body.velocity *= speed;
        if let Some(changed_tick) = memory.changed_tick.take() {
            telemetry.record_event(run.ticks + 1, "modern_motion_applied",
                &format!("input_tick={changed_tick} response_ticks={} speed_scale={}",
                    (run.ticks + 1).saturating_sub(changed_tick), speed));
        }
    }

}




#[path = "modern_input_checkpoint.rs"]
mod checkpoint;


