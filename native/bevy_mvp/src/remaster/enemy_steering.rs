//! Enemy facing from the PC target-angle lookup, exposed in Bevy world units.
use bevy::prelude::*;

/// 00430f60 quadrant tables at FFORCE.EXE 0046d640 and 0046d650.
const QUADRANT_XOR: [i32; 4] = [0x3fff, 0, 0, 0x3fff];
const QUADRANT_BASE: [i32; 4] = [0x4000, 0, 0x8000, 0xc000];
const SOURCE_UNITS_PER_METRE: f32 = 256.0;

/// Turn toward a target using PC 0042a9b0's bounded heading change.
/// The game holds an 11-bit heading, so callers need no executable addresses.
pub fn turn_toward(current: u16, from: Vec2, target: Vec2) -> u16 {
    let error = facing_error(current, from, target);
    let step = if error < -0x400 {
        -0x20
    } else if error > 0x400 {
        0x20
    } else {
        i32::from(error >> 5)
    };
    (i32::from(current) + step).rem_euclid(2048) as u16
}

/// Signed angle returned by PC 0042a9b0 before its bounded turn. The melee
/// callback uses this same pre-turn value to decide whether to recover first.
pub fn facing_error(current: u16, from: Vec2, target: Vec2) -> i16 {
    bearing(from, target).wrapping_sub(current.wrapping_mul(0x20)) as i16
}

pub fn source_point(point: Vec2) -> (i32, i32) {
    let source_coord = |value: f32| (value * SOURCE_UNITS_PER_METRE).floor() as i32;
    (source_coord(point.x), source_coord(point.y))
}

pub fn bearing(from: Vec2, target: Vec2) -> u16 {
    let (from_x, from_z) = source_point(from);
    let (target_x, target_z) = source_point(target);
    bearing_source((from_x, from_z), (target_x, target_z))
}

/// Source-unit bearing for callers that already retain the PC's fixed position.
pub fn bearing_source((from_x, from_z): (i32, i32), (target_x, target_z): (i32, i32)) -> u16 {
    let dx = target_x.wrapping_sub(from_x);
    let dz = target_z.wrapping_sub(from_z);
    let quadrant = usize::from(dz < 0) + 2 * usize::from(dx < 0);
    let ax = dx.wrapping_abs();
    let az = dz.wrapping_abs();
    let ratio = if ax > az {
        (az.wrapping_shl(13) / ax) ^ 0x3fff
    } else {
        ax.wrapping_shl(13) / az.max(1)
    };
    (QUADRANT_BASE[quadrant].wrapping_add(ratio) ^ QUADRANT_XOR[quadrant]) as u16
}

pub fn approximate_distance(from: Vec2, target: Vec2) -> i32 {
    let (from_x, from_z) = source_point(from);
    let (target_x, target_z) = source_point(target);
    let dx = (target_x - from_x).abs();
    let dz = (target_z - from_z).abs();
    dx.max(dz) + dx.min(dz) / 2
}

pub fn facing(index: u16) -> Vec2 {
    let radians = (index & 0x7ff) as f32 * std::f32::consts::TAU / 2048.0;
    Vec2::new(radians.sin(), -radians.cos())
}
