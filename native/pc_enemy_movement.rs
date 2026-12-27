//! PC enemy movement planner FUN_0042a320 with synchronous Jet preselection.
//!
//! Covers side probes, crowd avoidance and sidestep selection using the
//! original runtime collision shapes and nearby actor records.

use crate::pc_collision::RuntimeShape;
use crate::pc_collision_math::{approximate_distance, cos, enemy_angle_and_distance, sin};
use crate::pc_enemy_attack::effective_slot;
use crate::pc_enemy_target::turn_toward_target;
use crate::pc_point_probe::probe_point;

#[derive(Clone, Copy, Debug)]
pub struct MovementInput {
    pub character_type: i16,
    pub x_fixed_16_16: i32,
    pub z_fixed_16_16: i32,
    pub target_x_fixed_16_16: i32,
    pub target_z_fixed_16_16: i32,
    pub heading: i16,
    pub current_slot: i32,
    pub slot_variant: i32,
    pub frame: i32,
    pub desired_slot: i32,
    pub target_mode: i32,
    pub target_index: i32,
    pub flags: u32,
    pub tick: i32,
    pub timer_b0: i32,
    pub timer_d0: i32,
    pub marker_d4: i32,
    pub run_slot_available: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct NearbyActor {
    pub character_type: i16,
    pub health: i16,
    pub x_fixed_16_16: i32,
    pub z_fixed_16_16: i32,
    pub target_mode: i32,
    pub target_index: i32,
}

impl NearbyActor {
    pub const fn absent() -> Self {
        Self {
            character_type: -1,
            health: 0,
            x_fixed_16_16: 0,
            z_fixed_16_16: 0,
            target_mode: 0,
            target_index: -1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovementDecision {
    pub return_code: i32,
    pub heading: i16,
    pub requested_slot: Option<i32>,
    /// Last `00437480` oriented face written during this planner call.
    pub oriented_face: Option<u8>,
}

pub fn plan_clear_path(exe: &[u8], input: MovementInput) -> Result<MovementDecision, String> {
    plan_without_crowd(exe, input, &[])
}

pub fn plan_without_crowd(
    exe: &[u8],
    input: MovementInput,
    shapes: &[RuntimeShape],
) -> Result<MovementDecision, String> {
    plan_with_actors(exe, input, shapes, 2, &[NearbyActor::absent(); 6])
}

pub fn plan_with_actors(
    exe: &[u8],
    input: MovementInput,
    shapes: &[RuntimeShape],
    self_index: usize,
    actors: &[NearbyActor; 6],
) -> Result<MovementDecision, String> {
    plan_with_actors_select(exe,input,shapes,self_index,actors,|_,_| {
        Err("Jet long-range movement requires a synchronous action selection service".into())
    })
}

///0042a320 can select10B for type48 after its obstacle/crowd probes and
///then continue. The service receives the already-updated heading and must
///return the actual live frame sentinel after selection (-1 exhausted).
///No call occurs for other types or branches which return before that point.
pub fn plan_with_actors_select(
    exe:&[u8],mut input:MovementInput,shapes:&[RuntimeShape],self_index:usize,
    actors:&[NearbyActor;6],mut select:impl FnMut(u16,i16)->Result<i32,String>,
)->Result<MovementDecision,String> {
    let current = effective_slot(input.current_slot, input.slot_variant, input.desired_slot);
    if (matches!(current, 0x71 | 0x6c | 0x62 | 0x67) || input.current_slot == 0x5b)
        && input.frame != -1
    {
        let next_heading = turn_toward_target(
            exe,
            input.x_fixed_16_16,
            input.z_fixed_16_16,
            input.heading,
            input.target_x_fixed_16_16,
            input.target_z_fixed_16_16,
        )?
        .heading_index;
        return Ok(MovementDecision {
            return_code: 4,
            heading: next_heading,
            requested_slot: None,
            oriented_face: None,
        });
    }
    let distance = approximate_distance(
        input.x_fixed_16_16 >> 16,
        input.z_fixed_16_16 >> 16,
        input.target_x_fixed_16_16 >> 16,
        input.target_z_fixed_16_16 >> 16,
    )
    .max(1);
    let mut flags = input.flags;
    let mut heading = input.heading;
    let mut aim_x = input.target_x_fixed_16_16;
    let mut aim_z = input.target_z_fixed_16_16;
    let mut oriented_face = None;
    if distance > 0x80 {
        let left_angle = (input.heading as u16).wrapping_sub(0xb0) as usize & 0x7ff;
        let right_angle = (input.heading as u16).wrapping_add(0xb0) as usize & 0x7ff;
        let left_x = input
            .x_fixed_16_16
            .wrapping_add(sin(exe, left_angle)?.wrapping_mul(0x100));
        let left_z = input
            .z_fixed_16_16
            .wrapping_sub(cos(exe, left_angle)?.wrapping_mul(0x100));
        let right_x = input
            .x_fixed_16_16
            .wrapping_add(sin(exe, right_angle)?.wrapping_mul(0x100));
        let right_z = input
            .z_fixed_16_16
            .wrapping_sub(cos(exe, right_angle)?.wrapping_mul(0x100));
        let left_probe = probe_point(exe, left_x, left_z, shapes)?;
        oriented_face = left_probe.oriented_face.or(oriented_face);
        let left_hit = left_probe.hit_index.is_some();
        let right_probe = probe_point(exe, right_x, right_z, shapes)?;
        oriented_face = right_probe.oriented_face.or(oriented_face);
        let right_hit = right_probe.hit_index.is_some();
        if left_hit || right_hit {
            (aim_x, aim_z) = if right_hit {
                (left_x, left_z)
            } else {
                (right_x, right_z)
            };
            heading = turn_toward_target(
                exe,
                input.x_fixed_16_16,
                input.z_fixed_16_16,
                heading,
                aim_x,
                aim_z,
            )?
            .heading_index;
            flags &= !4;
        }
    }
    let next_heading = turn_toward_target(
        exe,
        input.x_fixed_16_16,
        input.z_fixed_16_16,
        heading,
        aim_x,
        aim_z,
    )?
    .heading_index;
    if flags & 0x100 == 0
        && (input.marker_d4 != 0x8000 || input.timer_d0 <= input.tick)
        && input.target_mode != 4
        && input.target_index != -1
    {
        let aim = enemy_angle_and_distance(
            exe,
            input.x_fixed_16_16 >> 16,
            input.z_fixed_16_16 >> 16,
            aim_x >> 16,
            aim_z >> 16,
        )?;
        if aim.approximate_distance < 0x280 {
            let original_distance = aim.approximate_distance.max(1);
            let mut crowd_score = 0_i32;
            for (offset, other) in actors.iter().enumerate() {
                let index = offset + 2;
                if index == self_index
                    || other.character_type == -1
                    || other.health <= 0
                    || other.target_mode == 4
                    || other.target_index == -1
                {
                    continue;
                }
                let direction = enemy_angle_and_distance(
                    exe,
                    input.x_fixed_16_16 >> 16,
                    input.z_fixed_16_16 >> 16,
                    other.x_fixed_16_16 >> 16,
                    other.z_fixed_16_16 >> 16,
                )?;
                let delta = (aim.angle_u16 as i16).wrapping_sub(direction.angle_u16 as i16);
                let angular_weight = if delta < 0 {
                    delta.wrapping_sub(0x4000)
                } else {
                    0x4000_i16.wrapping_sub(delta)
                };
                let proximity = original_distance
                    .wrapping_sub(direction.approximate_distance)
                    .max(0);
                crowd_score = crowd_score.wrapping_add(
                    proximity.wrapping_mul(i32::from(angular_weight)) / original_distance,
                );
            }
            let side_angle = (next_heading as u16).wrapping_add(0x200) as usize & 0x7ff;
            let side_sin = sin(exe, side_angle)?.wrapping_mul(0x100);
            let side_cos = cos(exe, side_angle)?.wrapping_mul(0x100);
            if crowd_score < -0x300 {
                let test_x = input.x_fixed_16_16.wrapping_sub(side_sin);
                let test_z = input.z_fixed_16_16.wrapping_add(side_cos);
                let probe = probe_point(exe, test_x, test_z, shapes)?;
                oriented_face = probe.oriented_face.or(oriented_face);
                if probe.hit_index.is_none() {
                    return Ok(MovementDecision {
                        return_code: 3,
                        heading: next_heading,
                        requested_slot: Some(0x6c),
                        oriented_face,
                    });
                }
            } else if crowd_score > 0x300 {
                let test_x = input.x_fixed_16_16.wrapping_add(side_sin);
                let test_z = input.z_fixed_16_16.wrapping_sub(side_cos);
                let probe = probe_point(exe, test_x, test_z, shapes)?;
                oriented_face = probe.oriented_face.or(oriented_face);
                if probe.hit_index.is_none() {
                    return Ok(MovementDecision {
                        return_code: 3,
                        heading: next_heading,
                        requested_slot: Some(0x71),
                        oriented_face,
                    });
                }
            }
        }
    }
    if input.character_type==0x30 && distance>0x280 && input.target_index != -1 {
        input.frame=select(0x10b,next_heading)?;
    }
    let no_special_flag = flags & 0x100 == 0;
    let threshold = match flags & 3 {
        0 => 0x6c,
        1 if no_special_flag => 0xd8,
        1 => 0x158,
        2 => 0x280,
        _ => 0x500,
    };
    if input.timer_b0 <= input.tick && no_special_flag && distance < threshold / 2 {
        return Ok(MovementDecision {
            return_code: 3,
            heading: next_heading,
            requested_slot: Some(0x67),
            oriented_face,
        });
    }
    if distance < threshold {
        return Ok(MovementDecision {
            return_code: 0,
            heading: next_heading,
            requested_slot: None,
            oriented_face,
        });
    }
    if distance < 0x280 && flags & 4 != 0 {
        return Ok(MovementDecision {
            return_code: 1,
            heading: next_heading,
            requested_slot: if input.frame == -1 || current != input.desired_slot {
                Some(input.desired_slot)
            } else {
                None
            },
            oriented_face,
        });
    }
    if input.frame != -1 {
        return Ok(MovementDecision {
            return_code: 4,
            heading: next_heading,
            requested_slot: None,
            oriented_face,
        });
    }
    Ok(MovementDecision {
        return_code: 2,
        heading: next_heading,
        requested_slot: Some(if input.run_slot_available {
            0x57
        } else {
            input.desired_slot
        }),
        oriented_face,
    })
}
