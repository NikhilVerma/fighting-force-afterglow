//! Final model-resource identities at the original loader boundary.

use std::collections::BTreeMap;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelRegistration {
    pub record: &'static str,
    pub texture_group: u8,
}
pub struct RegisteredModels {
    entries: BTreeMap<i32, ModelRegistration>,
}
impl RegisteredModels {
    pub fn from_stage(stage: &str) -> Result<Self, String> {
        let mut entries = BTreeMap::new();
        //00431510 invokes the stage loader (including pointer copies), then
        //its own common registrations and copies. Aliases copy the identity
        //at that point; they are not references updated by later writes.
        #[cfg(feature = "owner-data")]
        let sequences = {
            let models = &crate::pc_local_catalog::get()?.models;
            [
                (
                    models.stage_loads(stage).ok_or("Unknown stage model loader")?,
                    models.stage_aliases(stage).ok_or("Unknown stage aliases")?,
                ),
                (models.common_loads.as_slice(), models.common_aliases.as_slice()),
            ]
        };
        
        for (loads, aliases) in sequences {
            for &(id, record, texture_group) in loads {
                entries.insert(
                    id,
                    ModelRegistration {
                        record,
                        texture_group,
                    },
                );
            }
            for &(target, source) in aliases {
                let binding = *entries.get(&source).ok_or_else(|| {
                    format!("stage {stage} alias {target:#x} reads unresolved source {source:#x}")
                })?;
                entries.insert(target, binding);
            }
        }
        Ok(Self { entries })
    }
    pub fn iter(&self) -> impl Iterator<Item = (i32, ModelRegistration)> + '_ {
        self.entries
            .iter()
            .map(|(&id, &registration)| (id, registration))
    }
    pub fn get(&self, id: i32) -> Option<ModelRegistration> {
        self.entries.get(&id).copied()
    }
    pub fn record(&self, id: i16) -> Option<&'static str> {
        self.get(i32::from(id)).map(|r| r.record)
    }
}
