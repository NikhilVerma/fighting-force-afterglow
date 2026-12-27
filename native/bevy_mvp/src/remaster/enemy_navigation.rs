//! Enemy route decisions in world units. The PC executable supplies the
//! steering angles and probe distance; ECS and content stay outside here.
use super::enemy_steering;
use super::world_collision::SidestepSide;
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EnemyMotion {
    Stand,
    Run,
    Walk,
    StepLeft,
    StepRight,
    StepBack,
    BlockIn,
    BlockHit,
    BlockHold,
    BlockOut,
    CounterAttack,
    CounterGrab,
    CounterKick,
}

impl EnemyMotion {
    pub fn clip(self) -> &'static str {
        match self {
            Self::Stand => "STBY1",
            Self::Run => "RUN",
            Self::Walk => "WALK",
            Self::StepLeft => "STEPL",
            Self::StepRight => "STEPR",
            Self::StepBack => "STEPB",
            Self::BlockIn => "BLOCKIN1",
            Self::BlockHit => "BLOCKHT1",
            Self::BlockHold => "BLOCKSB1",
            Self::BlockOut => "BLOCKOT1",
            Self::CounterAttack => "ATTACK1",
            Self::CounterGrab => "ATTACK2",
            Self::CounterKick => "ATTACK3",
        }
    }

    pub fn is_step(self) -> bool {
        matches!(self, Self::StepLeft | Self::StepRight)
    }

    pub fn is_guard_response(self) -> bool {
        matches!(
            self,
            Self::BlockIn
                | Self::BlockHit
                | Self::BlockHold
                | Self::BlockOut
                | Self::CounterAttack
                | Self::CounterGrab
                | Self::CounterKick
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Neighbor {
    pub position: Vec2,
}

pub struct MotionContext<'a> {
    pub from: Vec2,
    pub target: Vec2,
    pub steering: Steering,
    pub primary: bool,
    pub current: EnemyMotion,
    pub clip_complete: bool,
    pub backstep_ready: bool,
    pub neighbors: &'a [Neighbor],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ItemPursuit {
    Continue,
    Backstep,
    Arrived,
    Run,
}

/// `0042a320` with flag zero: no crowd sidestep, 0x6c arrival distance.
/// The active step action owns its clip until it expires.
pub fn choose_item_pursuit(
    distance: i32,
    current: EnemyMotion,
    clip_complete: bool,
    backstep_ready: bool,
) -> ItemPursuit {
    if (current.is_step() || current == EnemyMotion::StepBack) && !clip_complete {
        return ItemPursuit::Continue;
    }
    if backstep_ready && distance < 0x6c / 2 {
        return ItemPursuit::Backstep;
    }
    if distance < 0x6c {
        return ItemPursuit::Arrived;
    }
    if clip_complete { ItemPursuit::Run } else { ItemPursuit::Continue }
}

/// In the mode-one target route, 0042a320 returns before 00434040 when an
/// active sidestep owns the tick, or when it selects a new sidestep. It also
/// selects the close WALK below half the 0xd8 combat distance.
pub fn may_choose_melee(active_sidestep: bool, selected: EnemyMotion, distance: i32) -> bool {
    !active_sidestep
        && !selected.is_step()
        && selected != EnemyMotion::StepBack
        && (0xd8 / 2..0xd8).contains(&distance)
}

#[derive(Clone, Copy, Debug)]
pub struct Steering {
    pub heading: u16,
    /// The original planner can steer toward a point beside an obstacle;
    /// crowd avoidance scores neighbors relative to that same point.
    pub aim: Vec2,
    /// 0042a320 clears the close-range WALK request when either forward
    /// obstacle probe hits. At the next clip boundary it selects RUN.
    pub obstacle_hit: bool,
}

/// A live PC suit's movement choice after target arbitration. One suit owns
/// the primary claim; other claimants leave room for it to engage.
pub fn choose_motion(
    context: MotionContext<'_>,
    blocked_side: impl Fn(SidestepSide, u16) -> Result<bool, String>,
) -> Result<EnemyMotion, String> {
    let MotionContext {
        from,
        target,
        steering,
        primary,
        current,
        clip_complete,
        backstep_ready,
        neighbors,
    } = context;
    if current == EnemyMotion::StepBack && !clip_complete {
        return Ok(EnemyMotion::StepBack);
    }
    let distance = enemy_steering::approximate_distance(from, target).max(1);
    // 0042a320 requests STEPB before its ordinary close-range return.
    // Mode-one uses flags 5 (threshold 0xd8), mode-two flags 6 (0x280).
    if backstep_ready && distance < if primary { 0xd8 / 2 } else { 0x280 / 2 } {
        return Ok(EnemyMotion::StepBack);
    }
    let aim_distance = enemy_steering::approximate_distance(from, steering.aim).max(1);
    if aim_distance < 0x280 {
        let target_angle = enemy_steering::bearing(from, steering.aim);
        let crowd_score: i32 = neighbors
            .iter()
            .map(|other| {
                let nearby_distance = enemy_steering::approximate_distance(from, other.position);
                let proximity = (aim_distance - nearby_distance).max(0);
                let other_angle = enemy_steering::bearing(from, other.position);
                let delta = target_angle.wrapping_sub(other_angle) as i16;
                let weight = if delta < 0 {
                    delta.wrapping_sub(0x4000)
                } else {
                    0x4000_i16.wrapping_sub(delta)
                };
                proximity * i32::from(weight) / aim_distance
            })
            .sum();
        if crowd_score < -0x300 && !blocked_side(SidestepSide::Right, steering.heading)? {
            return Ok(EnemyMotion::StepRight);
        }
        if crowd_score > 0x300 && !blocked_side(SidestepSide::Left, steering.heading)? {
            return Ok(EnemyMotion::StepLeft);
        }
    }
    Ok(if primary {
        if distance < 0xd8 {
            EnemyMotion::Stand // The close-combat decision runs separately.
        } else if distance < 0x280 && !steering.obstacle_hit {
            EnemyMotion::Walk
        } else if clip_complete {
            EnemyMotion::Run
        } else {
            current
        }
    } else if distance < 0x280 {
        EnemyMotion::Stand
    } else if clip_complete {
        EnemyMotion::Run
    } else {
        current
    })
}

pub fn heading_around_obstacles(
    heading: u16,
    from: Vec2,
    target: Vec2,
    probe_ahead: impl Fn(u16) -> Result<(Vec2, bool), String>,
) -> Result<Steering, String> {
    let mut aim = target;
    // PC 0042a320 probes at heading +/-0xb0, 128 source units ahead.
    if enemy_steering::approximate_distance(from, target) > 0x80 {
        let (left, left_hit) = probe_ahead(heading.wrapping_sub(0xb0))?;
        let (right, right_hit) = probe_ahead(heading.wrapping_add(0xb0))?;
        if left_hit || right_hit {
            aim = if right_hit { left } else { right };
            // The original applies a target turn before its common turn.
            return Ok(Steering {
                heading: enemy_steering::turn_toward(
                    enemy_steering::turn_toward(heading, from, aim),
                    from,
                    aim,
                ),
                aim,
                obstacle_hit: true,
            });
        }
    }
    Ok(Steering {
        heading: enemy_steering::turn_toward(heading, from, aim),
        aim,
        obstacle_hit: false,
    })
}


