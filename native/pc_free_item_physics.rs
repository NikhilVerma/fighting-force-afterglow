//! Free-item update from PC 0043c090 -> 0040aaf0/0040ab10 -> 0040a2e0.
//!
//! The collision callback owns the separate 00439440 actor/object response.
//! This module keeps the 36-byte PC row at its boundary and advances generic
//! items with the original integer arithmetic and two map probes per step.

use crate::pc_audio::SoundRequest;
use crate::pc_car_transition_effects::transformed_point;
use crate::pc_collision::RuntimeShape;
use crate::pc_collision_math::{cos, sin};
use crate::pc_item_update_registry::{
    ITEM_CALLBACK_SLOTS, callback_address, needs_specific_callback,
};
use crate::pc_point_probe::probe_point;
use crate::pc_scene_matrix::SceneMatrix;
use crate::pc_spawn_item::{ItemPool, ITEM_BYTES};

/// Firearms that enter generic retirement once stationary without ammunition.
pub fn retires_when_empty(model: i32) -> bool {
    matches!(model, 0x1f3..=0x1fa | 0x203)
}

/// Before seeding an item, check its PC 0043c090 dispatch. The Bevy adapter dispatches
/// 0x200..=0x202 through typed 0040c4c0 before entering `tick_pool`.
pub fn validate_item_updater(model: i32) -> Result<(), String> {
    if !matches!(model, 0x200..=0x202) && needs_specific_callback(model)? {
        return Err(format!("No native item updater for model {model:#x}"));
    }
    Ok(())
}

fn short(row: &[u8; ITEM_BYTES], at: usize) -> i16 {
    i16::from_le_bytes(row[at..at + 2].try_into().unwrap())
}
fn int(row: &[u8; ITEM_BYTES], at: usize) -> i32 {
    i32::from_le_bytes(row[at..at + 4].try_into().unwrap())
}
fn put_short(row: &mut [u8; ITEM_BYTES], at: usize, value: i16) {
    row[at..at + 2].copy_from_slice(&value.to_le_bytes());
}
fn put_int(row: &mut [u8; ITEM_BYTES], at: usize, value: i32) {
    row[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// Exact row locations used by 0040a2e0. PC axes place airborne items at
/// negative Y; a positive Y is below the floor and triggers a bounce.
pub struct FreeItem<'a> {
    row: &'a mut [u8; ITEM_BYTES],
}

impl<'a> FreeItem<'a> {
    fn new(row: &'a mut [u8; ITEM_BYTES]) -> Self {
        Self { row }
    }
    pub fn model(&self) -> i32 {
        int(self.row, 0)
    }
    pub fn position(&self) -> [i32; 3] {
        [int(self.row, 4), int(self.row, 8), int(self.row, 12)]
    }
    pub fn owner(&self) -> i16 {
        short(self.row, 28)
    }
    pub fn horizontal_speed(&self) -> i16 {
        short(self.row, 24)
    }
}

#[derive(Default)]
pub struct ItemTickEvents {
    pub sounds: Vec<SoundRequest>,
}

/// The model-specific floor response in PC 0040a2e0. The final bool marks
/// items whose angular and vertical motion stops on this landing.
fn landing_response(model: i32, spin: i16, volume: u32) -> (Option<SoundRequest>, bool) {
    let (sound, stop_motion) = match model {
        0x20e => ((spin != 0).then_some((0x20, 0x1800)), true),
        0x20d | 0x1fa | 0x203 | 0x21c | 0x214 | 0x20c => (Some((0xdc, 0x1000)), false),
        0x21f | 0x220 | 0x229..=0x22c | 0x217 | 0x20a | 0x20b => (Some((0xde, 0x1800)), false),
        0x1e4 | 0x1ec | 0x1ef => (Some((0xdb, 0x1800)), false),
        0x1f3..=0x1f7 | 0x1f9 => (Some((0xdd, 0x1c00)), false),
        0x1f1 => (Some((0x35, 0x1800)), false),
        0x1f8 => (Some((0xdd, 0x1800)), false),
        0x1dd | 0x1e5 | 0x1e7 | 0x1e9 | 0x1ed | 0x1ee | 0x1eb | 0x1ff | 0x208 => {
            (Some((0xdc, 0x1800)), false)
        }
        0x1d9..=0x1db | 0x1de..=0x1e3 => ((spin != 0).then_some((0xdf, 0x1800)), true),
        value if value > 0x209 => ((spin != 0).then_some((0x20, 0x1800)), true),
        _ => (Some((0x1e, 0x1800)), false),
    };
    (
        sound.map(|(id, pitch)| SoundRequest { id, volume, pitch }),
        stop_motion,
    )
}

/// Synchronous services inside one40A2E0 substep. Effects must run before
/// the next contact; a deferred whole-tick list changes the shared RNG/pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FreeItemCallback {
    Contact { owner: i16, point: [i32;3], model: i32 },
    Sound(SoundRequest),
    BottleBreak { fragment_model: i32, position: [i32;3], heading: i16 },
}

/// `actor_contact` is 00439440. A response of 0 means no contact, 1 an actor
/// contact, and 2 an object contact. The caller must preserve its side effects.
pub fn tick_pool(
    exe: &[u8],
    pool: &mut ItemPool,
    shapes: &[RuntimeShape],
    default_use_count: impl Fn(i16) -> i8,
    mut actor_contact: impl FnMut(i16, [i32; 3], i32, &mut ItemPool) -> Result<i32, String>,
) -> Result<ItemTickEvents, String> {
    let mut sounds=Vec::new();
    let mut events=tick_pool_with_callback(exe,pool,shapes,default_use_count,|event,pool|match event {
        FreeItemCallback::Contact{owner,point,model}=>actor_contact(owner,point,model,pool),
        FreeItemCallback::Sound(sound)=>{sounds.push(sound);Ok(0)},
        FreeItemCallback::BottleBreak{..}=>Err("free bottle contact requires a synchronous effect service".into()),
    })?;
    events.sounds=sounds;Ok(events)
}

///Same ascending item pass with immediate typed contact/effect services.
pub fn tick_pool_with_callback(
    exe: &[u8], pool: &mut ItemPool, shapes: &[RuntimeShape],
    default_use_count: impl Fn(i16)->i8,
    mut callback: impl FnMut(FreeItemCallback,&mut ItemPool)->Result<i32,String>,
)->Result<ItemTickEvents,String>{
    for slot in 0..pool.records.len() {
        // Keep the current item live in the pool while an object callback
        // allocates effects. A local row avoids aliasing that pool during the
        // callback; copy it back before and after the PC contact call.
        let mut row = pool.records[slot];
        let model = int(&row, 0);
        if model == -1 {
            continue;
        }
        let index = usize::try_from(model)
            .map_err(|_| format!("PC item slot {slot} has negative model {model}"))?;
        if index >= ITEM_CALLBACK_SLOTS {
            return Err(format!("PC item model {model} exceeds callback table"));
        }
        if matches!(model, 865 | 866) {
            // 0040a2a0 is a six-tick visual effect callback; it does not
            // enter the generic motion path.
            let age = short(&row, 22);
            if age == 6 {
                put_int(&mut row, 0, -1);
            }
            put_short(&mut row, 22, age.wrapping_add(1));
            pool.records[slot] = row;
            continue;
        }
        if matches!(model, 69 | 105 | 724) {
            tick_wheel(exe, &mut row, &default_use_count)?;
            pool.records[slot] = row;
            continue;
        }
        // This generic host does not own 0040c4c0 even though the Bevy
        // item-pool adapter does. Never silently route a custom model here.
        if needs_specific_callback(model).unwrap_or(true) {
            return Err(format!(
                "PC item model {model} uses unjoined callback {:08x}",
                callback_address(model)?.ok_or("custom item has no callback address")?
            ));
        }
        tick_generic(
            exe,
            &mut FreeItem::new(&mut row),
            shapes,
            &mut |event, row| {
                pool.records[slot] = *row;
                let result = callback(event, pool)?;
                *row = pool.records[slot];
                Ok(result)
            },
        )?;
        pool.records[slot] = row;
    }
    Ok(ItemTickEvents::default())
}

/// PC 0040c270, registered for model 0x45, 0x69, and 0x2d4. The last
/// small bounce converts the flying wheel into its resting model and moves
/// its X/Z by the original fixed-point matrix transform.
pub fn tick_wheel_callback_row(
    exe: &[u8],
    row: &mut [u8; ITEM_BYTES],
    default_use_count: impl Fn(i16) -> i8,
) -> Result<(), String> {
    if !matches!(int(row, 0), 0x45 | 0x69 | 0x2d4) {
        return Err(format!("model {} has no PC 0040c270 updater", int(row, 0)));
    }
    tick_wheel(exe, row, &default_use_count)
}

fn tick_wheel(
    exe: &[u8],
    row: &mut [u8; ITEM_BYTES],
    default_use_count: &impl Fn(i16) -> i8,
) -> Result<(), String> {
    let next_velocity = short(row, 22).wrapping_add(0x100);
    put_short(row, 22, next_velocity);
    let next_height = short(row, 18).wrapping_sub(next_velocity);
    put_short(row, 18, next_height);
    if next_height >= 0 {
        return Ok(());
    }
    let bounced_velocity = -(i32::from(next_velocity >> 1));
    put_short(row, 18, 0);
    put_short(row, 22, bounced_velocity as i16);
    if bounced_velocity <= -0x100 || bounced_velocity >= 0x100 {
        return Ok(());
    }

    let settled_model = match int(row, 0) {
        69 => 529,
        105 => 528,
        724 => 530,
        model => return Err(format!("0040c270 unexpected wheel model {model}")),
    };
    put_int(row, 0, settled_model);
    // 0040c270 reads the stage-loaded byte at 00c6d0e4 + new model.
    put_short(row, 22, i16::from(default_use_count(settled_model as i16)));
    let mut matrix = SceneMatrix::identity();
    matrix.rotate_x(exe, 0x8000).map_err(str::to_owned)?;
    matrix
        .rotate_y(exe, i32::from(short(row, 16)))
        .map_err(str::to_owned)?;
    let local_z = match settled_model {
        529 => -0x3c0000,
        530 => -0x380000,
        _ => -0x300000,
    };
    let offset = transformed_point(&matrix, [0, 0, local_z]);
    put_int(row, 4, int(row, 4).wrapping_add(offset[0]));
    put_int(row, 12, int(row, 12).wrapping_add(offset[2]));
    Ok(())
}

fn tick_generic(
    exe: &[u8],
    item: &mut FreeItem<'_>,
    shapes: &[RuntimeShape],
    callback: &mut impl FnMut(FreeItemCallback, &mut [u8; ITEM_BYTES]) -> Result<i32, String>,
) -> Result<(), String> {
    let model = item.model();
    let row = &mut item.row;
    let mut speed = short(row, 24);
    if speed <= 0 {
        if int(row, 8) != 1 {
            put_short(row, 30, 0);
            put_short(row, 18, 0);
            put_int(row, 8, 0);
            if short(row, 22) == 0 && retires_when_empty(model) {
                put_short(row, 22, -1);
            }
        }
    } else {
        let [mut x, y, mut z] = [int(row, 4), int(row, 8), int(row, 12)];
        let angle = ((short(row, 16) as u16 >> 5) & 0x7ff) as usize;
        let sine = sin(exe, angle)?;
        let cosine = cos(exe, angle)?;
        let actor_lookahead = sine.wrapping_mul(0x80);
        let mut dx = (i32::from(speed).wrapping_mul(sine)) >> 1;
        let mut dz = (i32::from(speed).wrapping_mul(cosine)) >> 1;
        let mut flags = short(row, 34);
        if flags & 1 != 0 && probe_point(exe, x, z, shapes)?.hit_index.is_none() {
            flags = flags.wrapping_sub(1);
            put_short(row, 34, flags);
        }
        for _ in 0..2 {
            if flags & 1 == 0 {
                if speed > 12 && !(0x24a..=0x255).contains(&model) {
                    let point = [
                        x.wrapping_add(actor_lookahead),
                        y,
                        z.wrapping_sub(cosine.wrapping_mul(0x80)),
                    ];
                    //39440 receives the current row model, whereas the material
                    //tail below deliberately retains the entry model for both steps.
                    let response = callback(FreeItemCallback::Contact{
                        owner:short(row,28),point,model:int(row,0)},row)?;
                    if response != 0 {
                        // 0040a2e0 applies the item-specific contact tail
                        // before shortening speed. Model 0x20e also
                        // requests its 0x1f impact sound.
                        if model == 0x20e {
                            callback(FreeItemCallback::Sound(SoundRequest {
                                id: 0x1f, volume: 0xff, pitch: 0x1800,
                            }),row)?;
                        }
                        if matches!(model,0x1de|0x1e0|0x1e2) {
                            put_int(row,0,model+1);
                            callback(FreeItemCallback::Sound(SoundRequest{id:0x72,volume:0xff,pitch:0x1900}),row)?;
                            callback(FreeItemCallback::BottleBreak{
                                fragment_model:0x257+(model-0x1de)/2,
                                position:[int(row,4),int(row,8),int(row,12)],
                                heading:((short(row,16) as u16>>5)&0x7ff) as i16,
                            },row)?;
                        }
                        if (model < 499 || model > 503)
                            && !matches!(model, 504 | 506 | 515 | 496 | 497 | 505)
                        {
                            let remaining = short(row, 22).wrapping_sub(1);
                            put_short(row, 22, if remaining < 1 { -1 } else { remaining });
                        }
                    }
                    match response {
                        0 => {}
                        1 => {
                            speed >>= 1;
                            put_short(row, 24, speed);
                        }
                        2 => {
                            speed = 1;
                            put_short(row, 24, speed);
                            dx = 0;
                            dz = 0;
                        }
                        other => return Err(format!("PC 00439440 returned {other}")),
                    }
                }
                if probe_point(
                    exe,
                    x.wrapping_add(actor_lookahead),
                    z.wrapping_sub(cosine.wrapping_mul(0x80)),
                    shapes,
                )?
                .hit_index
                .is_some()
                {
                    speed = 1;
                    put_short(row, 24, speed);
                    dx = 0;
                    dz = 0;
                }
                if probe_point(
                    exe,
                    x.wrapping_add(dx.wrapping_mul(2)),
                    z.wrapping_sub(dz.wrapping_mul(2)),
                    shapes,
                )?
                .hit_index
                .is_some()
                {
                    speed = 1;
                    put_short(row, 24, speed);
                    dx = 0;
                    dz = 0;
                }
            }
            x = x.wrapping_add(dx);
            z = z.wrapping_sub(dz);
        }
        let velocity = short(row, 32);
        let next_velocity = velocity.wrapping_sub(16);
        put_short(row, 32, next_velocity);
        put_int(row, 4, x);
        put_int(row, 12, z);
        put_short(row, 18, short(row, 18).wrapping_add(short(row, 26) >> 1));
        let new_y = y.wrapping_sub(i32::from(next_velocity).wrapping_mul(0x8000));
        put_int(row, 8, new_y);
        if new_y > 0 {
            let mut stop_motion = false;
            if new_y > 0x60000 {
                let bounce_count = short(row, 30);
                put_short(row, 30, bounce_count.wrapping_add(1));
                let (sound, stop) = landing_response(
                    model,
                    short(row, 26),
                    0xffu32 >> ((bounce_count as u16 as u8 & 31) as u32),
                );
                if let Some(sound) = sound {
                    callback(FreeItemCallback::Sound(sound),row)?;
                }
                stop_motion = stop;
                if stop_motion {
                    put_short(row, 26, 0);
                }
            }
            flags &= !1;
            put_short(row, 34, flags);
            put_short(row, 18, 0);
            put_int(row, 8, 0);
            // The >=0x20a landing branch at 0040a809 zeroes vertical
            // velocity instead of taking the generic half-speed rebound.
            put_short(
                row,
                32,
                if stop_motion {
                    0
                } else {
                    (-(i32::from(short(row, 32))) >> 1) as i16
                },
            );
        }
        speed = short(row, 24).wrapping_sub(3).max(0);
        put_short(row, 24, speed);
        if (int(row, 8) == 1 || int(row, 8) < 0) && speed == 0 {
            put_short(row, 24, 3);
        }
    }
    let mut uses = short(row, 22);
    if (0x24b..=0x255).contains(&model) && uses >= 0 {
        uses = uses.wrapping_sub(1);
        put_short(row, 22, uses);
    }
    if uses < 0 {
        uses = uses.wrapping_sub(1);
        put_short(row, 22, uses);
        if uses < -60 {
            put_int(row, 0, -1);
        }
    }
    Ok(())
}

/// Source callbacks such as 0040ac60 invoke 0040a2e0 before their own
/// model-specific continuation. This internal seam advances one existing
/// item row without pretending the custom callback is a generic item.
pub(crate) fn tick_generic_callback_row(
    exe: &[u8],
    row: &mut [u8; ITEM_BYTES],
    shapes: &[RuntimeShape],
    mut actor_contact: impl FnMut(i16, [i32; 3], i32, &mut [u8; ITEM_BYTES]) -> Result<i32, String>,
) -> Result<ItemTickEvents, String> {
    //40AC60 retains its existing collected-motion-sound API. It invokes
    //this motion once, then its own fuse/explosion continuation once.
    let mut sounds=Vec::new();
    tick_generic(exe, &mut FreeItem::new(row), shapes, &mut |event,row|match event{
        FreeItemCallback::Contact{owner,point,model}=>actor_contact(owner,point,model,row),
        FreeItemCallback::Sound(sound)=>{sounds.push(sound);Ok(0)},
        FreeItemCallback::BottleBreak{..}=>Err("custom callback requires a synchronous bottle effect service".into()),
    })?;
    Ok(ItemTickEvents{sounds})
}
