//!Validated serde boundary for cinematic semantic/presented state only.
//!Canonical live pools/RNG remain the existing GameSnapshot owners.
use crate::{
    cinematic_assets::Cinematic,
    cinematic_island_world::CinematicShake,
    cinematic_playback_order::{CinematicPlayback, PlaybackStatus},
    cinematic_pools::{EffectSnapshot, PoolSnapshot},
    cinematic_runtime::{CinematicSession, PublishedSnapshot},
    cinematic_scene_state::CinematicSceneState,
    enemy_combat::CombatDirector,
    finale_flow::SceneOutcome,
    game::{
        world_effects::WorldEffects,
        world_items::{ItemLocation, SmokeState, WorldItem, WorldItems},
    },
};
use fighting_force_pc_core::{
    pc_effect_registry::{self, EffectUpdate},
    pc_island_fragment::Motion,
    pc_scene_debris::SceneDebris,
    pc_scene_static_initializer::{
        InitializerFields, ObjectOrientation, SourcePosition, SourceSceneObject,
    },
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Island,
    Prison,
}
impl Kind {
    fn source(self) -> Cinematic {
        match self {
            Self::Island => Cinematic::Island,
            Self::Prison => Cinematic::Prison,
        }
    }
    fn of(k: Cinematic) -> Self {
        match k {
            Cinematic::Island => Self::Island,
            Cinematic::Prison => Self::Prison,
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
enum Clock {
    Running,
    Finished { skipped: bool },
}
use crate::cinematic_row_snapshot::Row;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Scene {
    rows: Vec<Row>,
    count: usize,
    shake: [i32; 2],
    cooldown: i32,
    original_prison: Option<Row>,
}
impl Scene {
    fn of(s: &CinematicSceneState) -> Self {
        let (_kind, rows, count, shake, cooldown, original_prison) = s.checkpoint_fields();
        Self {
            rows: rows.iter().map(Row::of).collect(),
            count,
            shake,
            cooldown,
            original_prison: original_prison.map(Row::of),
        }
    }
    fn validate(&self, kind: Kind, next_tick: usize) -> Result<(), String> {
        let capacity = match kind {
            Kind::Island => 6,
            Kind::Prison => 7,
        };
        if self.rows.len() != capacity || self.count > capacity {
            return Err("cinematic scene row/count bound invalid".into());
        }
        crate::cinematic_viewport::horizontal_shift(self.shake[0])?;
        let expected: Vec<i32> = match (kind, next_tick) {
            (Kind::Island, 0) => vec![0x1bc, 0x1bf],
            (Kind::Prison, 0) => vec![0x1c3],
            (Kind::Island, n) => vec![
                if n - 1 < 500 { 0x1bc } else { 0x1be },
                if n - 1 < 632 { 0x1bf } else { 0x37 },
                0x356,
                0x35a,
                0x35a,
                0x357,
            ],
            (Kind::Prison, n) if n - 1 < 300 => {
                vec![0x1c3, 0x356, 0x356, 0x1c4, 0x1c4, 0x1c4, 0x1c4]
            }
            (Kind::Prison, _) => vec![0x1c1, 0x1c5],
        };
        if self.count != expected.len()
            || self.rows[..self.count]
                .iter()
                .map(|r| r.model)
                .collect::<Vec<_>>()
                != expected
        {
            return Err("cinematic active row identities/order differ from source phase".into());
        }
        match (kind, &self.original_prison) {
            (Kind::Island, None) => {}
            (Kind::Prison, Some(p)) if p.model == 0x1c3 => {
                if next_tick <= 300 && self.rows[0] != *p {
                    return Err(
                        "opening prison row differs from original initialized placement".into(),
                    );
                }
            }
            _ => return Err("cinematic original prison placement invalid".into()),
        }
        if next_tick == 0 {
            let empty = Row::of(&SourceSceneObject::default());
            if self.rows[self.count..].iter().any(|r| *r != empty) {
                return Err("uninitialized cinematic row contains invented state".into());
            }
        } else if kind == Kind::Prison && next_tick > 300 {
            if self.rows[2..].iter().map(|r| r.model).collect::<Vec<_>>()
                != vec![0x356, 0x1c4, 0x1c4, 0x1c4, 0x1c4]
            {
                return Err("retained prison rows differ from source phase".into());
            }
        }
        if self.rows.iter().any(|r| r.model < 0 || r.model >= 0x399) {
            return Err("cinematic row model outside source registry".into());
        }
        Ok(())
    }
    fn source(&self, kind: Kind) -> Result<CinematicSceneState, String> {
        CinematicSceneState::restore_semantic(
            kind.source(),
            self.rows.iter().map(Row::source).collect(),
            self.count,
            CinematicShake {
                horizontal: self.shake[0],
                secondary: self.shake[1],
            },
            self.cooldown,
            self.original_prison.as_ref().map(Row::source),
        )
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "motion", rename_all = "snake_case", deny_unknown_fields)]
enum ItemMotion {
    Smoke {
        phase: i16,
    },
    Island {
        pitch: i16,
        fall_speed: i16,
        horizontal_speed: i16,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Item {
    slot: usize,
    model: i32,
    position: [i32; 3],
    heading: i16,
    age: i16,
    bounces: i16,
    motion: ItemMotion,
}
impl Item {
    fn of(slot: usize, i: &WorldItem) -> Result<Self, String> {
        let WorldItem {
            model_id: _,
            position: _,
            y_fixed: _,
            heading: _,
            use_count: _,
            bounce_count: _,
            location: _,
            free_motion: _,
            missile: _,
            smoke: _,
            scene_debris: _,
            source_spawn: _,
        } = i;
        if i.free_motion.is_some() || i.missile.is_some() || i.source_spawn.is_some() {
            return Err("non-C9 item owner in cinematic snapshot".into());
        }
        let motion = match (i.model_id, i.location, i.smoke, i.scene_debris) {
            (0x23f | 0x240, ItemLocation::Smoke, Some(s), None) => {
                let SmokeState { fall_phase } = s;
                ItemMotion::Smoke { phase: fall_phase }
            }
            (0x1c0, ItemLocation::LoosePart, None, Some(SceneDebris::Island { pitch, motion })) => {
                let Motion {
                    fall_speed: _,
                    horizontal_speed: _,
                } = &motion;
                ItemMotion::Island {
                    pitch,
                    fall_speed: motion.fall_speed,
                    horizontal_speed: motion.horizontal_speed,
                }
            }
            _ => return Err("item model/location/motion owner mismatch".into()),
        };
        let result = Self {
            slot,
            model: i.model_id,
            position: [i.position.x, i.y_fixed, i.position.z],
            heading: i.heading,
            age: i.use_count,
            bounces: i.bounce_count,
            motion,
        };
        result.validate()?;
        Ok(result)
    }
    fn validate(&self) -> Result<(), String> {
        if self.slot >= 64 {
            return Err("item slot outside source64".into());
        }
        match (self.model, &self.motion) {
            (0x23f, ItemMotion::Smoke { .. }) if (0..16).contains(&self.age) => {}
            (0x240, ItemMotion::Smoke { .. }) if (0..64).contains(&self.age) => {}
            (0x1c0, ItemMotion::Island { .. }) => {}
            _ => return Err("invalid cinematic item model/age/motion".into()),
        }
        Ok(())
    }
    fn source(&self) -> WorldItem {
        let (location, smoke, scene_debris) = match self.motion {
            ItemMotion::Smoke { phase } => (
                ItemLocation::Smoke,
                Some(SmokeState { fall_phase: phase }),
                None,
            ),
            ItemMotion::Island {
                pitch,
                fall_speed,
                horizontal_speed,
            } => (
                ItemLocation::LoosePart,
                None,
                Some(SceneDebris::Island {
                    pitch,
                    motion: Motion {
                        fall_speed,
                        horizontal_speed,
                    },
                }),
            ),
        };
        WorldItem {
            model_id: self.model,
            position: crate::world_collision::FixedPoint {
                x: self.position[0],
                z: self.position[2],
            },
            y_fixed: self.position[1],
            heading: self.heading,
            use_count: self.age,
            bounce_count: self.bounces,
            location,
            free_motion: None,
            missile: None,
            smoke,
            scene_debris,
            source_spawn: None,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Effect {
    slot: usize,
    model: i32,
    position: [i32; 3],
    angles: [i16; 3],
    phase: i16,
}
impl Effect {
    fn of(e: &EffectSnapshot) -> Result<Self, String> {
        let EffectSnapshot {
            slot: _,
            model: _,
            position: _,
            angles: _,
            age: _,
            draw_callback: _,
        } = e;
        if e.draw_callback != pc_effect_registry::draw_address(e.model)? {
            return Err(
                "presented effect callback differs from its validated model registry".into(),
            );
        }
        Ok(Self {
            slot: e.slot,
            model: e.model,
            position: e.position,
            angles: e.angles,
            phase: e.age,
        })
    }
    fn validate(&self) -> Result<(), String> {
        if self.slot >= 111 {
            return Err("presented effect slot outside source111".into());
        }
        crate::cinematic_callback_closure::validate_effect(self.model, self.phase)
    }
    fn source(&self) -> Result<EffectSnapshot, String> {
        Ok(EffectSnapshot {
            slot: self.slot,
            model: self.model,
            position: self.position,
            angles: self.angles,
            age: self.phase,
            draw_callback: pc_effect_registry::draw_address(self.model)?,
        })
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Presented {
    timeline_tick: usize,
    draw_frame: usize,
    scene: Scene,
    effects: Vec<Effect>,
    items: Vec<Item>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct CanonicalStamp {
    rng: u32,
    effects_digest: String,
    items_digest: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct SessionSnapshot {
    version: u32,
    kind: Kind,
    next_tick: usize,
    clock: Clock,
    scene: Scene,
    presented: Option<Presented>,
    canonical: CanonicalStamp,
}
fn ordered(slots: impl Iterator<Item = usize>) -> bool {
    let mut prior = None;
    for s in slots {
        if prior.is_some_and(|p| s <= p) {
            return false;
        }
        prior = Some(s);
    }
    true
}
fn stamp(items: &WorldItems, effects: &WorldEffects, rng: u32) -> Result<CanonicalStamp, String> {
    if items.slots.len() > 64 {
        return Err("canonical item pool overflow".into());
    }
    let typed = items
        .slots
        .iter()
        .enumerate()
        .filter(|(_, i)| i.location != ItemLocation::Removed)
        .map(|(s, i)| Item::of(s, i))
        .collect::<Result<Vec<_>, _>>()?;
    let bytes = serde_json::to_vec(&(items.slots.len(), typed)).map_err(|e| e.to_string())?;
    Ok(CanonicalStamp {
        rng,
        effects_digest: effects.cinematic_state_digest()?,
        items_digest: blake3::hash(&bytes).to_hex().to_string(),
    })
}
impl SessionSnapshot {
    pub(crate) fn capture(
        session: &CinematicSession,
        items: &WorldItems,
        effects: &WorldEffects,
        combat: &CombatDirector,
    ) -> Result<Self, String> {
        let CinematicSession {
            scene,
            playback,
            last_published,
        } = session;
        let (clock_kind, next_tick, status) = playback.checkpoint_fields();
        if clock_kind != scene.kind {
            return Err("session clock/scene kind mismatch".into());
        }
        let clock = match status {
            PlaybackStatus::Running => Clock::Running,
            PlaybackStatus::Finished(o) => Clock::Finished {
                skipped: o == SceneOutcome::Skipped,
            },
            PlaybackStatus::Failed => {
                return Err("cannot checkpoint a failed partial cinematic frame".into());
            }
        };
        let presented = last_published
            .as_ref()
            .map(|p| {
                let PublishedSnapshot {
                    timeline_tick,
                    draw_frame,
                    scene: presented_scene,
                    pools,
                } = p;
                if presented_scene.kind != scene.kind {
                    return Err("presented cinematic kind differs from canonical scene kind".into());
                }
                let PoolSnapshot {
                    effects: presented_effects,
                    items: presented_items,
                } = pools;
                Ok::<_, String>(Presented {
                    timeline_tick: *timeline_tick,
                    draw_frame: *draw_frame,
                    scene: Scene::of(presented_scene),
                    effects: presented_effects
                        .iter()
                        .map(Effect::of)
                        .collect::<Result<_, _>>()?,
                    items: presented_items
                        .iter()
                        .map(|(s, i)| Item::of(*s, i))
                        .collect::<Result<_, _>>()?,
                })
            })
            .transpose()?;
        let result = Self {
            version: 1,
            kind: Kind::of(scene.kind),
            next_tick,
            clock,
            scene: Scene::of(scene),
            presented,
            canonical: stamp(items, effects, combat.rng_state())?,
        };
        result.validate()?;
        Ok(result)
    }
    fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err("unsupported cinematic snapshot version".into());
        }
        let duration = self.kind.source().duration();
        match self.clock {
            Clock::Running if self.next_tick < duration => {}
            Clock::Finished { skipped: true } if (1..=duration).contains(&self.next_tick) => {}
            Clock::Finished { skipped: false } if self.next_tick == duration => {}
            _ => return Err("cinematic clock/outcome/endpoint mismatch".into()),
        }
        self.scene.validate(self.kind, self.next_tick)?;
        match (&self.presented, self.next_tick) {
            (None, 0) => {}
            (Some(p), n) if n > 0 => {
                if p.draw_frame != n
                    || p.timeline_tick.checked_add(1) != Some(p.draw_frame)
                    || p.scene != self.scene
                {
                    return Err(
                        "presented source boundary differs from canonical scene/clock".into(),
                    );
                }
                p.scene.validate(self.kind, n)?;
                if p.effects.len() > 111
                    || p.items.len() > 64
                    || !ordered(p.effects.iter().map(|e| e.slot))
                    || !ordered(p.items.iter().map(|i| i.slot))
                {
                    return Err("invalid presented pool slots/order".into());
                }
                for e in &p.effects {
                    e.validate()?;
                }
                for i in &p.items {
                    i.validate()?;
                }
                if self.kind == Kind::Prison && (!p.effects.is_empty() || !p.items.is_empty()) {
                    return Err("Prison snapshot contains unsupported inherited C9 pools".into());
                }
            }
            _ => return Err("cinematic published frame absent/invented".into()),
        }
        if self.canonical.effects_digest.len() != 64 || self.canonical.items_digest.len() != 64 {
            return Err("canonical owner stamp malformed".into());
        }
        Ok(())
    }
    ///Existing GameSnapshot must first restore actual current pools/RNG. This
    ///never reconstructs live velocity/RNG from pre-update presentation records.
    pub(crate) fn restore(
        &self,
        items: &WorldItems,
        effects: &WorldEffects,
        combat: &CombatDirector,
    ) -> Result<CinematicSession, String> {
        self.restore_with_rng(items, effects, combat.rng_state())
    }
    pub(crate) fn kind(&self) -> Cinematic {
        self.kind.source()
    }
    pub(crate) fn restore_with_rng(
        &self,
        items: &WorldItems,
        effects: &WorldEffects,
        rng: u32,
    ) -> Result<CinematicSession, String> {
        self.validate()?;
        if stamp(items, effects, rng)? != self.canonical {
            return Err("canonical restored owners differ from cinematic checkpoint".into());
        }
        let status = match self.clock {
            Clock::Running => PlaybackStatus::Running,
            Clock::Finished { skipped } => PlaybackStatus::Finished(if skipped {
                SceneOutcome::Skipped
            } else {
                SceneOutcome::TimedOut
            }),
        };
        let playback =
            CinematicPlayback::restore_semantic(self.kind.source(), self.next_tick, status)?;
        let last_published = self
            .presented
            .as_ref()
            .map(|p| {
                Ok::<_, String>(PublishedSnapshot {
                    timeline_tick: p.timeline_tick,
                    draw_frame: p.draw_frame,
                    scene: p.scene.source(self.kind)?,
                    pools: PoolSnapshot {
                        effects: p
                            .effects
                            .iter()
                            .map(Effect::source)
                            .collect::<Result<_, _>>()?,
                        items: p.items.iter().map(|i| (i.slot, i.source())).collect(),
                    },
                })
            })
            .transpose()?;
        Ok(CinematicSession {
            scene: self.scene.source(self.kind)?,
            playback,
            last_published,
        })
    }
}



///One pre-late presentation pool snapshot, shared by authored scene codecs.
///Current canonical pools remain owned/serialized by GameSnapshot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PresentedPools {
    effects: Vec<Effect>,
    items: Vec<Item>,
}
impl PresentedPools {
    pub(crate) fn capture(p: &PoolSnapshot) -> Result<Self, String> {
        let PoolSnapshot { effects, items } = p;
        let result = Self {
            effects: effects.iter().map(Effect::of).collect::<Result<_, _>>()?,
            items: items
                .iter()
                .map(|(slot, item)| Item::of(*slot, item))
                .collect::<Result<_, _>>()?,
        };
        result.validate()?;
        Ok(result)
    }
    fn validate(&self) -> Result<(), String> {
        if self.effects.len() > 111
            || self.items.len() > 64
            || !ordered(self.effects.iter().map(|e| e.slot))
            || !ordered(self.items.iter().map(|i| i.slot))
        {
            return Err("presented cinematic pool slots/order invalid".into());
        }
        for e in &self.effects {
            e.validate()?;
        }
        for i in &self.items {
            i.validate()?;
        }
        Ok(())
    }
    pub(crate) fn prepare(&self) -> Result<PoolSnapshot, String> {
        self.validate()?;
        Ok(PoolSnapshot {
            effects: self
                .effects
                .iter()
                .map(Effect::source)
                .collect::<Result<_, _>>()?,
            items: self.items.iter().map(|i| (i.slot, i.source())).collect(),
        })
    }
}
///Association receipt only. No canonical item/effect/RNG payload duplication.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct CanonicalOwnerReceipt(CanonicalStamp);
impl CanonicalOwnerReceipt {
    pub(crate) fn capture(
        items: &WorldItems,
        effects: &WorldEffects,
        rng: u32,
    ) -> Result<Self, String> {
        Ok(Self(stamp(items, effects, rng)?))
    }
    pub(crate) fn verify(
        &self,
        items: &WorldItems,
        effects: &WorldEffects,
        rng: u32,
    ) -> Result<(), String> {
        if self.0 != stamp(items, effects, rng)? {
            return Err(
                "campaign current canonical pools/RNG differ from checkpoint receipt".into(),
            );
        }
        Ok(())
    }
}
