//!Order metadata only: source identities plus remapped references to actual owners.
use super::*;
use crate::scene_checkpoint_values::{
    OriginValue, disk_index, host_index, indices, origins, required_option,
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceIdentity {
    stage: String,
    initial_origins: Vec<OriginValue>,
    initial_following: Vec<[u64; 2]>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum OriginValueKind {
    Initialized { origin: OriginValue },
    VehicleHandoff { actor: ActorSlot },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum OwnerValue<Id> {
    Prop { object: Id },
    PropFollowing { object: Id },
    CanonicalRow { row: u64 },
    StaticRow { row: u64 },
    ExtractedRail { row: u64 },
    CryoRow { row: u64 },
    Stage21Object { object: u64 },
    Stage41Object { object: u64 },
    EnvironmentControl { control: u64 },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, bound(deserialize = "Id:Deserialize<'de>"))]
struct BindingValue<Id> {
    slot: u64,
    origin: OriginValueKind,
    #[serde(deserialize_with = "required_option")]
    owner: Option<OwnerValue<Id>>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, bound(deserialize = "Id:Deserialize<'de>"))]
pub(crate) struct SceneOrderSnapshot<Id> {
    identity: SourceIdentity,
    entries: Vec<BindingValue<Id>>,
    live_count: u64,
}
impl SceneUpdateOrder {
    fn checkpoint_identity(&self) -> Result<SourceIdentity, String> {
        Ok(SourceIdentity {
            stage: self.stage.as_str().into(),
            initial_origins: origins(&self.initial_origins)?,
            initial_following: self
                .initial_following
                .iter()
                .map(|(a, b)| Ok([disk_index(a.index())?, disk_index(b.index())?]))
                .collect::<Result<_, String>>()?,
        })
    }
    pub(crate) fn snapshot_with_ids<Id>(
        &self,
        mut identify: impl FnMut(Entity) -> Result<Id, String>,
    ) -> Result<SceneOrderSnapshot<Id>, String> {
        let entries = self
            .entries
            .iter()
            .map(|e| {
                Ok(BindingValue {
                    slot: disk_index(e.slot.index())?,
                    origin: match e.origin {
                        SceneOrigin::Initialized(o) => OriginValueKind::Initialized {
                            origin: o.try_into()?,
                        },
                        SceneOrigin::VehicleHandoff { actor } => {
                            OriginValueKind::VehicleHandoff { actor }
                        }
                    },
                    owner: e
                        .owner
                        .map(|o| {
                            Ok::<_, String>(match o {
                                SceneOwner::Prop(e) => OwnerValue::Prop {
                                    object: identify(e)?,
                                },
                                SceneOwner::PropFollowing(e) => OwnerValue::PropFollowing {
                                    object: identify(e)?,
                                },
                                SceneOwner::CanonicalRow { row } => OwnerValue::CanonicalRow {
                                    row: disk_index(row.index())?,
                                },
                                SceneOwner::StaticRow { row } => OwnerValue::StaticRow {
                                    row: disk_index(row.index())?,
                                },
                                SceneOwner::ExtractedRail { row } => OwnerValue::ExtractedRail {
                                    row: disk_index(row.index())?,
                                },
                                SceneOwner::CryoRow { row } => OwnerValue::CryoRow {
                                    row: disk_index(row.index())?,
                                },
                                SceneOwner::Stage21Object { object } => OwnerValue::Stage21Object {
                                    object: disk_index(object)?,
                                },
                                SceneOwner::Stage41Object { object } => OwnerValue::Stage41Object {
                                    object: disk_index(object)?,
                                },
                                SceneOwner::EnvironmentControl { control } => {
                                    OwnerValue::EnvironmentControl {
                                        control: disk_index(control)?,
                                    }
                                }
                            })
                        })
                        .transpose()?,
                })
            })
            .collect::<Result<_, String>>()?;
        Ok(SceneOrderSnapshot {
            identity: self.checkpoint_identity()?,
            entries,
            live_count: disk_index(self.live_count)?,
        })
    }
    pub(crate) fn with_snapshot_ids<Id>(
        &self,
        saved: SceneOrderSnapshot<Id>,
        mut resolve: impl FnMut(Id) -> Result<Entity, String>,
    ) -> Result<Self, String> {
        if saved.identity != self.checkpoint_identity()? {
            return Err("saved scene order source identities differ from prepared stage".into());
        }
        let live_count = host_index(saved.live_count)?;
        if live_count > saved.entries.len() {
            return Err("saved scene live count exceeds retained metadata".into());
        }
        let mut entries = Vec::with_capacity(saved.entries.len());
        let mut owners = Vec::new();
        for (index, e) in saved.entries.into_iter().enumerate() {
            let slot = host_index(e.slot)?;
            if slot != index {
                return Err("saved scene slots are not canonical ordered indices".into());
            }
            let origin = match e.origin {
                OriginValueKind::Initialized { origin } => {
                    let origin: ObjectOrigin = origin.try_into()?;
                    if self.initial_origins.get(index) != Some(&origin) {
                        return Err(
                            "saved initialized scene slot has different source provenance".into(),
                        );
                    }
                    SceneOrigin::Initialized(origin)
                }
                OriginValueKind::VehicleHandoff { actor } => SceneOrigin::VehicleHandoff { actor },
            };
            let owner = e
                .owner
                .map(|o| {
                    Ok::<_, String>(match o {
                        OwnerValue::Prop { object } => SceneOwner::Prop(resolve(object)?),
                        OwnerValue::PropFollowing { object } => {
                            SceneOwner::PropFollowing(resolve(object)?)
                        }
                        OwnerValue::CanonicalRow { row } => SceneOwner::CanonicalRow {
                            row: SceneSlot(host_index(row)?),
                        },
                        OwnerValue::StaticRow { row } => SceneOwner::StaticRow {
                            row: SceneSlot(host_index(row)?),
                        },
                        OwnerValue::ExtractedRail { row } => SceneOwner::ExtractedRail {
                            row: SceneSlot(host_index(row)?),
                        },
                        OwnerValue::CryoRow { row } => SceneOwner::CryoRow {
                            row: SceneSlot(host_index(row)?),
                        },
                        OwnerValue::Stage21Object { object } => SceneOwner::Stage21Object {
                            object: host_index(object)?,
                        },
                        OwnerValue::Stage41Object { object } => SceneOwner::Stage41Object {
                            object: host_index(object)?,
                        },
                        OwnerValue::EnvironmentControl { control } => {
                            SceneOwner::EnvironmentControl {
                                control: host_index(control)?,
                            }
                        }
                    })
                })
                .transpose()?;
            if let Some(owner) = owner {
                if matches!(owner,SceneOwner::CanonicalRow{row}|SceneOwner::StaticRow{row}|SceneOwner::ExtractedRail{row}|SceneOwner::CryoRow{row}if row.index()!=index)
                {
                    return Err("saved canonical owner references a different scene slot".into());
                }
                if owners.contains(&owner) {
                    return Err("saved scene order aliases one owner across slots".into());
                }
                owners.push(owner);
            }
            entries.push(SceneBinding {
                slot: SceneSlot(slot),
                origin,
                owner,
            });
        }
        let mut restored = self.clone();
        restored.entries = entries;
        restored.live_count = live_count;
        Ok(restored)
    }
}

