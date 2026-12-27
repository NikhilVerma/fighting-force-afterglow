//! Actual second36-byte scene row appended beside the stopped type17 body.
//! The bodyProp owns its fields; this value owns ONLY the distinct following
//! row. Render entities are disposable views and never own another position.
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VehicleBodyPair{
    ///Body+20 is overwritten to−128 by the final callback.
    pub body_vertical_speed:i16,
    ///Body+1C phase and+1E loop token, distinct from following+1E.
    pub body_phase:i16,
    pub body_channel_plus_one:i16,
    pub following_model:i32,
    pub following_position:[i32;3],
    pub following_heading:i16,
    ///43DAA0 reads body+42 = following+1E, not body's own alarm token.
    pub following_sound_channel:i16,
}
impl VehicleBodyPair{
    pub fn stopped_handoff(position:[i32;3],heading:i16,body_channel_plus_one:i16)->Self{
        //42BD70 writes41/XYZ/heading. Allotherfollowingfieldsretain431BA0's
        //zeroed static-slab values;41hasnoaudio-writing updater here.
        Self{body_vertical_speed:0,body_phase:0,body_channel_plus_one,following_model:0x41,following_position:position,following_heading:heading,following_sound_channel:0}
    }
}
#[path="vehicle_following_visual.rs"]
pub(crate) mod visual;
