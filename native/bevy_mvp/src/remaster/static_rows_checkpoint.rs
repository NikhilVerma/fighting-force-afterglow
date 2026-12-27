//!Sparse live cells; immutable source rows and ownership are validated first.
use super::*;
use crate::scene_checkpoint_values::{OriginValue, SceneRowValue, disk_index, host_index, origins};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StaticRowsSnapshot {
    stage: String,
    initial: Vec<SceneRowValue>,
    origins: Vec<OriginValue>,
    rows: Vec<(u64, SceneRowValue)>,
}
impl StaticSceneRows {
    pub(crate) fn checkpoint_value(&self) -> Result<StaticRowsSnapshot, String> {
        Ok(StaticRowsSnapshot {
            stage: self.stage.as_str().into(),
            initial: self.initial.iter().copied().map(Into::into).collect(),
            origins: origins(&self.origins)?,
            rows: self
                .rows
                .iter()
                .map(|(slot, row)| Ok((disk_index(slot.index())?, (*row).into())))
                .collect::<Result<_, String>>()?,
        })
    }
    ///Use the restored order after its object links have been validated/resolved.
    pub(crate) fn with_checkpoint_value(
        &self,
        saved: StaticRowsSnapshot,
        order: &SceneUpdateOrder,
    ) -> Result<Self, String> {
        if saved.stage != self.stage.as_str()
            || saved.initial
                != self
                    .initial
                    .iter()
                    .copied()
                    .map(Into::into)
                    .collect::<Vec<SceneRowValue>>()
            || saved.origins != origins(&self.origins)?
        {
            return Err("saved sparse scene source identity differs".into());
        }
        let mut rows = BTreeMap::new();
        for (index, row) in saved.rows {
            let index = host_index(index)?;
            if index >= self.initial.len() {
                return Err("saved sparse cell is outside initialized rows".into());
            }
            let slot = order.slot(index)?;
            if rows.insert(slot, row.into()).is_some() {
                return Err("saved sparse scene repeats a cell".into());
            }
        }
        let mut restored = self.clone();
        restored.rows = rows;
        restored.validate(order)?;
        Ok(restored)
    }
}

