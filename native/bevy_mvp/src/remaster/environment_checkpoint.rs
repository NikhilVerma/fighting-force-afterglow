//!Mutable environment cells over the actual source-prepared control roster.
use super::*;
use crate::scene_checkpoint_values::{SceneRowValue, disk_index};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum OwnerValue {
    Stage11 { slot: u64 },
    Sparse { row: u64 },
    Aircraft { index: u64 },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ControlValue {
    mpd: u64,
    initial: SceneRowValue,
    owner: OwnerValue,
}
impl TryFrom<Control> for ControlValue {
    type Error = String;
    fn try_from(v: Control) -> Result<Self, String> {
        Ok(Self {
            mpd: disk_index(v.mpd)?,
            initial: v.initial.into(),
            owner: match v.owner {
                Owner::Stage11 { slot } => OwnerValue::Stage11 {
                    slot: disk_index(slot)?,
                },
                Owner::Sparse { row } => OwnerValue::Sparse {
                    row: disk_index(row)?,
                },
                Owner::Aircraft { index } => OwnerValue::Aircraft {
                    index: disk_index(index)?,
                },
            },
        })
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceIdentity {
    stage: String,
    controls: Vec<ControlValue>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EnvironmentSnapshot {
    identity: SourceIdentity,
    sparse: Vec<SceneRowValue>,
    near_targets: Vec<i16>,
}
impl EnvironmentControls {
    fn checkpoint_identity(&self) -> Result<SourceIdentity, String> {
        Ok(SourceIdentity {
            stage: self.stage.as_str().into(),
            controls: self
                .controls
                .iter()
                .copied()
                .map(TryInto::try_into)
                .collect::<Result<_, String>>()?,
        })
    }
    pub(crate) fn checkpoint_value(&self) -> Result<EnvironmentSnapshot, String> {
        Ok(EnvironmentSnapshot {
            identity: self.checkpoint_identity()?,
            sparse: self.sparse.iter().copied().map(Into::into).collect(),
            near_targets: self.near_targets.clone(),
        })
    }
    ///Prepare through the saved stage recipe/content receipts first. Keep its
    ///actual control owner metadata; do not install disk indices as authority.
    pub(crate) fn with_checkpoint_value(&self, saved: EnvironmentSnapshot) -> Result<Self, String> {
        if saved.identity != self.checkpoint_identity()? {
            return Err(
                "saved environment control roster/source identity differs from prepared stage"
                    .into(),
            );
        }
        if saved.sparse.len() != self.sparse.len()
            || saved.near_targets.len() != self.controls.len()
        {
            return Err(
                "saved environment cell/near-target dimensions differ from actual roster".into(),
            );
        }
        let mut restored = self.clone();
        restored.sparse = saved.sparse.into_iter().map(Into::into).collect();
        restored.near_targets = saved.near_targets;
        Ok(restored)
    }
}

