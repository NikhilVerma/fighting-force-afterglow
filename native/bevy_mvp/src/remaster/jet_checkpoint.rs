//!Retained flight filter and deadline; source tables stay in the loaded executable.
use super::*;
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(remote = "pc_jet_flight::JetFlight", deny_unknown_fields)]
pub(super) struct FlightValue {
    forward_speed: i32,
    distance_error: i32,
    hover_until: i32,
    thruster_length: i32,
}

