//!Complete owned values for item pool and equipment. Core assets stay outside.
use super::*;
use fighting_force_pc_core::{
    pc_hover_bike_motion::{FlightPhase, HoverBikeFlight},
    pc_island_fragment::Motion,
    pc_scene_debris::{Paper, RigidPart, RigidPartKind, SceneDebris, WindowShard},
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
fn required_option<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemsValue {
    slots: Vec<ItemValue>,
    vending_spray_cursor: u8,
    retired_guidance_targets: Vec<(u8, [i32; 2])>,
}
impl Serialize for WorldItems {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        ItemsValue {
            slots: self.slots.iter().map(ItemValue::from).collect(),
            vending_spray_cursor: self.vending_spray_cursor,
            retired_guidance_targets: self
                .retired_guidance_targets
                .iter()
                .map(|(&k, &v)| (k, v))
                .collect(),
        }
        .serialize(s)
    }
}
impl<'de> Deserialize<'de> for WorldItems {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let saved = ItemsValue::deserialize(d)?;
        if saved.slots.len() > WORLD_ITEM_SLOTS {
            return Err(serde::de::Error::custom("saved item pool exceeds64 slots"));
        }
        if saved.vending_spray_cursor > 3 {
            return Err(serde::de::Error::custom(
                "saved vending spray cursor exceeds3",
            ));
        }
        for item in &saved.slots {
            if let LocationValue::HoverBike {
                rider_slot: Some(slot),
                ..
            } = &item.location
            {
                if *slot >= 8 {
                    return Err(serde::de::Error::custom(
                        "saved hover-bike rider slot exceeds7",
                    ));
                }
            }
        }
        let mut retired_guidance_targets = std::collections::BTreeMap::new();
        for (slot, position) in saved.retired_guidance_targets {
            if slot >= 8 || retired_guidance_targets.insert(slot, position).is_some() {
                return Err(serde::de::Error::custom(
                    "invalid or duplicate retired target slot",
                ));
            }
        }
        Ok(Self {
            slots: saved.slots.into_iter().map(WorldItem::from).collect(),
            vending_spray_cursor: saved.vending_spray_cursor,
            retired_guidance_targets,
        })
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemValue {
    model_id: i32,
    position: [i32; 2],
    y_fixed: i32,
    heading: i16,
    use_count: i16,
    bounce_count: i16,
    location: LocationValue,
    #[serde(deserialize_with = "required_option")]
    free_motion: Option<FreeItemMotion>,
    #[serde(deserialize_with = "required_option")]
    missile: Option<MissileValue>,
    #[serde(deserialize_with = "required_option")]
    smoke: Option<i16>,
    #[serde(deserialize_with = "required_option")]
    scene_debris: Option<DebrisValue>,
    #[serde(deserialize_with = "required_option")]
    source_spawn: Option<SpawnValue>,
}
impl From<&WorldItem> for ItemValue {
    fn from(v: &WorldItem) -> Self {
        Self {
            model_id: v.model_id,
            position: [v.position.x, v.position.z],
            y_fixed: v.y_fixed,
            heading: v.heading,
            use_count: v.use_count,
            bounce_count: v.bounce_count,
            location: v.location.into(),
            free_motion: v.free_motion,
            missile: v.missile.map(Into::into),
            smoke: v.smoke.map(|s| s.fall_phase),
            scene_debris: v.scene_debris.map(Into::into),
            source_spawn: v.source_spawn.map(Into::into),
        }
    }
}
impl From<ItemValue> for WorldItem {
    fn from(v: ItemValue) -> Self {
        Self {
            model_id: v.model_id,
            position: FixedPoint {
                x: v.position[0],
                z: v.position[1],
            },
            y_fixed: v.y_fixed,
            heading: v.heading,
            use_count: v.use_count,
            bounce_count: v.bounce_count,
            location: v.location.into(),
            free_motion: v.free_motion,
            missile: v.missile.map(Into::into),
            smoke: v.smoke.map(|fall_phase| SmokeState { fall_phase }),
            scene_debris: v.scene_debris.map(Into::into),
            source_spawn: v.source_spawn.map(Into::into),
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum LocationValue {
    Ground,
    Held,
    Dropped,
    LoosePart,
    InFlight,
    Smoke,
    ImpactFlash {
        frame: u8,
    },
    ScorePopup {
        age: i16,
    },
    HoverBike {
        flight: FlightValue,
        #[serde(deserialize_with = "required_option")]
        rider_slot: Option<u8>,
        engine_started: bool,
    },
    Removed,
}
impl From<ItemLocation> for LocationValue {
    fn from(v: ItemLocation) -> Self {
        match v {
            ItemLocation::Ground => Self::Ground,
            ItemLocation::Held => Self::Held,
            ItemLocation::Dropped => Self::Dropped,
            ItemLocation::LoosePart => Self::LoosePart,
            ItemLocation::InFlight => Self::InFlight,
            ItemLocation::Smoke => Self::Smoke,
            ItemLocation::ImpactFlash { frame } => Self::ImpactFlash { frame },
            ItemLocation::ScorePopup { age } => Self::ScorePopup { age },
            ItemLocation::HoverBike {
                flight,
                rider_slot,
                engine_started,
            } => Self::HoverBike {
                flight: flight.into(),
                rider_slot,
                engine_started,
            },
            ItemLocation::Removed => Self::Removed,
        }
    }
}
impl From<LocationValue> for ItemLocation {
    fn from(v: LocationValue) -> Self {
        match v {
            LocationValue::Ground => Self::Ground,
            LocationValue::Held => Self::Held,
            LocationValue::Dropped => Self::Dropped,
            LocationValue::LoosePart => Self::LoosePart,
            LocationValue::InFlight => Self::InFlight,
            LocationValue::Smoke => Self::Smoke,
            LocationValue::ImpactFlash { frame } => Self::ImpactFlash { frame },
            LocationValue::ScorePopup { age } => Self::ScorePopup { age },
            LocationValue::HoverBike {
                flight,
                rider_slot,
                engine_started,
            } => Self::HoverBike {
                flight: flight.into(),
                rider_slot,
                engine_started,
            },
            LocationValue::Removed => Self::Removed,
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FlightValue {
    base_model: i32,
    phase: PhaseValue,
    position: [i32; 3],
    heading: i16,
    pitch: i16,
    bank: i16,
    approach_target: [i16; 2],
    departure_target: [i16; 2],
    bob_phase: u16,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum PhaseValue {
    Approaching,
    Departing,
    Removed,
}
impl From<HoverBikeFlight> for FlightValue {
    fn from(v: HoverBikeFlight) -> Self {
        Self {
            base_model: v.base_model,
            phase: match v.phase {
                FlightPhase::Approaching => PhaseValue::Approaching,
                FlightPhase::Departing => PhaseValue::Departing,
                FlightPhase::Removed => PhaseValue::Removed,
            },
            position: v.position,
            heading: v.heading,
            pitch: v.pitch,
            bank: v.bank,
            approach_target: v.approach_target,
            departure_target: v.departure_target,
            bob_phase: v.bob_phase,
        }
    }
}
impl From<FlightValue> for HoverBikeFlight {
    fn from(v: FlightValue) -> Self {
        Self {
            base_model: v.base_model,
            phase: match v.phase {
                PhaseValue::Approaching => FlightPhase::Approaching,
                PhaseValue::Departing => FlightPhase::Departing,
                PhaseValue::Removed => FlightPhase::Removed,
            },
            position: v.position,
            heading: v.heading,
            pitch: v.pitch,
            bank: v.bank,
            approach_target: v.approach_target,
            departure_target: v.departure_target,
            bob_phase: v.bob_phase,
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MissileValue {
    model_id: i32,
    position: [i32; 3],
    heading: i16,
    pitch: i16,
    speed: i16,
    vertical_speed: i16,
    target_actor: i16,
    owner: i16,
}
impl From<MissileState> for MissileValue {
    fn from(v: MissileState) -> Self {
        Self {
            model_id: v.model_id,
            position: v.position,
            heading: v.heading,
            pitch: v.pitch,
            speed: v.speed,
            vertical_speed: v.vertical_speed,
            target_actor: v.target_actor,
            owner: v.owner,
        }
    }
}
impl From<MissileValue> for MissileState {
    fn from(v: MissileValue) -> Self {
        Self {
            model_id: v.model_id,
            position: v.position,
            heading: v.heading,
            pitch: v.pitch,
            speed: v.speed,
            vertical_speed: v.vertical_speed,
            target_actor: v.target_actor,
            owner: v.owner,
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SpawnValue {
    y_fixed: i32,
    heading: i16,
    #[serde(deserialize_with = "required_option")]
    field_12: Option<i16>,
    #[serde(deserialize_with = "required_option")]
    field_18: Option<i16>,
    #[serde(deserialize_with = "required_option")]
    field_20: Option<i16>,
    #[serde(deserialize_with = "required_option")]
    field_22: Option<i16>,
}
impl From<SourceItemSpawn> for SpawnValue {
    fn from(v: SourceItemSpawn) -> Self {
        Self {
            y_fixed: v.y_fixed,
            heading: v.heading,
            field_12: v.field_12,
            field_18: v.field_18,
            field_20: v.field_20,
            field_22: v.field_22,
        }
    }
}
impl From<SpawnValue> for SourceItemSpawn {
    fn from(v: SpawnValue) -> Self {
        Self {
            y_fixed: v.y_fixed,
            heading: v.heading,
            field_12: v.field_12,
            field_18: v.field_18,
            field_20: v.field_20,
            field_22: v.field_22,
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum DebrisValue {
    Rigid {
        family: RigidFamilyValue,
        pitch: i16,
        roll: i16,
        pitch_spin: i16,
        roll_spin: i16,
        speed: i16,
        rise: i16,
        initialized: bool,
        retirement: i16,
    },
    Island {
        pitch: i16,
        fall_speed: i16,
        horizontal_speed: i16,
    },
    Window {
        pitch: i16,
        roll: i16,
        pitch_spin: i16,
        roll_spin: i16,
        travel_speed: i16,
        vertical_speed: i16,
    },
    Paper {
        pitch: i16,
        roll: i16,
        phase: u16,
        forward_speed: i16,
    },
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum RigidFamilyValue {
    Gate,
    Panel,
    Wall,
}
impl From<SceneDebris> for DebrisValue {
    fn from(v: SceneDebris) -> Self {
        match v {
            SceneDebris::Rigid { kind, motion } => Self::Rigid {
                family: match kind {
                    RigidPartKind::Gate => RigidFamilyValue::Gate,
                    RigidPartKind::Panel => RigidFamilyValue::Panel,
                    RigidPartKind::Wall => RigidFamilyValue::Wall,
                },
                pitch: motion.pitch,
                roll: motion.roll,
                pitch_spin: motion.pitch_spin,
                roll_spin: motion.roll_spin,
                speed: motion.speed,
                rise: motion.rise,
                initialized: motion.initialized,
                retirement: motion.retirement,
            },
            SceneDebris::Island { pitch, motion } => Self::Island {
                pitch,
                fall_speed: motion.fall_speed,
                horizontal_speed: motion.horizontal_speed,
            },
            SceneDebris::Window(v) => Self::Window {
                pitch: v.pitch,
                roll: v.roll,
                pitch_spin: v.pitch_spin,
                roll_spin: v.roll_spin,
                travel_speed: v.travel_speed,
                vertical_speed: v.vertical_speed,
            },
            SceneDebris::Paper(v) => Self::Paper {
                pitch: v.pitch,
                roll: v.roll,
                phase: v.phase,
                forward_speed: v.forward_speed,
            },
        }
    }
}
impl From<DebrisValue> for SceneDebris {
    fn from(v: DebrisValue) -> Self {
        match v {
            DebrisValue::Rigid {
                family, pitch, roll, pitch_spin, roll_spin, speed, rise, initialized, retirement,
            } => Self::Rigid {
                kind: match family {
                    RigidFamilyValue::Gate => RigidPartKind::Gate,
                    RigidFamilyValue::Panel => RigidPartKind::Panel,
                    RigidFamilyValue::Wall => RigidPartKind::Wall,
                },
                motion: RigidPart { pitch, roll, pitch_spin, roll_spin, speed, rise, initialized, retirement },
            },
            DebrisValue::Island {
                pitch,
                fall_speed,
                horizontal_speed,
            } => Self::Island {
                pitch,
                motion: Motion {
                    fall_speed,
                    horizontal_speed,
                },
            },
            DebrisValue::Window {
                pitch,
                roll,
                pitch_spin,
                roll_spin,
                travel_speed,
                vertical_speed,
            } => Self::Window(WindowShard {
                pitch,
                roll,
                pitch_spin,
                roll_spin,
                travel_speed,
                vertical_speed,
            }),
            DebrisValue::Paper {
                pitch,
                roll,
                phase,
                forward_speed,
            } => Self::Paper(Paper {
                pitch,
                roll,
                phase,
                forward_speed,
            }),
        }
    }
}
fn item_slot(v: Option<u8>) -> Result<Option<usize>, String> {
    v.map(|v| {
        if usize::from(v) < WORLD_ITEM_SLOTS {
            Ok(usize::from(v))
        } else {
            Err("saved equipment item slot exceeds pool".into())
        }
    })
    .transpose()
}
fn saved_slot(v: Option<usize>) -> Result<Option<u8>, String> {
    v.map(|v| {
        if v < WORLD_ITEM_SLOTS {
            Ok(v as u8)
        } else {
            Err("equipment item slot exceeds pool".into())
        }
    })
    .transpose()
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlayerValue {
    #[serde(deserialize_with = "required_option")]
    left: Option<u8>,
    #[serde(deserialize_with = "required_option")]
    right: Option<u8>,
    #[serde(deserialize_with = "required_option")]
    right_model: Option<i32>,
    #[serde(deserialize_with = "required_option")]
    pending: Option<u8>,
    #[serde(deserialize_with = "required_option")]
    animation: Option<PickupAnimation>,
    #[serde(deserialize_with = "required_option")]
    held_action: Option<HeldAnimation>,
    #[serde(deserialize_with = "required_option")]
    wrench: Option<WrenchValue>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WrenchValue {
    region: u64,
    frame: u64,
    committed: bool,
}
impl Serialize for PlayerEquipment {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let fail = <S::Error as serde::ser::Error>::custom::<String>;
        let wrench = self
            .wrench
            .map(|v| -> Result<WrenchValue, String> {
                Ok(WrenchValue {
                    region: u64::try_from(v.region)
                        .map_err(|_| "wrench region exceeds wire field")?,
                    frame: u64::try_from(v.frame).map_err(|_| "wrench frame exceeds wire field")?,
                    committed: v.committed,
                })
            })
            .transpose()
            .map_err(fail)?;
        PlayerValue {
            left: saved_slot(self.left).map_err(fail)?,
            right: saved_slot(self.right).map_err(fail)?,
            right_model: self.right_model,
            pending: saved_slot(self.pending).map_err(fail)?,
            animation: self.animation,
            held_action: self.held_action,
            wrench,
        }
        .serialize(s)
    }
}
impl<'de> Deserialize<'de> for PlayerEquipment {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = PlayerValue::deserialize(d)?;
        let fail = <D::Error as serde::de::Error>::custom::<String>;
        let wrench = v
            .wrench
            .map(
                |v| -> Result<super::super::rail_weapon::WrenchAnimation, String> {
                    Ok(super::super::rail_weapon::WrenchAnimation {
                        region: usize::try_from(v.region)
                            .map_err(|_| "wrench region exceeds host index")?,
                        frame: usize::try_from(v.frame)
                            .map_err(|_| "wrench frame exceeds host index")?,
                        committed: v.committed,
                    })
                },
            )
            .transpose()
            .map_err(fail)?;
        Ok(Self {
            left: item_slot(v.left).map_err(fail)?,
            right: item_slot(v.right).map_err(fail)?,
            right_model: v.right_model,
            pending: item_slot(v.pending).map_err(fail)?,
            animation: v.animation,
            held_action: v.held_action,
            wrench,
        })
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EnemyValue {
    #[serde(deserialize_with = "required_option")]
    right: Option<u8>,
    #[serde(deserialize_with = "required_option")]
    left: Option<u8>,
}
impl Serialize for EnemyEquipment {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        EnemyValue {
            right: saved_slot(self.right).map_err(serde::ser::Error::custom)?,
            left: saved_slot(self.left).map_err(serde::ser::Error::custom)?,
        }
        .serialize(s)
    }
}
impl<'de> Deserialize<'de> for EnemyEquipment {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = EnemyValue::deserialize(d)?;
        Ok(Self {
            right: item_slot(v.right).map_err(serde::de::Error::custom)?,
            left: item_slot(v.left).map_err(serde::de::Error::custom)?,
        })
    }
}


