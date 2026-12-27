//! PC 0043c240 KICK4 impact on object models 0x248/0x249.
//!
//! The caller supplies 00438fb0's joint-four/eight world point. Object
//! selection, allocators, the angle draw, and writes remain source ordered.

use crate::pc_audio::SoundRequest;
use crate::pc_car_final_effects::spawn_scene_model;
use crate::pc_collision_math::approximate_distance;
use crate::pc_impact_effects::ImpactParticlePool;
use crate::pc_rng_stream::{DrawSource, RandomWordSource};
use crate::pc_spawn_item::ItemPool;
use crate::pc_stage_initial_state::item_default_use_count;
use crate::pc_stage_world::WorldObject;

///Pure43C240 rules, shared by the live semantic host and old record verifier.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum WallScreen{First,Second}
impl WallScreen{
    pub fn from_model(model:i32)->Option<Self>{match model{0x248=>Some(Self::First),0x249=>Some(Self::Second),_=>None}}
    pub fn model(self)->i16{match self{Self::First=>0x248,Self::Second=>0x249}}
    pub fn broken_heading(self)->u16{match self{Self::First=>0xc000,Self::Second=>0x8000}}
}
pub const FRAGMENT_MODEL:i32=0x20f;
pub const BREAK_EFFECT:i32=0x37e;
pub const REMOVED_SCREEN_MODEL:i32=0x37;
pub const EFFECT_FRAMES:i32=8;
pub const FRAGMENT_SPEED:i16=0x40;
pub const FRAGMENT_RISE:i16=0x20;
pub const BREAK_SOUND:SoundRequest=SoundRequest{id:0x86,volume:0xff,pitch:0x1800};
pub fn requested_joint(actor_kind:i16,current_action:i32,events:u16)->Option<u8>{
    (current_action==0x27&&events&0x2000!=0).then_some(if actor_kind==2{8}else{4})
}
pub fn within_reach(screen:[i32;3],point:[i32;3])->bool{
    approximate_distance(point[0]>>16,point[2]>>16,screen[0]>>16,screen[2]>>16)<=0xbf
}
pub fn fragment_heading(word:u32)->i16{((word&0x1fff)as i16).wrapping_sub(0x1000)}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KickObjectImpact {
    pub object_index: usize,
    pub scene_slot: Option<usize>,
    pub item_slot: usize,
    pub pitch_word: u32,
    pub sound: SoundRequest,
}

/// Scans in live PC object order and applies only the first close match.
/// `00431080` compares shifted integer X/Z coordinates against 0xbf.
pub fn apply(
    objects: &mut [WorldObject],
    joint_world: [i32; 3],
    effects: &mut ImpactParticlePool,
    items: &mut ItemPool,
    source: &mut dyn RandomWordSource,
) -> Result<Option<KickObjectImpact>, String> {
    let Some(index) = objects.iter().position(|object| {
        WallScreen::from_model(object.placement.id).is_some()
            && within_reach([object.placement.x_fixed,object.placement.y_fixed,object.placement.z_fixed],joint_world)
    }) else { return Ok(None) };
    let object = &mut objects[index];
    let position = [object.placement.x_fixed, object.placement.y_fixed,
                    object.placement.z_fixed];
    // 00442600 precedes both allocations in the PC. The host emits the
    // returned request at this player-callback position.
    let sound = SoundRequest { id: 0x86, volume: 0xff, pitch: 0x1800 };
    let scene_slot = spawn_scene_model(&mut effects.records, 0x37e, position);
    let item_slot = items.allocate(
        0x20f, position[0], position[1], position[2], 0,
        item_default_use_count(0x20f),
    ).ok_or("PC KICK4 00431290 full item pool needs adjacent-memory write")?;
    let item = &mut items.records[item_slot];
    item[0x18..0x1c].copy_from_slice(&0x40i32.to_le_bytes());
    item[0x20..0x22].copy_from_slice(&0x20i16.to_le_bytes());
    object.placement.heading = if object.placement.id == 0x248 {
        -0x4000
    } else { i16::MIN };
    let word = source.draw(DrawSource::KickObjectItemAngle)?;
    let old_angle = i16::from_le_bytes(item[0x10..0x12].try_into().unwrap());
    let angle = old_angle.wrapping_add(((word & 0x1fff) as i32 - 0x1000) as i16);
    item[0x10..0x12].copy_from_slice(&angle.to_le_bytes());
    object.placement.id = 0x37;
    Ok(Some(KickObjectImpact {
        object_index: index, scene_slot, item_slot, pitch_word: word, sound,
    }))
}
