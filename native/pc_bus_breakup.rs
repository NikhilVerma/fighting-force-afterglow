//! Bus destruction timeline from PC0040c6c0. Effect requests are ordered;
//! the host owns pools and must execute them before advancing another object.
use crate::{pc_scene_static_initializer::SourceSceneObject, pc_stage_control::PlayerGate};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BusEffect {
    Sound { volume: i32 }, // source sound0x13, pitch0x1800
    Blast { model: i32, position: [i32;3] },
    /// Each fragment draws its model before allocation, then five words only
    /// on successful allocation. Each gets two0040d960 entry updates.
    SmallFragments { phase: u8, position: [i32;3], count: usize },
    Shake { strength: i32, duration: i32 },
    GroundBlast { position: [i32;3] }, //0040f190 model0x25b
    ///48 iterations: one model draw followed by0040f1f0 for that model.
    FinalFragments { position: [i32;3], count: usize },
    Tire { position: [i32;3], heading: u16 }, //0040f3a0 model0x210
}

/// Return effects in source call order. No RNG is consumed here: the host
/// must preserve the per-allocation draw contract while executing requests.
pub fn advance(object: &mut SourceSceneObject, locked: &mut bool, players: &PlayerGate) -> Vec<BusEffect> {
    let frame = object.initializer.at_1a;
    if frame == 0 { return Vec::new(); }
    if frame == 1 {
        if players.crossed_z(0xf9000000u32 as i32) { object.initializer.at_1a = 2; }
        return Vec::new();
    }
    let mut effects = Vec::new();
    if let Some((x, volume)) = match frame {
        2 => Some((-0x02000000,0x80)),
        8 => Some((-0x01000000,0x94)),
        16 => Some((0,0xa8)),
        24 => Some((0x01000000,0x94)),
        32 => Some((0x02000000,0x80)),
        _ => None,
    } {
        effects.extend([
            BusEffect::Sound { volume },
            BusEffect::Blast { model:0x37d, position:[x,-0x01000000,-0x02280000] },
            BusEffect::SmallFragments { phase:frame as u8, position:[x,-0x00800000,-0x01000000], count:2 },
            BusEffect::Shake { strength:8, duration:4 },
        ]);
    } else if frame == 40 {
        let x = object.position.x;
        let z = object.position.z;
        effects.extend([
            BusEffect::Sound { volume:0xff },
            BusEffect::Blast { model:0x37c, position:[x,-0x01000000,z] },
            BusEffect::GroundBlast { position:[x,0,z] },
            BusEffect::Shake { strength:16, duration:8 },
            BusEffect::FinalFragments { position:[x,object.position.y,z], count:48 },
        ]);
        for (x,z,heading) in [(-0x01e00000,-0x01c80000,0), (0x02200000,-0x01c80000,0),
            (-0x01e00000,-0x00580000,0x8000), (0x02200000,-0x00580000,0x8000)] {
            effects.push(BusEffect::Tire { position:[x,0,z],heading });
        }
        *locked = false;
        object.model_id = 0x10e;
    }
    object.initializer.at_1a = frame.wrapping_add(1);
    effects
}

pub use crate::pc_rng_stream::BUS_BREAKUP_DRAW_SITES as INLINE_DRAW_SITES;

/// Execute only shared scene/fragment pool requests. False means the host
/// still owns sound, shake or physical tire spawning; it must not drop them.
pub fn execute_pool_effect(
    exe: &[u8], effect: &BusEffect, pool: &mut crate::pc_car_final_effects::EffectPool,
    source: &mut dyn crate::pc_rng_stream::RandomWordSource,
) -> Result<bool,String> {
    use crate::pc_car_final_effects::{spawn_scene_model,spawn_fragment,spawn_fragment_with_draw_sources};
    use crate::pc_rng_stream::DrawSource;
    match *effect {
        BusEffect::Blast {model,position} => {spawn_scene_model(pool,model,position);},
        BusEffect::GroundBlast {position} => {spawn_scene_model(pool,0x25b,position);},
        BusEffect::SmallFragments {phase,position,count} => {
            let index = [2,8,16,24,32].iter().position(|value|*value==phase)
                .ok_or("invalid bus fragment burst phase")?;
            let sites = INLINE_DRAW_SITES[index];
            for _ in 0..count {
                let model = 0x386+(source.draw(DrawSource::BusBreakupRandom(sites[0]))? & 3) as i32;
                spawn_fragment_with_draw_sources(exe,pool,model,position,source,
                    std::array::from_fn(|i|DrawSource::BusBreakupRandom(sites[i+1])))?;
            }
        },
        BusEffect::FinalFragments {position,count} => {
            for _ in 0..count {
                let model = 0x386+(source.draw(DrawSource::BusBreakupRandom(0x40ccd3))? & 3) as i32;
                spawn_fragment(exe,pool,model,position,source)?;
            }
        },
        _ => return Ok(false),
    }
    Ok(true)
}

/// Physical tire allocated by0040f3a0, distinct from the scene-effect pool.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct TireLaunch {
    pub position: [i32;3],
    pub heading: i16,
}
impl TireLaunch {
    /// PC file/runtime layout stays at this boundary. The native item owner
    /// retains the resulting motion state instead of aliasing original memory.
    pub fn source_record(self) -> [u8;36] {
        let mut row=[0;36];
        row[..4].copy_from_slice(&0x210i32.to_le_bytes());
        for (axis,value) in self.position.into_iter().enumerate() {
            row[4+axis*4..8+axis*4].copy_from_slice(&value.to_le_bytes());
        }
        for (at,value) in [(0x10,self.heading),(0x18,0x80),(0x1a,0x1980),(0x20,0x40)] {
            row[at..at+2].copy_from_slice(&value.to_le_bytes());
        }
        row
    }
}

/// Caller reserves an available item slot first. A failed allocation must
/// consume no RNG, matching00431130 followed by00453610 in0040f3a0.
pub fn tire_launch(position:[i32;3], heading:u16,
    source:&mut dyn crate::pc_rng_stream::RandomWordSource) -> Result<TireLaunch,String> {
    let word=source.draw(crate::pc_rng_stream::DrawSource::ScriptedPartHeading)?;
    Ok(TireLaunch {position, heading:heading.wrapping_sub(0x1000).wrapping_add((word&0x1fff) as u16) as i16})
}

/// Source collision-control identity and its first linked object, retained as
/// indices.00431ba0 chooses the first static object inside inclusive bounds.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct BusBinding {
    pub control_record: usize,
    pub object_slot: usize,
}
impl BusBinding {
    pub fn from_map(map:&crate::pc_level_data::StageMap, objects:&[SourceSceneObject]) -> Result<Self,String> {
        let control_record=crate::pc_level_data::CollisionControls::from_records(&map.collision_records)
            .floor.ok_or("bus sequence has no retained floor control")?;
        let crate::pc_level_data::CollisionGeometry::Rectangle {min_x,max_x,min_z,max_z}=
            map.collision_records[control_record].geometry else {return Err("bus control has no object-link rectangle".into());};
        let object_slot=objects.iter().position(|object| {
            let x=object.position.x>>16;let z=object.position.z>>16;
            min_x<=x && x<=max_x && min_z<=z && z<=max_z
        }).ok_or("bus control has no linked static object")?;
        if objects[object_slot].model_id != 0x10d {
            return Err(format!("bus control linked unexpected model{}",objects[object_slot].model_id));
        }
        Ok(Self{control_record,object_slot})
    }

    ///0042cce0 opcode9. Caller publishes the returned collision-control
    ///value and owns ordinary event-header/spawn scheduling.
    pub fn install(self, objects:&mut [SourceSceneObject], locked:&mut bool) -> Result<i16,String> {
        let object=objects.get_mut(self.object_slot).ok_or("bus object slot no longer exists")?;
        object.initializer.at_1a=1;
        *locked=true;
        Ok(0)
    }
}
