//! PC417670/4179B0/417A40/417A80/417B20. Caller owns the original scene clock,
//! camera sample-before-timeline order and the canonical rows/pools.
use crate::island_timeline::IslandWorld;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InterstageScene {
    CityChase,
    NavalEscape,
    WingDeparture,
    IslandArrival,
    WingCrash,
}
///453610 CALL sites (the observer return address is call_site()+5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InterstageRandom {
    WingWreckModel,
    SmokeX,
    MiddleWreckModel,
    FinalWreckModel,
}
impl InterstageRandom {
    pub(crate) const fn call_site(self) -> u32 {
        match self {
            Self::WingWreckModel => 0x417c3e,
            Self::SmokeX => 0x417d41,
            Self::MiddleWreckModel => 0x417ee9,
            Self::FinalWreckModel => 0x418084,
        }
    }
}
/// The existing IslandWorld allocator contracts apply unchanged. In particular
/// wreck() draws five fields only after successful allocation and runs40D960
/// twice, clearing trail age after each. Model RNG is drawn by this timeline.
pub(crate) trait InterstageWorld: IslandWorld {
    fn camera_y(&self) -> i32;
    fn set_camera_y(&mut self, y: i32) -> Result<(), String>;
    fn add_camera_pitch(&mut self, delta: i16) -> Result<(), String>;
    ///401170,4010F0(0),4012F0(roll),4014F0(pitch),4013F0(-yaw), in order.
    fn begin_scene_basis(&mut self, slot: usize) -> Result<(), String>;
    ///401220, with the prepared source basis, no camera/world resampling.
    fn transform_local(&mut self, point: [i32; 3]) -> Result<[i32; 3], String>;
    ///4011F0: restore the previous source transform basis.
    fn end_scene_basis(&mut self) -> Result<(), String>;
    ///Write only C6BEA0; preserve C6D2AC on the320/352 burst.
    fn shake_second(&mut self, value: i32) -> Result<(), String>;
    ///Exact453610 source draw. Kept separate from IslandRandom's C9 sites.
    fn interstage_random(&mut self, site: InterstageRandom) -> Result<u32, String>;
}
fn sample(
    w: &mut impl InterstageWorld,
    slot: usize,
    model: i32,
    track: &'static str,
    tick: usize,
) -> Result<(), String> {
    w.set_scene_model(slot, model)?;
    w.sample_object(slot, track, tick)
}
fn city_blast(w: &mut impl InterstageWorld, slot: usize) -> Result<(), String> {
    let [x, _, z] = w.scene_position(slot)?;
    w.blast(0x37c, [x, -0x400000, z])?;
    w.blast(0x25b, [x, 0, z])?;
    w.shake(8, 4)
}
fn local_item(w: &mut impl InterstageWorld, model: i32, local: [i32; 3]) -> Result<(), String> {
    let q = w.transform_local(local)?;
    let p = w.scene_position(1)?;
    w.item(
        model,
        std::array::from_fn(|i| q[i].wrapping_add(p[i])),
        None,
    )?;
    Ok(())
}
fn wrecks(
    w: &mut impl InterstageWorld,
    count: usize,
    position: [i32; 3],
    site: InterstageRandom,
) -> Result<(), String> {
    for _ in 0..count {
        let model = 0x382 + (w.interstage_random(site)? & 3) as i32;
        w.wreck(model, position)?;
    }
    Ok(())
}
pub(crate) fn advance(
    scene: InterstageScene,
    tick: usize,
    w: &mut impl InterstageWorld,
) -> Result<(), String> {
    let descriptor = crate::interstage_descriptors::INTERSTAGE
        .iter()
        .find(|d| d.scene == scene)
        .ok_or("campaign descriptor absent")?;
    advance_tracks(scene, tick, descriptor.tracks, w)
}
/// Names follow the PC's track slots. Slot 0 is the camera, which the caller
/// has already sampled. Each scene checks its whole list before it starts.
fn advance_tracks(
    scene: InterstageScene,
    tick: usize,
    tracks: &[&'static str],
    w: &mut impl InterstageWorld,
) -> Result<(), String> {
    use InterstageScene::*;
    let mismatch = || format!("{scene:?} has {} ordered tracks", tracks.len());
    match scene {
        CityChase => {
            let &[
                _camera,
                taxi_a,
                truck,
                loaded_truck,
                taxi_b,
                blue_car,
                black_car_a,
                black_car_b,
            ] = tracks
            else {
                return Err(mismatch());
            };
            w.set_camera_y(w.camera_y() >> 1)?;
            if tick >= 400 {
                return Ok(());
            }
            w.set_scene_count(33)?;
            sample(w, 26, 0x350, taxi_a, tick)?;
            if tick == 202 {
                city_blast(w, 26)?;
            }
            sample(w, 27, 0x352, truck, tick)?;
            sample(w, 28, 0x351, loaded_truck, tick)?;
            sample(w, 29, 0x350, taxi_b, tick)?;
            if tick == 298 {
                city_blast(w, 29)?;
            }
            sample(w, 30, 0x34f, blue_car, tick)?;
            if tick == 254 {
                city_blast(w, 30)?;
            }
            sample(w, 31, 0x34e, black_car_a, tick)?;
            sample(w, 32, 0x34e, black_car_b, tick)?;
        }
        NavalEscape => {
            let &[_camera, hovercraft, helicopter_a, helicopter_b, motorboat] = tracks else {
                return Err(mismatch());
            };
            if w.camera_y() > -0xd00000 {
                w.set_camera_y(-0xd00000)?;
            }
            w.set_scene_count(4)?;
            for (slot, model, track) in [
                (0, 0x353, hovercraft),
                (1, 0x356, helicopter_a),
                (2, 0x356, helicopter_b),
                (3, 0x355, motorboat),
            ] {
                sample(w, slot, model, track, tick)?;
            }
        }
        WingDeparture => {
            let &[_camera, wing] = tracks else {
                return Err(mismatch());
            };
            w.add_camera_pitch(-0x800)?;
            w.set_scene_count(17)?;
            sample(w, 16, 0x358, wing, tick)?;
        }
        IslandArrival => {
            let &[
                _camera,
                lead_craft,
                helicopter_a,
                helicopter_b,
                motorboat,
                helicopter_c,
            ] = tracks
            else {
                return Err(mismatch());
            };
            w.set_scene_count(6)?;
            for (slot, model, track) in [
                (1, 0x354, lead_craft),
                (2, 0x356, helicopter_a),
                (3, 0x356, helicopter_b),
                (4, 0x355, motorboat),
                (5, 0x356, helicopter_c),
            ] {
                sample(w, slot, model, track, tick)?;
            }
        }
        WingCrash => {
            let &[_camera, wing, bike_a, bike_b] = tracks else {
                return Err(mismatch());
            };
            crash(tick, [wing, bike_a, bike_b], w)?
        }
    }
    Ok(())
}
fn crash(
    tick: usize,
    [wing, bike_a, bike_b]: [&'static str; 3],
    w: &mut impl InterstageWorld,
) -> Result<(), String> {
    w.set_scene_count(4)?;
    w.sample_object(1, wing, tick)?;
    w.begin_scene_basis(1)?;
    let mut argument_tick = tick;
    if tick == 0x88 || tick == 0xa8 {
        let x = if tick == 0xa8 { -0xf80000 } else { 0xf80000 };
        let q = w.transform_local([x, 0, -0x1580000])?;
        let p = w.scene_position(1)?;
        let at = std::array::from_fn(|i| q[i].wrapping_add(p[i]));
        w.blast(0x37d, at)?;
        wrecks(w, 8, at, InterstageRandom::WingWreckModel)?;
        w.shake(8, 8)?;
        //17C3A/17CFD genuinely overwrite/reload the argument spill with8.
        argument_tick = 8;
    }
    if argument_tick > 0x88 && argument_tick < 399 {
        if argument_tick & 1 == 0 {
            for _ in 0..5 {
                let x = ((w.interstage_random(InterstageRandom::SmokeX)? & 0x3f) as i32 - 0x20)
                    .wrapping_mul(0x80000);
                local_item(w, 0x23f, [x, -0x100000, -0x1580000])?;
            }
        }
        if argument_tick & 3 == 0 {
            local_item(w, 0x240, [0xf80000, -0x100000, -0x1580000])?;
            if argument_tick > 0xb8 {
                local_item(w, 0x240, [-0xf80000, -0x100000, -0x1580000])?;
            }
        }
    }
    if argument_tick == 0x140 || argument_tick == 0x160 {
        w.sound(0x13, 0x80, 0x1800)?;
        let p = w.scene_position(1)?;
        w.blast(0x37c, p)?;
        wrecks(w, 8, p, InterstageRandom::MiddleWreckModel)?;
        w.shake_second(4)?;
        argument_tick = 8;
    }
    if argument_tick == 399 {
        let [x, y, z] = w.scene_position(1)?;
        w.blast(0x37b, [x, 0, z])?;
        w.blast(0x25a, [x, 0, z])?;
        wrecks(w, 64, [x, y, z], InterstageRandom::FinalWreckModel)?;
        w.shake(8, 8)?;
        argument_tick = 64;
    }
    w.end_scene_basis()?;
    w.set_scene_model(
        1,
        if tick < 0x90 || (tick < 0xc0 && tick & 8 != 0) {
            0x358
        } else {
            0x359
        },
    )?;
    sample(w, 2, 0x35a, bike_a, argument_tick)?;
    sample(w, 3, 0x35b, bike_b, argument_tick)?;
    Ok(())
}

