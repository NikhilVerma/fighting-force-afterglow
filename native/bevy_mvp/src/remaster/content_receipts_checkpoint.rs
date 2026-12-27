//! Portable immutable-source descriptors. Logical names are values, not paths to open.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CheckpointSource {
    archive: String,
    #[serde(deserialize_with = "required_option")]
    record: Option<String>,
    digest: [u8; 32],
    declared: u64,
    available: u64,
}
fn required_option<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where D: serde::Deserializer<'de>, T: Deserialize<'de> {
    Option::<T>::deserialize(d)
}
impl ReceiptSnapshot {
    /// Stable sorted records, fixed-width lengths, no process paths or handles.
    /// Descriptors are compared with freshly observed receipts during prepare;
    /// they are never passed to the repository as read requests.
    pub(crate) fn checkpoint_sources(&self) -> Result<Vec<CheckpointSource>, String> {
        self.0.iter().map(|((archive, record), r)| {
            Ok(CheckpointSource {
                archive: archive.clone(), record: record.clone(), digest: r.bytes,
                declared: u64::try_from(r.declared).map_err(|_| "declared source size exceeds disk format")?,
                available: u64::try_from(r.available).map_err(|_| "available source size exceeds disk format")?,
            })
        }).collect()
    }
}

