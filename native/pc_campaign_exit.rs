//! Shared campaign exit predicate and side effects from PC 00432990.
//! Fixed coordinates and campaign indices enter only at this source boundary.
use crate::pc_stage_progression::{stage42_route_step, Stage42RoutePlayer};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ExitActor {
    pub x_fixed: i32,
    pub z_fixed: i32,
    pub health: i16,
}

/// These fields persist between calls; the stage clock owns advancing a
/// nonzero respawn/completion timer, while this predicate only starts it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CampaignExitState {
    pub route: u8,
    pub respawn_timer: i32,
    pub party_defeat_marker: i32,
}

impl CampaignExitState {
    pub fn evaluate(&mut self, campaign_index: usize, player_count: i32,
        actors: [ExitActor; 2]) -> Result<bool, String> {
        if campaign_index >= 25 {
            return Err(format!("unknown PC campaign index {campaign_index}"));
        }
        let active = if player_count == 1 { [true, false] }
            else { actors.map(|actor| actor.health > 0) };
        if !active.into_iter().any(|value| value) {
            if self.party_defeat_marker == 0 { self.party_defeat_marker = 1; }
            return Ok(false);
        }
        if campaign_index == 13 {
            let player = |actor: ExitActor| Stage42RoutePlayer {
                x_fixed: actor.x_fixed, health: actor.health,
            };
            let step = stage42_route_step(player(actors[0]),
                (player_count != 1).then_some(player(actors[1])),
                self.route, self.respawn_timer);
            self.route = step.route;
            self.respawn_timer = step.completion_timer;
            return Ok(step.exit_crossed);
        }
        // 004041a0 has deliberately different equality rules for solo and
        // multiplayer: solo crosses at >=, a living co-op player at >.
        if campaign_index == 22 {
            return Ok(if player_count == 1 { actors[0].z_fixed >= 0x1e90_0000 }
                else { actors.into_iter().zip(active).any(|(actor, enabled)|
                    enabled && actor.z_fixed > 0x1e90_0000) });
        }
        let threshold = match campaign_index {
            0 => Some(0x0a00_0000), 2 => Some(0x0320_0000),
            3 => Some(0x07c0_0000), 5 => Some(0x0910_0000),
            8 => Some(0x0740_0000), 9 => Some(0x0ea0_0000),
            10 => Some(0x1ae0_0000), 11 => Some(0x1c60_0000),
            _ => None,
        };
        let crossed = |actor: ExitActor| match campaign_index {
            1 => actor.z_fixed <= -0x0700_0000,
            6 => !(actor.x_fixed > -0x0c50_0000 && actor.x_fixed < -0x0028_0000
                && actor.z_fixed < 0x04a8_0000),
            7 => actor.x_fixed <= -0x1d10_0000,
            _ => threshold.is_some_and(|value| actor.z_fixed >= value),
        };
        Ok(actors.into_iter().zip(active).filter(|(_, enabled)| *enabled)
            .all(|(actor, _)| crossed(actor)))
    }
}
