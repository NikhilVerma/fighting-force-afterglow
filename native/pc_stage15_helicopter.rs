//!0040B320: office helicopter. Row fields are confined to this PC boundary;
//! target is the existing scripted-sequence flight target, not another owner.
use crate::{
    pc_collision_math::{cos, enemy_angle_and_distance, sin},
    pc_scene_static_initializer::SourceSceneObject,
};
pub trait Audio {
    fn start(&mut self) -> Result<i32, String>;
    fn update(&mut self, row: &mut SourceSceneObject) -> Result<(), String>;
    fn stop(&mut self, handle: i32) -> Result<(), String>;
}
pub fn advance(
    exe: &[u8],
    row: &mut SourceSceneObject,
    target: &mut [i16; 2],
    tick: i32,
    audio: &mut impl Audio,
) -> Result<(), String> {
    if row.initializer.at_1e == 0 {
        row.initializer.at_1e = audio.start()?.wrapping_add(1) as i16;
    } else {
        audio.update(row)?;
    }
    if !(420..630).contains(&tick) {
        if tick < 2 {
            row.position.x = 0x30000000;
            row.position.z = 0x60000000;
            *target = [-0x1000, 0x3000];
        }
        match tick {
            120 => *target = [-0xc00, 0x3000],
            240 => *target = [-0x100, 0x1400],
            630 => *target = [-0x6000, 0x6000],
            _ => {}
        }
        let yaw = row.orientation.yaw as i16;
        let pitch = row.orientation.pitch as i16;
        let roll = row.orientation.roll as i16;
        let aim = enemy_angle_and_distance(
            exe,
            row.position.x >> 16,
            row.position.z >> 16,
            i32::from(target[0]),
            i32::from(target[1]),
        )?;
        let mut error = (aim.angle_u16 as i16)
            .wrapping_sub(yaw.wrapping_mul(32))
            .clamp(-0x2000, 0x2000);
        if tick > 360 && tick < 600 {
            error = 0;
        }
        let roll = roll.wrapping_sub(((i32::from(roll) + i32::from(error)) >> 4) as i16);
        let yaw = yaw.wrapping_sub(roll >> 10) as u16 & 0x7ff;
        let mut desired = aim.approximate_distance.wrapping_sub(0x400).min(0x400);
        if tick < 270 || tick >= 630 {
            desired = desired.wrapping_mul(2);
        }
        let pitch = pitch.wrapping_add((desired.wrapping_sub(i32::from(pitch)) >> 5) as i16);
        let speed = sin(exe, ((pitch >> 5) as usize) & 0x7ff)? >> 5;
        row.initializer.at_18 = speed as i16;
        row.position.x = row
            .position
            .x
            .wrapping_add(sin(exe, usize::from(yaw))?.wrapping_mul(speed));
        row.position.z = row
            .position
            .z
            .wrapping_sub(cos(exe, usize::from(yaw))?.wrapping_mul(speed));
        row.orientation.yaw = yaw;
        row.orientation.pitch = pitch as u16;
        row.orientation.roll = roll as u16;
    } else {
        let heading = row.orientation.yaw.wrapping_mul(32) as i16;
        let trim = row.initializer.at_1c;
        let error = 0x4010i16.wrapping_sub(heading);
        let trim = trim.wrapping_add((((i32::from(error) >> 5) - i32::from(trim)) >> 4) as i16);
        row.initializer.at_1c = trim;
        let yaw = ((i32::from(heading) + i32::from(trim)) >> 5) as u16 & 0x7ff;
        row.orientation.yaw = yaw;
        if yaw > 0x1e0 && yaw < 0x220 {
            row.position.x = row
                .position
                .x
                .wrapping_add((-0x1800000i32).wrapping_sub(row.position.x) >> 5);
            let roll = row.orientation.roll as i16;
            let correction =
                -((0x13780000i32.wrapping_sub(row.position.z) >> 13) + i32::from(roll));
            let roll = roll.wrapping_add((correction >> 4) as i16);
            row.orientation.roll = roll as u16;
            row.position.z = row
                .position
                .z
                .wrapping_sub(i32::from(roll).wrapping_mul(0x100));
            row.initializer.at_18 = (i32::from(roll).abs() >> 6) as i16;
        }
    }
    row.position.y = sin(exe, ((tick & 255) * 8) as usize)?
        .wrapping_sub(0x170000)
        .wrapping_mul(16);
    if tick == 1050 {
        row.model_id = 0x37;
        audio.stop(i32::from(row.initializer.at_1e) - 1)?;
    }
    Ok(())
}
