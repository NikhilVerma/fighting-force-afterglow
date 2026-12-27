//! Real campaign-entry snapshots, recorded before ordered map initialization.
use crate::{campaign_state::CampaignState, stage_catalog::StageId, user_settings::atomic_json};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct LevelEntry {
    pub version: u32,
    pub stage: String,
    pub recorded_unix_seconds: u64,
    pub content_roots: Vec<PathBuf>,
    pub state: CampaignState,
}
#[derive(Clone, Debug)]
pub(crate) struct EntryStore {
    pub directory: PathBuf,
    pub content_roots: Vec<PathBuf>,
}
impl EntryStore {
    pub fn local_coop(&self) -> Self {
        Self { directory: self.directory.join("local-coop"), content_roots: self.content_roots.clone() }
    }
    pub fn record(&self, stage: &StageId, state: CampaignState) -> Result<(), String> {
        // Validate through the same boundary used by a real campaign handoff.
        CampaignState::from_env(&state.to_env()?)?;
        let entry = LevelEntry {
            version: 1,
            stage: stage.as_str().into(),
            recorded_unix_seconds: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|e| e.to_string())?
                .as_secs(),
            content_roots: self.content_roots.clone(),
            state,
        };
        atomic_json(
            &self.directory.join(format!("{}.json", stage.as_str())),
            &entry,
        )
    }
    pub fn load(&self, stage: &StageId) -> Result<Option<LevelEntry>, String> {
        let path = self.directory.join(format!("{}.json", stage.as_str()));
        if !path.exists() {
            return Ok(None);
        }
        let entry: LevelEntry = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        if entry.version != 1 || entry.stage != stage.as_str() {
            return Err("level entry schema or stage differs".into());
        }
        if entry.content_roots != self.content_roots {
            return Err("level entry belongs to different game/mod folders".into());
        }
        CampaignState::from_env(&entry.state.to_env()?)?;
        Ok(Some(entry))
    }
    pub fn entries(&self) -> BTreeMap<String, LevelEntry> {
        crate::stage_catalog::campaign_stages()
            .into_iter()
            .filter_map(|stage| match self.load(&stage) {
                Ok(Some(e)) => Some((stage.as_str().into(), e)),
                _ => None,
            })
            .collect()
    }
}


