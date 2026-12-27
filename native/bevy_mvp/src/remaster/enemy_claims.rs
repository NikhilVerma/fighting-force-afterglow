//! Persistent player claims from PC 0042c420 and 0042acd0.
//!
//! The dispatcher rebalances existing claims before visiting actors in slot
//! order. A suit chooses a fresh claim only when its target planner runs;
//! hit and attack callbacks retain their previous claim for that frame.

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ClaimMode {
    #[default]
    Unassigned,
    Primary,
    Secondary,
}

impl ClaimMode {
    /// PC actor field A4 for a player target. A8 can already hold a player
    /// index before an enemy has claimed a place in the attack rotation.
    pub(crate) fn player_mode(self) -> i32 {
        match self {
            Self::Unassigned => 0,
            Self::Primary => 1,
            Self::Secondary => 2,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Claimant {
    pub slot: u8,
    /// PC actor +0xa8. A dizzy suit can keep mode 1 while clearing this.
    pub target: Option<u8>,
    /// 0042acd0 counts only suits with positive health for combat capacity.
    pub combat_eligible: bool,
    pub x_source: i32,
    pub mode: ClaimMode,
}

/// PC 0042c420 compares registered actor slots, including defeated actors
/// that have not retired. The final closer secondary candidate in slot
/// order replaces an existing primary claim.
pub fn rebalance(claimants:&mut[Claimant],player_x_source:i32){
    rebalance_by_target(claimants,|_|Ok(player_x_source)).expect("constant target position cannot fail");
}
///42C420 reads each claimant's actual target actor position, not always0.
pub(crate) fn rebalance_for_targets(claimants:&mut[Claimant],player_x:[Option<i32>;2])->Result<(),String>{
    for claimant in claimants.iter(){if let Some(target)=claimant.target{
        if player_x.get(usize::from(target)).copied().flatten().is_none(){return Err("claimant target lacks actual player position".into())}
    }}
    rebalance_by_target(claimants,|target|player_x.get(usize::from(target)).copied().flatten().ok_or_else(||"claimant target lacks actual player position".into()))
}
fn rebalance_by_target(claimants:&mut[Claimant],mut player_x:impl FnMut(u8)->Result<i32,String>)->Result<(),String>{
    for primary in 0..claimants.len() {
        if claimants[primary].mode != ClaimMode::Primary || claimants[primary].target.is_none() {
            continue;
        }
        let target=claimants[primary].target.expect("checked target");
        let player_x_source=player_x(target)?;
        let primary_distance = (claimants[primary].x_source - player_x_source).abs();
        let mut replacement = primary;
        for candidate in 0..claimants.len() {
            if candidate != primary
                && claimants[candidate].mode == ClaimMode::Secondary
                && claimants[candidate].target == claimants[primary].target
                && (claimants[candidate].x_source - player_x_source).abs() < primary_distance
            {
                replacement = candidate;
            }
        }
        if replacement != primary {
            claimants[primary].mode = ClaimMode::Secondary;
            claimants[replacement].mode = ClaimMode::Primary;
        }
    }
    Ok(())
}

/// PC 0042acd0 checks other living primary claimants against the live quota.
/// Call this only when this suit's target planner executes.
pub fn assign(slot: u8, target: u8, capacity: usize, claimants: &[Claimant]) -> ClaimMode {
    let mut occupied = 0;
    for claimant in claimants {
        if claimant.slot == slot || !claimant.combat_eligible || claimant.target != Some(target) {
            continue;
        }
        if claimant.mode == ClaimMode::Primary {
            occupied += 1;
        }
        if capacity <= occupied {
            return ClaimMode::Secondary;
        }
    }
    ClaimMode::Primary
}


