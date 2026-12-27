//!Complete collision allocation, including records outside the active prefix.
use super::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

fn required_option<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
fn disk_index(value: usize) -> Result<u64, String> {
    u64::try_from(value).map_err(|_| "collision index exceeds checkpoint integer".into())
}
fn host_index(value: u64) -> Result<usize, String> {
    usize::try_from(value).map_err(|_| "collision index exceeds host integer".into())
}
#[derive(Serialize, Deserialize)]
#[serde(
    remote = "pc_collision::RuntimeGeometry",
    tag = "kind",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum GeometryValue {
    Rectangle {
        min_x: i32,
        max_x: i32,
        min_z: i32,
        max_z: i32,
    },
    Circle {
        center_x: i32,
        center_z: i32,
        radius: i32,
    },
    OrientedRectangle {
        center_x: i32,
        center_z: i32,
        half_width_x: i32,
        half_length_z: i32,
        heading_u16: u16,
    },
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ShapeValue {
    #[serde(with = "GeometryValue")]
    geometry: pc_collision::RuntimeGeometry,
    collision_gate: i16,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct GatesValue {
    initial: Vec<i16>,
    active: Vec<i16>,
    special_rows: [u64; 3],
}
impl GatesValue {
    fn capture(gates: &Stage22CollisionGates) -> Result<Self, String> {
        let (initial, active, rows) = gates.checkpoint_parts();
        Ok(Self {
            initial: initial.to_vec(),
            active: active.to_vec(),
            special_rows: [
                disk_index(rows[0])?,
                disk_index(rows[1])?,
                disk_index(rows[2])?,
            ],
        })
    }
    fn restore(self) -> Result<Stage22CollisionGates, String> {
        Stage22CollisionGates::from_checkpoint_parts(
            self.initial,
            self.active,
            [
                host_index(self.special_rows[0])?,
                host_index(self.special_rows[1])?,
                host_index(self.special_rows[2])?,
            ],
        )
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CollisionValue {
    unrepresented_object_counters: Vec<Option<i16>>,
    initial_object_counters: Vec<Option<i16>>,
    map_counters: Vec<i16>,
    shapes: Vec<ShapeValue>,
    source_collision_count: u64,
    #[serde(deserialize_with = "required_option")]
    stage22_gates: Option<GatesValue>,
    region_types: Vec<i16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    point_probe_selectors: Option<Vec<i16>>,
    object_scene_slots: Vec<Option<u64>>,
}
impl CollisionSaveState {
    fn validate_checkpoint_dimensions(&self) -> Result<(), String> {
        let object_count = self.object_scene_slots.len();
        if self.source_collision_count > self.shapes.len()
            || self.region_types.len() != self.shapes.len()
            || self.point_probe_selectors.as_ref().is_some_and(|rows|
                rows.len() != self.shapes.len() || rows.iter().any(|row| i8::try_from(row.0).is_err()))
            || self.map_counters.len().checked_add(object_count) != Some(self.shapes.len())
            || self.initial_object_counters.len() != object_count
            || self.unrepresented_object_counters.len() != object_count
        {
            return Err("saved collision allocation/count/metadata dimensions disagree".into());
        }
        if let Some(gates) = &self.stage22_gates {
            let (initial, active, _) = gates.checkpoint_parts();
            if initial.len() != self.map_counters.len() || active.len() != self.map_counters.len() {
                return Err("saved Stage22 map gate count differs from map allocation".into());
            }
        }
        Ok(())
    }
}
impl Serialize for CollisionSaveState {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.validate_checkpoint_dimensions()
            .map_err(serde::ser::Error::custom)?;
        CollisionValue {
            unrepresented_object_counters: self.unrepresented_object_counters.clone(),
            initial_object_counters: self.initial_object_counters.clone(),
            map_counters: self.map_counters.clone(),
            shapes: self
                .shapes
                .iter()
                .map(|row| ShapeValue {
                    geometry: row.geometry,
                    collision_gate: row.collision_gate,
                })
                .collect(),
            source_collision_count: disk_index(self.source_collision_count)
                .map_err(serde::ser::Error::custom)?,
            stage22_gates: self
                .stage22_gates
                .as_ref()
                .map(GatesValue::capture)
                .transpose()
                .map_err(serde::ser::Error::custom)?,
            region_types: self.region_types.clone(),
            point_probe_selectors: self.point_probe_selectors.as_ref()
                .map(|selectors| selectors.iter().map(|row| row.0).collect()),
            object_scene_slots: self
                .object_scene_slots
                .iter()
                .map(|v| v.map(disk_index).transpose())
                .collect::<Result<_, _>>()
                .map_err(serde::ser::Error::custom)?,
        }
        .serialize(s)
    }
}
impl<'de> Deserialize<'de> for CollisionSaveState {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = CollisionValue::deserialize(d)?;
        let saved = Self {
            unrepresented_object_counters: v.unrepresented_object_counters,
            initial_object_counters: v.initial_object_counters,
            map_counters: v.map_counters,
            shapes: v
                .shapes
                .into_iter()
                .map(|v| pc_collision::RuntimeShape {
                    geometry: v.geometry,
                    collision_gate: v.collision_gate,
                })
                .collect(),
            source_collision_count: host_index(v.source_collision_count)
                .map_err(serde::de::Error::custom)?,
            stage22_gates: v
                .stage22_gates
                .map(GatesValue::restore)
                .transpose()
                .map_err(serde::de::Error::custom)?,
            region_types: v.region_types,
            point_probe_selectors: v.point_probe_selectors
                .map(|selectors| selectors.into_iter().map(PointProbeSelector).collect()),
            object_scene_slots: v
                .object_scene_slots
                .into_iter()
                .map(|v| v.map(host_index).transpose())
                .collect::<Result<_, _>>()
                .map_err(serde::de::Error::custom)?,
        };
        saved
            .validate_checkpoint_dimensions()
            .map_err(serde::de::Error::custom)?;
        Ok(saved)
    }
}
impl WorldCollision {
    ///The enclosing loader prepares this stage through its saved content recipe.
    ///Validate immutable allocation identity before installing saved mutable rows.
    pub(crate) fn prepare_checkpoint_state(
        &self,
        saved: CollisionSaveState,
    ) -> Result<CollisionSaveState, String> {
        saved.validate_checkpoint_dimensions()?;
        if saved.map_counters.len() != self.map_shape_count
            || saved.shapes.len() < self.initial_shape_count
        {
            return Err("saved collision stage/map dimensions differ from prepared source".into());
        }
        let source_objects = self
            .initial_shape_count
            .checked_sub(self.map_shape_count)
            .ok_or("prepared collision dimensions invalid")?;
        if saved.initial_object_counters.get(..source_objects)
            != self.initial_object_counters.get(..source_objects)
        {
            return Err("saved initial collision counters differ from prepared source".into());
        }
        match (&saved.stage22_gates, &self.stage22_gates) {
            (None, None) => {}
            (Some(saved), Some(source)) => {
                let (saved_initial, _, saved_rows) = saved.checkpoint_parts();
                let (source_initial, _, source_rows) = source.checkpoint_parts();
                if saved_initial != source_initial || saved_rows != source_rows {
                    return Err("saved Stage22 gate identity differs from prepared source".into());
                }
            }
            _ => return Err("saved collision gate owner differs from prepared source".into()),
        }
        Ok(saved)
    }
}

