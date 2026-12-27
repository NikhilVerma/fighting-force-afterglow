//!Cryo mutable channels/opening plus an exact prepared-source identity receipt.
use super::*;
use fighting_force_pc_core::pc_ordered_stage_map::{GeneratedBy, ObjectOrigin};
use serde::{Deserialize, Serialize};
fn required_option<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
fn index(value: usize) -> Result<u32, String> {
    u32::try_from(value).map_err(|_| "cryo source index exceeds disk field".into())
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CryoSnapshot {
    opening: i32,
    chambers: Vec<ChamberSnapshot>,
    identity: SourceIdentity,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChamberSnapshot {
    slot: u32,
    position: [i32; 2],
    #[serde(deserialize_with = "required_option")]
    primary_voice: Option<i32>,
    #[serde(deserialize_with = "required_option")]
    secondary_voice: Option<i32>,
    retired: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceIdentity {
    controls: [u32; 3],
    floor: u32,
    crossing: u32,
    callback_origins: Vec<(u32, OriginSnapshot)>,
    chamber_slots: Vec<u32>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OriginSnapshot {
    ///Explicit null is the source's no-MPD sentinel, never host usize::MAX bits.
    #[serde(deserialize_with = "required_option")]
    mpd_offset: Option<u64>,
    generated_by: OriginKind,
    #[serde(deserialize_with = "required_option")]
    parent_slot: Option<u32>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum OriginKind {
    Placement,
    VehicleShell00411dc0,
    SimpleChild00411dc0,
    Expanded004065f0,
    StaticInitializer0041c330,
    StageTail00431dd8,
}
impl OriginSnapshot {
    fn capture(origin: ObjectOrigin) -> Result<Self, String> {
        let generated_by = match origin.generated_by {
            GeneratedBy::Placement => OriginKind::Placement,
            GeneratedBy::VehicleShell00411dc0 => OriginKind::VehicleShell00411dc0,
            GeneratedBy::SimpleChild00411dc0 => OriginKind::SimpleChild00411dc0,
            GeneratedBy::Expanded004065f0 => OriginKind::Expanded004065f0,
            GeneratedBy::StaticInitializer0041c330 => OriginKind::StaticInitializer0041c330,
            GeneratedBy::StageTail00431dd8 => OriginKind::StageTail00431dd8,
        };
        Ok(Self {
            mpd_offset: if origin.mpd_offset == usize::MAX {
                None
            } else {
                Some(
                    u64::try_from(origin.mpd_offset)
                        .map_err(|_| "cryo MPD offset exceeds disk field")?,
                )
            },
            generated_by,
            parent_slot: origin.parent_slot.map(index).transpose()?,
        })
    }
}
impl CryoChamberRuntime {
    fn checkpoint_source_identity(&self) -> Result<SourceIdentity, String> {
        Ok(SourceIdentity {
            controls: [
                index(self.controls.release_barrier)?,
                index(self.controls.left_chamber)?,
                index(self.controls.right_chamber)?,
            ],
            floor: index(self.floor)?,
            crossing: index(self.crossing)?,
            callback_origins: self
                .callback_origins
                .iter()
                .map(|&(slot, origin)| Ok((index(slot)?, OriginSnapshot::capture(origin)?)))
                .collect::<Result<_, String>>()?,
            chamber_slots: self
                .chambers
                .iter()
                .map(|(slot, _)| index(*slot))
                .collect::<Result<_, _>>()?,
        })
    }
    pub(crate) fn checkpoint_value(&self) -> Result<CryoSnapshot, String> {
        Ok(CryoSnapshot {
            opening: self.opening.amount,
            identity: self.checkpoint_source_identity()?,
            chambers: self
                .chambers
                .iter()
                .map(|&(slot, c)| {
                    Ok(ChamberSnapshot {
                        slot: index(slot)?,
                        position: c.position,
                        primary_voice: c.primary_voice,
                        secondary_voice: c.secondary_voice,
                        retired: c.retired,
                    })
                })
                .collect::<Result<_, String>>()?,
        })
    }
    ///The enclosing loader validates content receipts before constructing self.
    ///Never install saved map indices/provenance as live source authority.
    pub(crate) fn with_checkpoint_value(&self, saved: CryoSnapshot) -> Result<Self, String> {
        if saved.identity != self.checkpoint_source_identity()? {
            return Err("saved cryo source bindings/provenance differ from prepared stage".into());
        }
        if saved.chambers.iter().map(|c| c.slot).collect::<Vec<_>>() != saved.identity.chamber_slots
        {
            return Err("saved cryo chamber allocation/order differs from prepared stage".into());
        }
        let mut restored = self.clone();
        restored.opening.amount = saved.opening;
        for ((_, chamber), saved) in restored.chambers.iter_mut().zip(saved.chambers) {
            *chamber = Chamber {
                position: saved.position,
                primary_voice: saved.primary_voice,
                secondary_voice: saved.secondary_voice,
                retired: saved.retired,
            };
        }
        Ok(restored)
    }
}

