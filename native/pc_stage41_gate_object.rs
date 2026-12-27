//! Stage 41/42 moving gate object, PC `00407430`.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GateObject {
    pub x: i32,                // +0x04, selects side at 0x0fa00000
    pub z: i32,                // +0x0c
    pub wait_timer: i16,       // +0x16
    pub speed: i16,            // +0x18
    pub phase: i16,            // +0x1c
    pub channel_plus_one: i16, // +0x1e
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GateObjectWorld {
    pub acceleration: [i16; 2], // 00460098
    pub surface_counter: i32,   // 00c63e80
    pub final_wave: bool,       // 00c6a4e0
    pub campaign_index: i32,    // 00c5a6b8
    pub stage_state: i32,       // 00c5a6c0
    pub script_locked: bool,    // 00c5b56c
    pub selected_side: i8,     // 00c5b578
    pub respawn_count: i32,    // 00c5de60
    pub collision_count: i32,      // 00c689e8
    pub player_z: [i32; 2],    // 00c6a530, 00c6a624
}

pub trait GateObjectRuntime {
    type Error;
    /// PC `00442600`; return the zero-based voice handle.
    fn sound(&mut self, id: i32, volume: i32, pitch: i32) -> Result<i32, Self::Error>;
    fn volume(&mut self, zero_based_handle: i32, volume: i32) -> Result<(), Self::Error>;
    /// Pointers `00c6f980`/`00c6f984` are map-control slots zero and one.
    fn set_map_control(&mut self, slot: usize, value: i16) -> Result<(), Self::Error>;
}

fn proximity_volume(distance: i32, speed: i16, cap: i32) -> i32 {
    let magnitude = if distance >= 0 { distance.wrapping_neg() } else { distance };
    let scaled = magnitude.wrapping_add(0x3e80_0000) >> 8;
    (scaled / 16000).wrapping_mul(i32::from(speed)) / (cap >> 1)
}

pub fn tick<R: GateObjectRuntime>(
    object: &mut GateObject, world: &mut GateObjectWorld, runtime: &mut R,
) -> Result<(), R::Error> {
    if object.channel_plus_one == 0 {
        let handle = runtime.sound(0x92, 0, 0x1a00)?;
        object.channel_plus_one = handle.wrapping_add(1) as i16;
    }
    let side = usize::from(object.x >= 0x0fa0_0000);
    let cap = if side == 0 { 0x4b00 } else { 0x4100 };
    let movement = i32::from(object.speed).wrapping_mul(0x200);
    object.z = if side == 0 { object.z.wrapping_add(movement) }
        else { object.z.wrapping_sub(movement) };
    object.speed = object.speed.wrapping_add(world.acceleration[side]);
    if i32::from(object.speed) > cap { object.speed = cap as i16; }
    if object.speed < 0 {
        object.speed = 0;
        world.acceleration[side] = 0;
        object.phase = 2;
        runtime.sound(0x7d,0x7f,0x1600)?;
        runtime.sound(0x97,0xff,0x1800)?;
        runtime.sound(0xf2,0xff,0x1800)?;
    }
    let distance = if side == 0 { 0x0d80_0000i32.wrapping_sub(object.z) }
        else { object.z.wrapping_sub(0x0d80_0000) };
    let handle = i32::from(object.channel_plus_one) - 1;
    match object.phase {
        1 => {
            runtime.volume(handle, proximity_volume(distance, object.speed, cap).clamp(0,0xff))?;
        }
        0 => {
            runtime.volume(handle, proximity_volume(distance, object.speed, cap).clamp(0,0xff))?;
            let speed = i32::from(object.speed);
            if speed >= cap && distance > 0 && distance < 0x1f40_0000 {
                // `AND AL,0x80` preserves EAX's upper 24 bits in 00407642.
                let masked = (speed & !0xff) | (speed & 0x80);
                let numerator = masked.wrapping_mul(speed >> 7);
                let divisor = (distance >> 16).wrapping_mul(-2);
                world.acceleration[side] = (numerator / divisor) as i16;
                object.phase = 1;
                runtime.sound(0xf3,0xff,0x1600)?;
            }
            if world.acceleration[side] == 0 {
                if !world.final_wave { object.speed = -1; }
                else {
                    object.phase = 2;
                    runtime.sound(0x7d,0x7f,0x1600)?;
                    runtime.sound(0x97,0xff,0x1800)?;
                }
            }
        }
        2 => {
            if side == 1 && world.surface_counter < 0x20 { world.surface_counter += 1; }
            if world.surface_counter > 8 {
                if world.final_wave && world.campaign_index == 13 {
                    runtime.set_map_control(0,0)?;
                    runtime.set_map_control(1,0)?;
                } else if world.stage_state > 1 {
                    world.script_locked = false;
                }
            }
            if world.surface_counter > 0x1e {
                if !world.final_wave {
                    object.phase = 3;
                    object.wait_timer = 100;
                } else {
                    if world.respawn_count > 0 {
                        object.phase = 4;
                        runtime.sound(0x7d,0x7f,0x1600)?;
                        runtime.sound(0x97,0xff,0x1800)?;
                    }
                    world.surface_counter = 0x20;
                }
            }
        }
        3 => {
            object.wait_timer = object.wait_timer.wrapping_sub(1);
            if object.wait_timer < 0 {
                object.phase = 4;
                runtime.sound(0x7d,0x7f,0x1600)?;
                runtime.sound(0x97,0xff,0x1800)?;
            }
        }
        4 => {
            if world.surface_counter == 0 {
                object.phase = 0;
                world.acceleration[side] = 0x32;
                if world.stage_state > 1 { world.script_locked = true; }
            }
            if side == 1 && world.surface_counter > 0 { world.surface_counter -= 1; }
        }
        _ => {}
    }
    if side as i8 == world.selected_side && world.surface_counter == 0 && world.respawn_count > 0 {
        world.collision_count = 0;
        world.player_z = [object.z;2];
        world.respawn_count = world.respawn_count.wrapping_add(1);
    }
    Ok(())
}
