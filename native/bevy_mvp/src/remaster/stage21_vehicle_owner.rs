//!Callback-specific motion scratch for a Stage21 vehicle whose actual model,
//!placement and angles are already owned by its Prop. The motion clock lives
//!here once; no Stage21ObjectHost row may remain mutable after transfer.

#[derive(Clone, Copy, Debug, PartialEq, Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Stage21VehicleMotion {
    pub start_tick: i16,
    pub speed: i16,
    pub movement_channel_plus_one: i16,
    pub engine_channel_plus_one: i16,
}
impl Stage21VehicleMotion {
    ///Inputs come from the actual initialized source row, not guessed defaults.
    pub(crate) fn from_initialized(
        start_tick: i16,
        speed: i16,
        movement_channel: i16,
        engine_channel: i16,
    ) -> Self {
        Self {
            start_tick,
            speed,
            movement_channel_plus_one: movement_channel,
            engine_channel_plus_one: engine_channel,
        }
    }
}
