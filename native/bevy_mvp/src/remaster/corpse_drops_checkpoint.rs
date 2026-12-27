//!Removal clock plus explicit source-table identity, restored on a prepared owner.
use super::*;
use serde::{Deserialize, Serialize};
fn required_option<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CorpseDropsSnapshot {
    #[serde(deserialize_with = "required_option")]
    source: Option<SourceValue>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceValue {
    removal_count: i32,
    drop_pattern: [u8; 8],
}
impl CorpseDrops {
    pub(crate) fn checkpoint_value(&self) -> CorpseDropsSnapshot {
        CorpseDropsSnapshot {
            source: self.source.map(|v| SourceValue {
                removal_count: v.removal_count,
                drop_pattern: v.drop_pattern,
            }),
        }
    }
    ///The enclosing loader validates the stage/EXE descriptor before this overlay.
    pub(crate) fn with_checkpoint_value(&self, saved: CorpseDropsSnapshot) -> Result<Self, String> {
        let source = match saved.source {
            None => None,
            Some(value) => {
                let prepared = self
                    .source
                    .ok_or("saved corpse drop table has no prepared source")?;
                if value.drop_pattern != prepared.drop_pattern {
                    return Err("saved corpse drop pattern differs from prepared source".into());
                }
                Some(CorpseGlobals {
                    removal_count: value.removal_count,
                    drop_pattern: prepared.drop_pattern,
                })
            }
        };
        Ok(Self { source })
    }
}

