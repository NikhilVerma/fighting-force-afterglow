//! Source free-item motion boundary. Gameplay stores an item, not a PC row.
use fighting_force_pc_core::{
    pc_bouncing_item::{BouncingItemEffects, tick_bouncer},
    pc_collision::RuntimeShape,
    pc_audio::SoundRequest,
    pc_spawn_item::{ITEM_BYTES, ItemPool},
};
use super::super::car_breakout::BreakoutPickupSpawn;

/// PC 00432330 leaves the existing heading and writes speed 4 at row +0x18.
/// The row stays private here; 0043c090/0040a2e0 owns all later motion.
#[derive(Clone, Copy, Debug)]
pub struct FreeItemMotion {
    row: [u8; ITEM_BYTES],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FreeItemStep {
    pub model: i32,
    pub position: [i32; 3],
    pub use_count: i16,
    pub bounce_count: i16,
    pub speed: i16,
    pub sounds: Vec<SoundRequest>,
}

impl FreeItemMotion {
    fn allocated(model: i32, position: [i32; 3], heading: i16, uses: i16) -> Self {
        let mut row = [0; ITEM_BYTES];
        row[0..4].copy_from_slice(&model.to_le_bytes());
        for (index, value) in position.into_iter().enumerate() {
            row[4 + index * 4..8 + index * 4].copy_from_slice(&value.to_le_bytes());
        }
        row[16..18].copy_from_slice(&heading.to_le_bytes());
        row[22..24].copy_from_slice(&uses.to_le_bytes());
        Self { row }
    }

    pub(crate) fn set_launch(&mut self, speed: i16, vertical: i16) {
        self.row[24..26].copy_from_slice(&speed.to_le_bytes());
        self.row[32..34].copy_from_slice(&vertical.to_le_bytes());
    }
    pub(crate) fn set_heading(&mut self, heading: i16) {
        self.row[16..18].copy_from_slice(&heading.to_le_bytes());
    }

    pub fn scripted_tire(launch: fighting_force_pc_core::pc_bus_breakup::TireLaunch) -> Self {
        Self { row: launch.source_record() }
    }

    ///The same physical owner survives a verified bottle/token acquisition.
    pub(crate) fn bouncer(model:i32,position:[i32;3],heading:i16,uses:i16)->Self {
        assert!(matches!(model,0x200..=0x202));Self::allocated(model,position,heading,uses)
    }
    pub(crate) fn set_position(&mut self,position:[i32;3]) {
        for (axis,value) in position.into_iter().enumerate(){self.row[4+axis*4..8+axis*4].copy_from_slice(&value.to_le_bytes());}
    }
    pub(crate) fn mark_held(&mut self){self.row[8..12].copy_from_slice(&1i32.to_le_bytes());}
    ///432330 changes XYZ and horizontal4; every other physical field survives.
    pub(crate) fn release_at(&mut self,point:[i32;3]) {
        self.set_position(point);self.row[24..26].copy_from_slice(&4i16.to_le_bytes());
    }
    pub(crate) fn throw_at(&mut self,point:[i32;3],heading:i16,vertical:i16,owner:i16) {
        self.set_position(point);self.set_heading(heading.wrapping_shl(5));
        for (at,value) in [(24,128i16),(26,0x1980),(28,owner),(32,vertical)]{self.row[at..at+2].copy_from_slice(&value.to_le_bytes());}
    }

    pub fn released(model: i32, position: [i32; 3], heading: i16, uses: i16) -> Self {
        let mut motion = Self::allocated(model, position, heading, uses);
        motion.row[24..26].copy_from_slice(&4i16.to_le_bytes());
        motion
    }

    /// 0043ceb0 calls 00431290, then writes the launch speed, vertical
    /// velocity, and collision flag into the newly allocated pickup row.
    pub fn car_breakout(pickup: BreakoutPickupSpawn) -> Self {
        let mut motion = Self::allocated(
            pickup.model_id, pickup.position, pickup.heading, pickup.use_count,
        );
        motion.row[24..26].copy_from_slice(&pickup.source_field_18.to_le_bytes());
        motion.row[32..34].copy_from_slice(&pickup.source_field_20.to_le_bytes());
        motion.row[34..36].copy_from_slice(&pickup.source_field_22.to_le_bytes());
        motion
    }

    /// PC 0044e970's joint-3 throw writes the same 36-byte item pool row
    /// used by 0040a2e0. Keep those offsets inside this source-data boundary.
    pub fn thrown(model: i32, position: [i32; 3], actor_heading: i16, uses: i16, speed: i16, owner: i16) -> Self {
        let mut motion = Self::released(model, position, actor_heading.wrapping_shl(5), uses);
        motion.row[24] = 0x80;
        motion.row[26..28].copy_from_slice(&0x1980i16.to_le_bytes());
        motion.row[28..30].copy_from_slice(&owner.to_le_bytes());
        motion.row[32..34].copy_from_slice(&speed.to_le_bytes());
        motion
    }

    pub fn loose_part(model: i32, position: [i32;3], heading: i16, angle: i16, spin: i16, fields: Option<super::world_items::SourceItemSpawn>) -> Self {
        let mut motion = Self::allocated(model,position,heading,spin);
        motion.row[18..20].copy_from_slice(&angle.to_le_bytes());
        if let Some(fields) = fields {
            for (offset,value) in [(24,fields.field_18),(32,fields.field_20),(34,fields.field_22)] {
                if let Some(value) = value { motion.row[offset..offset+2].copy_from_slice(&value.to_le_bytes()); }
            }
        }
        motion
    }

    pub fn step_loose_wheel(&mut self, executable: &[u8]) -> Result<FreeItemStep,String> {
        fighting_force_pc_core::pc_free_item_physics::tick_wheel_callback_row(executable,
            &mut self.row, fighting_force_pc_core::pc_stage_initial_state::item_default_use_count)?;
        let word = |at| i32::from_le_bytes(self.row[at..at+4].try_into().unwrap());
        let short = |at| i16::from_le_bytes(self.row[at..at+2].try_into().unwrap());
        Ok(FreeItemStep { model: word(0), position: [word(4),word(8),word(12)],
            use_count: short(22),bounce_count: short(30),speed: short(24),sounds: vec![] })
    }

    /// PC 00431160 zeroes the row before 0043e0e0 installs the gate
    /// piece heading and horizontal speed.
    pub fn gate_debris(model: i32, position: [i32; 3], heading: i16, speed: i16) -> Self {
        let mut motion = Self::allocated(model, position, heading, 0);
        motion.row[24..26].copy_from_slice(&speed.to_le_bytes());
        motion
    }

    /// Original model-0x48/0x49 callback 0040bf30. The source pieces stay
    /// in the pool after settling; they are neither pickups nor corpses.
    pub fn step_gate_debris(&mut self, executable: &[u8]) -> Result<FreeItemStep, String> {
        use fighting_force_pc_core::pc_collision_math::{sin, cos};
        let short = |at| i16::from_le_bytes(self.row[at..at+2].try_into().unwrap());
        let model = i32::from_le_bytes(self.row[0..4].try_into().unwrap());
        if !matches!(model, 0x48 | 0x49) { return Err("gate debris callback needs model48/49".into()); }
        let mut spin = short(22).wrapping_add(if model == 0x48 { 0x60 } else { 0x40 });
        let mut angle = short(18).wrapping_sub(spin);
        let speed = short(24);
        let heading = (short(16) as u16 >> 5) as usize;
        let mut position = std::array::from_fn::<_,3,_>(|axis|
            i32::from_le_bytes(self.row[4+axis*4..8+axis*4].try_into().unwrap()));
        position[0] = position[0].wrapping_sub(sin(executable, heading)?.wrapping_mul(i32::from(speed)) >> 1);
        position[2] = position[2].wrapping_add(cos(executable, heading)?.wrapping_mul(i32::from(speed)) >> 1);
        self.row[24..26].copy_from_slice(&speed.wrapping_sub(0x40).max(0).to_le_bytes());
        if angle < -0x4000 { angle = -0x4000; spin = -(spin >> 1); }
        self.row[18..20].copy_from_slice(&angle.to_le_bytes());
        self.row[22..24].copy_from_slice(&spin.to_le_bytes());
        for (axis, value) in position.into_iter().enumerate() {
            self.row[4+axis*4..8+axis*4].copy_from_slice(&value.to_le_bytes());
        }
        Ok(FreeItemStep { model, position, use_count: spin, bounce_count: 0,
            speed: speed.wrapping_sub(0x40).max(0), sounds: vec![] })
    }

    
    pub fn tilt_angle(&self) -> i16 { i16::from_le_bytes(self.row[18..20].try_into().unwrap()) }
    pub(crate) fn heading(&self) -> i16 { i16::from_le_bytes(self.row[16..18].try_into().unwrap()) }

    pub fn set_use_count(&mut self, uses: i16) {
        self.row[22..24].copy_from_slice(&uses.to_le_bytes());
    }

    pub fn set_bounce_count(&mut self, bounces: i16) {
        self.row[30..32].copy_from_slice(&bounces.to_le_bytes());
    }

    /// PC 0043a8f0 can change a bottle's model after 00432330 has already
    /// released its item-pool row. Keep the private motion row in sync.
    pub fn set_model_id(&mut self, model_id: i32) {
        self.row[0..4].copy_from_slice(&model_id.to_le_bytes());
    }

    pub fn vertical_speed(&self) -> i16 {
        i16::from_le_bytes(self.row[0x20..0x22].try_into().unwrap())
    }

    pub fn owner_slot(&self) -> i16 {
        i16::from_le_bytes(self.row[0x1c..0x1e].try_into().unwrap())
    }

    pub fn speed(&self) -> i16 {
        i16::from_le_bytes(self.row[24..26].try_into().unwrap())
    }

    /// PC 0040c4c0 owns bottle/drink motion without map or actor contact.
    /// Leave shared RNG to the ascending-slot world dispatcher.
    pub fn step_bouncer(
        &mut self, executable: &[u8],
    ) -> Result<(FreeItemStep, BouncingItemEffects), String> {
        let effects = tick_bouncer(executable, &mut self.row)?;
        let i32_at = |at| i32::from_le_bytes(self.row[at..at + 4].try_into().unwrap());
        let i16_at = |at| i16::from_le_bytes(self.row[at..at + 2].try_into().unwrap());
        Ok((FreeItemStep {
            model: i32_at(0),
            position: [i32_at(4), i32_at(8), i32_at(12)],
            use_count: i16_at(22),
            bounce_count: i16_at(30),
            speed: i16_at(24),
            sounds: Vec::new(),
        }, effects))
    }

    ///40AC60 shares ordinary motion, then decrements the existing fuse field.
    ///No separate grenade clock is stored.
    pub(crate) fn step_grenade_with_contact(&mut self,exe:&[u8],shapes:&[RuntimeShape],
        contact:impl FnMut(i16,[i32;3],i32,&mut[u8;ITEM_BYTES])->Result<i32,String>)
        ->Result<(FreeItemStep,Option<fighting_force_pc_core::pc_grenade_explosion::Burst>),String>{
        let step=fighting_force_pc_core::pc_grenade_explosion::tick_grenade(exe,&mut self.row,shapes,contact)?;
        let word=|at|i32::from_le_bytes(self.row[at..at+4].try_into().unwrap());
        let short=|at|i16::from_le_bytes(self.row[at..at+2].try_into().unwrap());
        Ok((FreeItemStep{model:word(0),position:[word(4),word(8),word(12)],use_count:short(22),
            bounce_count:short(30),speed:short(24),sounds:step.motion_sounds},step.burst))
    }

    pub fn step_with_contact(
        &mut self, executable: &[u8], shapes: &[RuntimeShape],
        mut contact: impl FnMut(i16, [i32; 3], i32) -> Result<i32, String>,
    ) -> Result<FreeItemStep, String> {
        let mut sounds=Vec::new();
        let mut step=self.step_with_callback(executable,shapes,|event|match event{
            fighting_force_pc_core::pc_free_item_physics::FreeItemCallback::Contact{owner,point,model}=>contact(owner,point,model),
            fighting_force_pc_core::pc_free_item_physics::FreeItemCallback::Sound(sound)=>{sounds.push(sound);Ok(0)},
            fighting_force_pc_core::pc_free_item_physics::FreeItemCallback::BottleBreak{..}=>Err("free bottle contact requires a synchronous effect service".into()),
        })?;
        step.sounds=sounds;Ok(step)
    }

    pub(crate) fn step_with_callback(&mut self,executable:&[u8],shapes:&[RuntimeShape],
        mut callback:impl FnMut(fighting_force_pc_core::pc_free_item_physics::FreeItemCallback)->Result<i32,String>)
        ->Result<FreeItemStep,String>{
        let mut pool = ItemPool::empty();
        pool.records[0] = self.row;
        let events = fighting_force_pc_core::pc_free_item_physics::tick_pool_with_callback(
            executable,&mut pool,shapes,|_|0,|event,_|callback(event))?;
        self.row = pool.records[0];
        let i32_at = |at| i32::from_le_bytes(self.row[at..at + 4].try_into().unwrap());
        let i16_at = |at| i16::from_le_bytes(self.row[at..at + 2].try_into().unwrap());
        Ok(FreeItemStep {
            model: i32_at(0),
            position: [i32_at(4), i32_at(8), i32_at(12)],
            use_count: i16_at(22),
            bounce_count: i16_at(30),
            speed: i16_at(24),
            sounds: events.sounds,
        })
    }
}



//The entire physical row is mutable, including fields invisible to the current model.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct FreeItemValue {
    row: Vec<u8>,
}
impl serde::Serialize for FreeItemMotion {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        serde::Serialize::serialize(
            &FreeItemValue {
                row: self.row.to_vec(),
            },
            s,
        )
    }
}
impl<'de> serde::Deserialize<'de> for FreeItemMotion {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let value = <FreeItemValue as serde::Deserialize>::deserialize(d)?;
        let row = value.row.try_into().map_err(|v: Vec<u8>| {
            serde::de::Error::custom(format!(
                "saved free item has{} bytes, expected{ITEM_BYTES}",
                v.len()
            ))
        })?;
        Ok(Self { row })
    }
}


