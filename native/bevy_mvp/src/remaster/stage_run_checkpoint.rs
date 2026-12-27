//!Complete stage clock/sequence values. Content references are checked by the full graph.
use super::*;
use fighting_force_pc_core::{
    pc_helicopter_flight::FlightResponse,
    pc_hover_bike_camera::HoverBikeTracking,
    pc_scripted_sequence::{ScriptedSequenceState, SequenceCommand},
    pc_scripted_sequence_host::ScriptedSequenceHost,
};
use serde::{Deserialize, Deserializer, Serialize};

pub(super) fn required_option<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
pub(super) mod index {
    use serde::{Deserialize, Deserializer, Serializer};
    pub(crate) fn serialize<S: Serializer>(v: &usize, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u64(u64::try_from(*v).map_err(serde::ser::Error::custom)?)
    }
    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<usize, D::Error> {
        usize::try_from(u64::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}
mod optional_index {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub(crate) fn serialize<S: Serializer>(v: &Option<usize>, s: S) -> Result<S::Ok, S::Error> {
        v.map(u64::try_from)
            .transpose()
            .map_err(serde::ser::Error::custom)?
            .serialize(s)
    }
    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<usize>, D::Error> {
        Option::<u64>::deserialize(d)?
            .map(usize::try_from)
            .transpose()
            .map_err(serde::de::Error::custom)
    }
}
#[derive(Serialize, Deserialize)]
#[serde(remote = "ScriptedSequenceState", deny_unknown_fields)]
struct SequenceState {
    active: bool,
    timer: i32,
    script_locked: bool,
    pitch_override: i32,
    stage_phase: i32,
    flight_target: [i16; 2],
    camera_point: [i32; 2],
    flight_parameter: i32,
}
#[derive(Serialize, Deserialize)]
#[serde(remote = "FlightResponse", deny_unknown_fields)]
struct Flight {
    altitude: i32,
    yaw: i16,
}
#[derive(Serialize, Deserialize)]
#[serde(remote = "ScriptedSequenceHost", deny_unknown_fields)]
pub(super) struct SequenceHost {
    #[serde(with = "SequenceState")]
    state: ScriptedSequenceState,
    #[serde(with = "Flight")]
    flight_response: FlightResponse,
    #[serde(with = "optional_index")]
    army_truck: Option<usize>,
    #[serde(with = "optional_index")]
    helicopter: Option<usize>,
}
#[derive(Serialize, Deserialize)]
#[serde(
    remote = "SequenceCommand",
    tag = "kind",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum Command {
    HelicopterApproach {
        target: [i16; 2],
        #[serde(deserialize_with = "required_option")]
        parameter: Option<i16>,
    },
    HelicopterRetarget {
        target: [i16; 2],
    },
    TruckDeparture,
}
#[derive(Serialize, Deserialize)]
struct CommandElement(#[serde(with = "Command")] SequenceCommand);
pub(super) mod commands {
    use super::{CommandElement, SequenceCommand};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub(crate) fn serialize<S: Serializer>(v: &[SequenceCommand], s: S) -> Result<S::Ok, S::Error> {
        v.iter()
            .copied()
            .map(CommandElement)
            .collect::<Vec<_>>()
            .serialize(s)
    }
    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Vec<SequenceCommand>, D::Error> {
        Ok(Vec::<CommandElement>::deserialize(d)?
            .into_iter()
            .map(|v| v.0)
            .collect())
    }
}
#[derive(Serialize, Deserialize)]
#[serde(remote = "HoverBikeTracking", deny_unknown_fields)]
pub(super) struct HoverTracking {
    timer: i32,
    #[serde(with = "index")]
    selected_slot: usize,
}
#[derive(Serialize, Deserialize)]
#[serde(remote = "ExitPlayer", deny_unknown_fields)]
struct ExitActorValue {
    health: i16,
    maximum_health: i16,
    bonus_remaining: i16,
    bonus_copy: i16,
    score: i32,
    next_life_score: i32,
    lives: i32,
}
#[derive(Serialize, Deserialize)]
struct ExitPlayerElement(#[serde(with = "ExitActorValue")] ExitPlayer);
mod exit_players {
    use super::{ExitPlayer, ExitPlayerElement};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub(crate) fn serialize<S: Serializer>(v: &[ExitPlayer; 2], s: S) -> Result<S::Ok, S::Error> {
        v.map(ExitPlayerElement).serialize(s)
    }
    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<[ExitPlayer; 2], D::Error> {
        Ok(<[ExitPlayerElement; 2]>::deserialize(d)?.map(|v| v.0))
    }
}
#[derive(Serialize, Deserialize)]
#[serde(remote = "StageExit", deny_unknown_fields)]
pub(super) struct ExitState {
    completion_counter: i32,
    #[serde(with = "exit_players")]
    players: [ExitPlayer; 2],
    advance_flag: i32,
    effect_state: i32,
}
#[derive(Serialize, Deserialize)]
#[serde(remote = "CampaignExitState", deny_unknown_fields)]
pub(super) struct ExitPredicate {
    route: u8,
    respawn_timer: i32,
    party_defeat_marker: i32,
}


