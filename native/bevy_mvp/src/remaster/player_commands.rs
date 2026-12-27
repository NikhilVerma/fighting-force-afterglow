//! Physical inputs arrive in PreUpdate. The command belongs to the next
//! simulation step, regardless of how many display frames fit between steps.
//! PC 0044E970 -> 00449580 latches separate press bits for chords.
use super::{
    AttackKind, PlayerGrapple, PlayerIntent, PlayerSlot, clear_held_action_input,
    pickup_prompt::InteractionTarget, player_input_routing::PhysicalButtons,
};
use crate::modern_controls::ModernControlsSettings;

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Interaction {
    pub target: InteractionTarget,
    pub expires_at: u64,
}



impl PlayerIntent {
    /// The latest ordinary action wins. Preserve the separate buttons for
    /// authored combinations and holds. One press must never become two hits.
    pub(super) fn receive(
        &mut self,
        controls: &ModernControlsSettings,
        owner: PlayerSlot,
        grapple: Option<&PlayerGrapple>,
        tick: u64,
        buttons: PhysicalButtons,
        target: Option<InteractionTarget>,
    ) {
        if controls.enabled && controls.toggle_run {
            if buttons.run_pressed {
                self.sprint = !self.sprint;
            }
        } else {
            self.sprint = buttons.sprint;
        }
        self.primary_held = buttons.primary_held;
        self.camera_distance_held = buttons.camera_distance_held;
        self.expire_commands(tick);
        let deadline = tick.saturating_add(controls.attack_steps());
        let linked =
            grapple.is_some_and(|g| g.links(super::ActorSlot(owner.index() as u8)).is_linked());
        if controls.enabled && buttons.interact {
            // The explicit interaction has no fallback attack. A stale target
            // must be checked again against the real item or rail at dispatch.
            clear_held_action_input(self);
            self.action_buffers.interaction = target.map(|target| Interaction {
                target,
                expires_at: deadline,
            });
            return;
        }
        let attack = if buttons.backfist {
            Some(AttackKind::Backfist)
        } else if buttons.punch {
            Some(AttackKind::Punch)
        } else if buttons.kick {
            Some(AttackKind::Kick)
        } else if buttons.grab {
            Some(AttackKind::Grab)
        } else {
            None
        };
        if buttons.jump || attack.is_some() {
            self.action_buffers.interaction = None;
        }
        if controls.enabled && !linked {
            self.action_buffers.chain_held &= controls.hold_to_chain && buttons.primary_held;
            if attack.is_some() || buttons.jump {
                // Replacing a released tap must clear its other button
                // counters too. Otherwise Jump after a cancelled Punch can
                // quietly spend HP on a special. Overlapping presses still
                // form the original chords within their respective deadlines.
                let held = match self.queued_attack {
                    Some(AttackKind::Punch) => buttons.primary_held,
                    Some(AttackKind::Kick) => buttons.kick_held,
                    _ => false,
                } || (self.queued_jump && buttons.jump_held);
                if !held
                    || matches!(attack, Some(AttackKind::Grab | AttackKind::Backfist))
                    || matches!(
                        self.queued_attack,
                        Some(AttackKind::Grab | AttackKind::Backfist)
                    )
                {
                    clear_held_action_input(self);
                }
                self.action_buffers.chain_held =
                    controls.hold_to_chain && buttons.punch && buttons.primary_held;
            }
        } else {
            self.action_buffers.chain_held = false;
        }

        if buttons.jump {
            self.queued_jump = true;
            self.queued_jump_expires_at = tick.saturating_add(controls.jump_steps());
        }
        self.buffer_action_edges_for(
            owner,
            grapple,
            deadline,
            buttons.punch,
            buttons.kick,
            buttons.grab,
        );
        if let Some(action) = attack {
            self.queued_attack = Some(action);
            self.queued_attack_expires_at = deadline;
            if action == AttackKind::Punch {
                self.primary_buffer_expires_at = deadline;
            }
        }
    }

    pub(super) fn expire_commands(&mut self, tick: u64) {
        if self.queued_attack.is_some() && tick >= self.queued_attack_expires_at {
            self.queued_attack = None;
        }
        if self.queued_jump && tick >= self.queued_jump_expires_at {
            self.queued_jump = false;
        }
        if self
            .action_buffers
            .interaction
            .is_some_and(|request| tick >= request.expires_at)
        {
            self.action_buffers.interaction = None;
        }
    }

    pub(super) fn interaction_target(&self) -> Option<InteractionTarget> {
        self.action_buffers
            .interaction
            .map(|request| request.target)
    }

    /// Called only by the PC combo branches at their animation events. A
    /// held button never injects a ground punch, a pickup or a paid special.
    pub(super) fn chain_on_hold(&self) -> bool {
        self.primary_held
            && self.action_buffers.chain_held
            && self.queued_attack.is_none()
            && !self.queued_jump
            && self.action_buffers.interaction.is_none()
    }

    pub(super) fn consume_strike(&mut self) {
        let keep_chaining = self.action_buffers.chain_held;
        clear_held_action_input(self);
        self.action_buffers.chain_held = keep_chaining;
    }
}
