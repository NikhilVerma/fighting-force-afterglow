//! Campaign branch selection retained across stages and quick saves.
use bevy::prelude::*;

use super::{
    camera_heading::CameraHeading,
    content::StageBlueprint,
    stage_flow::StageRun,
    telemetry::Telemetry,
};

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CampaignRoute {
    selection: u8,
}

impl CampaignRoute {
    pub fn from_source_byte(selection: u8) -> Result<Self, String> {
        if selection > 2 {
            return Err(format!("invalid campaign route selection {selection}"));
        }
        Ok(Self { selection })
    }

    pub fn source_byte(self) -> u8 { self.selection }
}

/// PC 00440d40 calls 00440bc0 -> 00447f00 -> 00425880 -> 00449ad0
/// before the actor pass. It refreshes the branch selection while Stage22
/// is active and its completion counter is zero. Selection must not depend
/// on how many render frames Bevy produces between simulation ticks.
pub fn update_selection(
    stage: Res<StageBlueprint>,
    run: Res<StageRun>,
    mut route: ResMut<CampaignRoute>,
    mut camera: ResMut<CameraHeading>,
    players: crate::stage_flow::StagePlayers,
    mut telemetry: ResMut<Telemetry>,
) {
    if stage.stage_id.as_str() != "22" || !run.route_selection_active() { return; }
    let players = match players.gate() {
        Ok(rows) => rows,
        Err(error) => { error!("Campaign branch missing player data: {error}"); return; }
    };
    let choice = camera.stage22_route_selection(&players)
        .expect("validated executable supplies campaign angle tables");
    if route.selection != choice {
        telemetry.record_event(run.ticks + 1, "campaign_route_selected", &format!("{} -> {choice}", route.selection));
        route.selection = choice;
    }
}

impl serde::Serialize for CampaignRoute {
    fn serialize<S:serde::Serializer>(&self,s:S)->Result<S::Ok,S::Error>{s.serialize_u8(self.selection)}
}
impl<'de> serde::Deserialize<'de> for CampaignRoute {
    fn deserialize<D:serde::Deserializer<'de>>(d:D)->Result<Self,D::Error>{
        Self::from_source_byte(<u8 as serde::Deserialize>::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}
