//! Source4181E0 island destruction, streamed against canonical scene/pool owners.
//!The caller owns the cinematic clock, real CCT tracks and presentation.
use fighting_force_pc_core::pc_collision_math::{cos, sin};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IslandRandom {
    SmokeEarly,
    SmokeLate,
    SmokeLarge,
    WreckModel,
}
impl IslandRandom {
    pub(crate) fn site(self) -> u32 {
        match self {
            Self::SmokeEarly => 0x418361,
            Self::SmokeLate => 0x4183cc,
            Self::SmokeLarge => 0x418413,
            Self::WreckModel => 0x418a33,
        }
    }
}
///All services are mandatory and synchronous. A host must borrow the actual
///row/pool for each operation; no cloned scene or queued allocation fallback.
pub(crate) trait IslandWorld {
    fn set_scene_count(&mut self, count: usize) -> Result<(), String>;
    fn scene_position(&self, slot: usize) -> Result<[i32; 3], String>;
    fn set_scene_model(&mut self, slot: usize, model: i32) -> Result<(), String>;
    fn set_scene_y(&mut self, slot: usize, y: i32) -> Result<(), String>;
    fn add_scene_roll(&mut self, slot: usize, delta: i16) -> Result<(), String>;
    fn random(&mut self, source: IslandRandom) -> Result<u32, String>;
    ///431160 first-free64 item allocation with current camera yaw. Full is
    ///ordinary None; it does not suppress the caller's preceding random draw.
    fn item(
        &mut self,
        model: i32,
        position: [i32; 3],
        heading: Option<u16>,
    ) -> Result<Option<usize>, String>;
    ///Zeroed first-free111 effect allocation (C6ACC4), separate from items.
    fn blast(&mut self, model: i32, position: [i32; 3]) -> Result<Option<usize>, String>;
    ///Allocate first; only success draws five fields and performs the real
    ///two40D960 entry calls, resetting trail age after each. See pool helper.
    fn wreck(&mut self, model: i32, position: [i32; 3]) -> Result<Option<usize>, String>;
    fn sound(&mut self, id: i32, volume: i32, pitch: i32) -> Result<(), String>;
    fn shake(&mut self, first: i32, second: i32) -> Result<(), String>;
    ///404610 object sample. The timeline picks the track from its ordered slot.
    fn sample_object(
        &mut self,
        slot: usize,
        track: &'static str,
        tick: usize,
    ) -> Result<(), String>;
}
///The world that owns the C9 resources also gives their order.
pub(crate) trait IslandTracks: IslandWorld {
    ///Track names in the order that4172B0 stores them at C79860.
    fn ordered_tracks(&self) -> Result<&'static [&'static str], String>;
}
fn smoke(
    exe: &[u8],
    w: &mut impl IslandWorld,
    model: i32,
    y: i32,
    source: IslandRandom,
) -> Result<(), String> {
    let angle = w.random(source)? as usize & 0x7ff;
    let p = w.scene_position(1)?;
    w.item(
        model,
        [
            p[0].wrapping_add(sin(exe, angle)?.wrapping_mul(0x200)),
            y,
            p[2].wrapping_sub(cos(exe, angle)?.wrapping_mul(0x200)),
        ],
        None,
    )?;
    Ok(())
}
pub(crate) fn advance(exe: &[u8], tick: usize, w: &mut impl IslandTracks) -> Result<(), String> {
    if tick >= 800 {
        return Err("island timeline ended at authored tick800".into());
    }
    //4181E0 passes slots2..5 to404610. It never samples slot1.
    let &[
        _camera,
        _unused,
        helicopter,
        bike_a,
        bike_b,
        last_helicopter,
    ] = w.ordered_tracks()?
    else {
        return Err("island timeline requires six ordered C9 tracks".into());
    };
    w.set_scene_count(6)?;
    w.set_scene_model(0, if tick < 500 { 0x1bc } else { 0x1be })?;
    if tick > 500 && tick < 630 {
        let y = w.scene_position(1)?[1].wrapping_add(((tick as i32) - 500).wrapping_mul(0x2000));
        w.set_scene_y(1, y.min(0x2f00000))?;
        w.add_scene_roll(1, ((tick - 500) >> 1) as i16)?;
    }
    //The source retains this Y across its allocator calls.
    let island_y = w.scene_position(1)?[1];
    let columns = [
        [-0x500000, -0x5800000],
        [0xb80000, -0x4a80000],
        [-0x500000, -0x3900000],
        [0x380000, -0x2600000],
    ];
    if tick & 1 == 0 {
        for [x, z] in columns {
            w.item(0x23f, [x, -0xc00000, z], None)?;
        }
    }
    if tick & 31 == 0 {
        for [x, z] in columns {
            w.item(0x240, [x, -0xc00000, z], None)?;
        }
    }
    if tick > 200 && tick < 495 {
        smoke(
            exe,
            w,
            0x23f,
            island_y.wrapping_sub(0x5800000),
            IslandRandom::SmokeEarly,
        )?;
    }
    if tick > 495 && tick < 630 {
        for _ in 0..2 {
            smoke(
                exe,
                w,
                0x23f,
                island_y.wrapping_sub(0x5800000),
                IslandRandom::SmokeLate,
            )?;
        }
        smoke(
            exe,
            w,
            0x240,
            island_y.wrapping_sub(0x5800000),
            IslandRandom::SmokeLarge,
        )?;
    }
    w.set_scene_model(1, if tick < 632 { 0x1bf } else { 0x37 })?;
    if let Some(y) = match tick {
        470 => Some(-0x2e00000),
        475 => Some(-0x3400000),
        480 => Some(-0x3800000),
        485 => Some(-0x3c00000),
        490 => Some(-0x4000000),
        _ => None,
    } {
        w.sound(0x13, 0xc0, 0x1800)?;
        w.blast(0x37d, [0x600000, y, 0x2b00000])?;
    }
    if tick == 500 {
        let p = [0x600000, -0x3800000, 0x2b00000];
        w.sound(0x13, 0xff, 0x1800)?;
        w.blast(0x37d, p)?;
        w.blast(0x25b, p)?;
        w.shake(0x10, 0x10)?;
        for y in [-0x3c00000, -0x2e00000] {
            for (x, z, yaw) in [
                (0x880000, 0x2880000, 0x2000),
                (0x380000, 0x2d80000, 0xa000),
                (0x900000, 0x2e00000, 0x6000),
                (0x380000, 0x2800000, 0xe000),
            ] {
                w.item(0x1c0, [x, y, z], Some(yaw))?;
            }
        }
    }
    if tick == 600 || tick == 620 {
        w.sound(0x13, 0xc0, 0x1800)?;
        let z = w.scene_position(1)?[2];
        let p = [0x2000000, island_y.wrapping_sub(0x5000000), z];
        w.blast(0x37c, p)?;
        w.blast(0x25b, p)?;
        w.shake(8, 8)?;
    }
    if tick == 630 {
        w.sound(0x13, 0xff, 0x1800)?;
        let p = [
            0x2800000,
            island_y.wrapping_sub(0x5000000),
            w.scene_position(1)?[2],
        ];
        w.blast(0x37b, p)?;
        w.blast(0x25a, p)?;
        for _ in 0..64 {
            //Selector draw occurs even with a full effect pool; nested five
            //draws belong only to successfully reserved real fragment slots.
            let model = 0x382 + (w.random(IslandRandom::WreckModel)? & 3) as i32;
            w.wreck(model, p)?;
        }
        w.shake(0x10, 0x10)?;
    }
    if tick < 600 {
        for (slot, track) in [
            (2, helicopter),
            (3, bike_a),
            (4, bike_b),
            (5, last_helicopter),
        ] {
            w.set_scene_model(
                slot,
                if slot == 2 {
                    0x356
                } else if slot == 5 {
                    0x357
                } else {
                    0x35a
                },
            )?;
            w.sample_object(slot, track, tick)?;
        }
    }
    Ok(())
}

///Meaningful40D1E0 motion fields; this is the item's sole motion owner at
///integration, not a second position/heading clock beside WorldItems.
pub(crate) use fighting_force_pc_core::pc_island_fragment::Motion as IslandFragmentMotion;
pub(crate) trait FragmentWorld {
    fn position(&self) -> [i32; 3];
    fn heading(&self) -> u16;
    fn pitch(&self) -> i16;
    fn motion(&self) -> IslandFragmentMotion;
    fn smoke(&mut self, position: [i32; 3]) -> Result<(), String>;
    fn initial_speed_word(&mut self) -> Result<u32, String>;
    fn write(
        &mut self,
        position: [i32; 3],
        pitch: i16,
        motion: IslandFragmentMotion,
    ) -> Result<(), String>;
}
pub(crate) fn advance_fragment(exe: &[u8], w: &mut impl FragmentWorld) -> Result<(), String> {
    let mut p = w.position();
    let mut m = w.motion();
    let mut pitch = w.pitch();
    if m.emits_smoke() {
        w.smoke(p)?;
    }
    fighting_force_pc_core::pc_island_fragment::advance(
        exe,
        &mut p,
        w.heading(),
        &mut pitch,
        &mut m,
        || w.initial_speed_word(),
    )?;
    w.write(p, pitch, m)
}
