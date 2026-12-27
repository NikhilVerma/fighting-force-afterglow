//!Only spawn-name cursors are mutable; pools come from validated EXE content.
use super::ActorNameRegistry;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ActorNamesSnapshot {
    cursors: [u64; 2],
}
impl ActorNameRegistry {
    pub(crate) fn checkpoint_value(&self) -> Result<ActorNamesSnapshot, String> {
        let [first, second] = self.0.cursors();
        Ok(ActorNamesSnapshot {
            cursors: [
                u64::try_from(first).map_err(|_| "first name cursor exceeds disk index")?,
                u64::try_from(second).map_err(|_| "second name cursor exceeds disk index")?,
            ],
        })
    }
    ///Use a source-prepared registry after validating enclosing EXE receipts.
    pub(crate) fn with_checkpoint_value(&self, saved: ActorNamesSnapshot) -> Result<Self, String> {
        let mut restored = self.clone();
        restored.0.restore_cursors([
            usize::try_from(saved.cursors[0])
                .map_err(|_| "first name cursor exceeds host index")?,
            usize::try_from(saved.cursors[1])
                .map_err(|_| "second name cursor exceeds host index")?,
        ])?;
        Ok(restored)
    }
}

