//!41D090/41DCE0/41E1A0/41E280, streamed through actual owners/services.
use crate::{
    pc_collision_math::{cos, sin},
    pc_level_data::pe_offset,
};
#[derive(Clone, Copy, Debug)]
pub struct FountainParameters {
    pub jet_height: i32,
    pub vertical_delta: i32,
    pub mist_offset: i32,
}
#[derive(Clone, Copy, Debug)]
pub struct CarParameters {
    pub narrow_half_width: i32,
    pub smoke_z_offset: i32,
    pub wide_half_width: i32,
}
fn image_word(exe: &[u8], va: u32) -> Result<i32, String> {
    let at = pe_offset(exe, va)?;
    Ok(i32::from_le_bytes(
        exe.get(at..at + 4)
            .ok_or("short scene callback parameter")?
            .try_into()
            .unwrap(),
    ))
}
impl FountainParameters {
    pub fn from_executable(exe: &[u8]) -> Result<Self, String> {
        Ok(Self {
            jet_height: image_word(exe, 0x4676b8)?,
            vertical_delta: image_word(exe, 0x4676bc)?.wrapping_neg(),
            mist_offset: image_word(exe, 0x4676c0)?,
        })
    }
}
impl CarParameters {
    pub fn from_executable(exe: &[u8]) -> Result<Self, String> {
        Ok(Self {
            narrow_half_width: image_word(exe, 0x4677c8)?,
            smoke_z_offset: image_word(exe, 0x4677cc)?,
            wide_half_width: image_word(exe, 0x4677d0)?,
        })
    }
}
pub trait Scene {
    fn position(&self) -> [i32; 3];
    fn set_position(&mut self, v: [i32; 3]);
    fn set_model(&mut self, model: i32);
    fn tick(&self) -> i32;
}
pub trait Audio {
    fn play(&mut self, sample: i32, volume: i32, pitch: i32) -> Result<i32, String>;
    fn spatial(&mut self, point: [i32; 3]) -> Result<(i32, i32), String>;
    fn volume(&mut self, channel: i32, volume: i32, pan: i32) -> Result<(), String>;
    fn stop(&mut self, channel: i32) -> Result<(), String>;
}
pub trait Fountain: Scene + Audio {
    fn channel_plus_one(&self) -> i16;
    fn set_channel_plus_one(&mut self, v: i16);
    fn random_word(&mut self) -> u32;
    fn trail(&mut self, point: [i32; 3], delta: [i32; 3]) -> Result<(), String>;
    fn mist(&mut self, point: [i32; 3]) -> Result<(), String>;
}
pub fn fountain(
    exe: &[u8],
    parameters: FountainParameters,
    w: &mut impl Fountain,
) -> Result<(), String> {
    if w.channel_plus_one() == 0 {
        let handle = w.play(0x9d, 0, 0x1800)?;
        w.set_channel_plus_one((handle as i16).wrapping_add(1));
    } else {
        let (v, pan) = w.spatial(w.position())?;
        w.volume(
            i32::from(w.channel_plus_one()) - 1,
            v.wrapping_sub(48).clamp(0, 255),
            pan,
        )?;
    }
    let word = w.random_word();
    let angle = (word & 2047) as usize;
    let radius = (word & 31) as i32;
    let p = w.position();
    let point = [
        p[0].wrapping_add(sin(exe, angle)?.wrapping_mul(radius)),
        p[1].wrapping_sub(parameters.jet_height),
        p[2].wrapping_sub(cos(exe, angle)?.wrapping_mul(radius)),
    ];
    w.trail(point, [0, parameters.vertical_delta, 0])?;
    if w.tick() & 3 == 0 {
        let mut mist = point;
        mist[1] = mist[1].wrapping_sub(parameters.mist_offset);
        w.mist(mist)?;
    }
    Ok(())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedChannel {
    PimpcarEngine,
    PimpcarDrive,
    PimpcarSecondary,
    DepartingTruck,
}
pub trait SharedAudio: Audio {
    fn channel(&self, kind: SharedChannel) -> i32;
    fn set_channel(&mut self, kind: SharedChannel, value: i32);
}
pub trait Pimpcar: Scene + SharedAudio {
    fn acceleration_frames(&self) -> i16;
    fn set_acceleration_frames(&mut self, v: i16);
    fn random_word(&mut self) -> u32;
    fn mist(&mut self, point: [i32; 3]) -> Result<(), String>;
    fn first_control(&self) -> Result<usize, String>;
    fn vehicle_contact(&mut self, record: usize) -> Result<(), String>;
    fn rebuild_police_car(&mut self, record: usize) -> Result<(), String>;
}
fn car_mist(parameters: CarParameters, width: i32, w: &mut impl Pimpcar) -> Result<(), String> {
    let p = w.position();
    let left = w.random_word();
    w.mist([
        p[0].wrapping_sub(((left & 63) as i32) << 16)
            .wrapping_sub(width),
        p[1],
        p[2].wrapping_add(parameters.smoke_z_offset),
    ])?;
    let p = w.position();
    let right = w.random_word();
    w.mist([
        p[0].wrapping_add(((right & 63) as i32) << 16)
            .wrapping_add(width),
        p[1],
        p[2].wrapping_add(parameters.smoke_z_offset),
    ])
}
pub fn pimpcar(parameters: CarParameters, w: &mut impl Pimpcar) -> Result<(), String> {
    use SharedChannel::*;
    let control = w.first_control()?;
    let tick = w.tick();
    if tick == 1 {
        let h = w.play(0x94, 0, 0x1800)?;
        w.set_channel(PimpcarEngine, h);
        let h = w.play(0x85, 0, 0x1900)?;
        w.set_channel(PimpcarSecondary, h);
        let mut point = w.position();
        point[2] = 0x1000000;
        let (v, pan) = w.spatial(point)?;
        let v = v.wrapping_sub(80).clamp(0, 255);
        w.volume(w.channel(PimpcarEngine), v, pan)?;
        w.volume(
            w.channel(PimpcarSecondary),
            v.wrapping_sub(128).clamp(0, 255),
            pan,
        )?;
        return w.vehicle_contact(control);
    }
    if tick > 99 {
        if tick < 130 {
            if tick & 1 != 0 {
                car_mist(parameters, parameters.narrow_half_width, w)?;
            }
            if tick == 110 {
                let h = w.play(0x93, 0, 0x1200)?;
                w.set_channel(PimpcarDrive, h);
            } else if tick > 109 {
                let (v, pan) = w.spatial(w.position())?;
                w.volume(w.channel(PimpcarDrive), v, pan)?;
                return w.vehicle_contact(control);
            }
        } else if tick < 200 {
            let (v, pan) = w.spatial(w.position())?;
            w.volume(w.channel(PimpcarDrive), v, pan)?;
            if tick & 2 != 0 {
                car_mist(parameters, parameters.wide_half_width, w)?;
            }
            let mut p = w.position();
            p[2] = p[2].wrapping_sub(i32::from(w.acceleration_frames()).wrapping_mul(0x30000));
            w.set_position(p);
            w.set_acceleration_frames(w.acceleration_frames().wrapping_add(1));
            return w.vehicle_contact(control);
        } else {
            w.stop(w.channel(PimpcarDrive))?;
            w.set_model(0x2ed);
            let mut p = w.position();
            p[2] = 0x1000000;
            w.set_position(p);
            w.rebuild_police_car(control)?;
        }
    }
    w.vehicle_contact(control)
}
pub trait DepartingTruck: Scene + SharedAudio {
    fn departed(&self) -> bool;
    fn set_departed(&mut self);
    fn speed(&self) -> i16;
    fn set_speed(&mut self, v: i16);
    fn gate_blocked(&mut self, z: i32) -> Result<bool, String>;
}
pub fn departing_truck(w: &mut impl DepartingTruck) -> Result<(), String> {
    use SharedChannel::DepartingTruck as Channel;
    if !w.departed() {
        if w.gate_blocked(0x6000000)? {
            return Ok(());
        }
        w.set_departed();
        w.set_speed(0);
        let h = w.play(0x93, 0, 0x1200)?;
        w.set_channel(Channel, h);
    }
    let speed = w.speed().wrapping_add(1).min(48);
    w.set_speed(speed);
    let mut p = w.position();
    p[0] = p[0].wrapping_add(i32::from(speed) << 16);
    w.set_position(p);
    let (v, pan) = w.spatial(w.position())?;
    w.volume(w.channel(Channel), v.wrapping_add(24).clamp(0, 255), pan)?;
    if w.position()[0] > 0x15000000 {
        w.set_model(0x37);
        w.stop(w.channel(Channel))?;
    }
    Ok(())
}
pub trait TrainingCar: Scene + Audio {
    fn heading(&self) -> u16;
    fn base(&self) -> [i16; 2];
    fn channel_plus_one(&self) -> i16;
    fn set_channel_plus_one(&mut self, v: i16);
    fn enabled(&self) -> bool;
    fn random_word(&mut self) -> u32;
    fn grenade(&mut self, point: [i32; 3], heading: i16) -> Result<(), String>;
}
pub fn training_car(exe: &[u8], w: &mut impl TrainingCar) -> Result<(), String> {
    if w.channel_plus_one() == 0 {
        let h = w.play(0x92, 0, 0x1800)?;
        w.set_channel_plus_one((h as i16).wrapping_add(1));
    }
    let angle = ((w.heading() as i16 as i32 >> 5) & 2047) as usize;
    let tick = w.tick() as u32;
    let base = w.base();
    let travel = if tick & 256 == 0 {
        (tick & 255) as i32
    } else {
        256 - (tick & 255) as i32
    };
    let mut p = w.position();
    p[0] = (i32::from(base[0]) << 16).wrapping_add(
        sin(exe, (angle + 512) & 2047)?
            .wrapping_mul(128)
            .wrapping_mul(travel),
    );
    p[2] = (i32::from(base[1]).wrapping_add(if tick & 256 == 0 { 0 } else { 512 }) << 16)
        .wrapping_add(sin(exe, angle)?.wrapping_mul(128).wrapping_mul(travel));
    w.set_position(p);
    let (v, pan) = w.spatial(w.position())?;
    if w.channel_plus_one() != 0 {
        w.volume(i32::from(w.channel_plus_one()) - 1, v, pan)?;
    }
    let p = w.position();
    if w.enabled() && tick & 15 == 0 && p[0] > -0x7300000 && p[0] < 0 {
        let heading = ((w.random_word() & 8191) as i32 - 4096) as i16;
        w.grenade(p, heading)?;
    }
    Ok(())
}

///4041A0 differs from404140: co-op is released by ANY living player strictly
///beyond the threshold; solo equality is already released.
pub fn gate_blocked_z(players: &crate::pc_stage_control::PlayerGate, threshold: i32) -> bool {
    if players.player_count == 1 {
        players.positions[0].1 < threshold
    } else {
        !(players.health[0] > 0 && players.positions[0].1 > threshold)
            && !(players.health[1] > 0 && players.positions[1].1 > threshold)
    }
}

///41E030 is the live2ED successor of41DCE0, retaining the same car/audio owners.
pub trait PoliceCar: Scene + SharedAudio {
    fn first_control(&self) -> Result<usize, String>;
    fn vehicle_contact(&mut self, record: usize) -> Result<(), String>;
    fn pitch(&mut self, channel: i32, frequency: i32) -> Result<(), String>;
}
pub fn police_car(w: &mut impl PoliceCar) -> Result<(), String> {
    let record = w.first_control()?;
    w.vehicle_contact(record)?;
    let mut p = w.position();
    p[2] = p[2].wrapping_sub(0x800000);
    w.set_position(p);
    let frequencies = match p[2] {
        -0x39000000 => Some((0x17f0, 0x18c0)),
        -0x21000000 => Some((0x17e0, 0x1880)),
        _ => None,
    };
    if let Some((engine, secondary)) = frequencies {
        w.pitch(w.channel(SharedChannel::PimpcarEngine), engine)?;
        w.pitch(w.channel(SharedChannel::PimpcarSecondary), secondary)?;
    }
    let (v, pan) = w.spatial(w.position())?;
    let engine = v.wrapping_sub(80).clamp(0, 255);
    w.volume(w.channel(SharedChannel::PimpcarEngine), engine, pan)?;
    w.volume(
        w.channel(SharedChannel::PimpcarSecondary),
        engine.wrapping_sub(48).clamp(0, 255),
        pan,
    )?;
    //The second scan is independent: synchronous409210 may mutate live rows.
    let record = w.first_control()?;
    w.vehicle_contact(record)?;
    if w.position()[2] < -0x45000000 {
        w.set_model(0x37);
        w.stop(w.channel(SharedChannel::PimpcarEngine))?;
        w.stop(w.channel(SharedChannel::PimpcarSecondary))?;
    }
    Ok(())
}
