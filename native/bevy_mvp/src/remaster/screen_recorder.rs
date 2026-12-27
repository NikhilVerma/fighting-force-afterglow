//! Audit the result independently. The controller never receives this file,
//! and never receives training annotations. Counts refer to actual stage state.
use crate::{
    content::StageBlueprint,
    game::{Body, DevStart, Enemy, Fighter, GamePhase, Player, PlayerSlot, Prop},
    player_life::PlayerLives,
    presentation::FollowCamera,
    stage_flow::StageRun,
    stage_scene_visual::{
        DamageableSceneObject, FinalDoorVisual, SlidingDoorVisual, Stage12GatePart,
    },
    stage_visual::{GroundItemVisual, StaticVisual},
};
use bevy::prelude::*;
use serde_json::json;
use std::{
    fs::File,
    io::{BufWriter, Write},
    path::Path,
};

pub(super) struct Recorder {
    result: BufWriter<File>,
    received: BufWriter<File>,
    labels: Option<BufWriter<File>>,
    last: Option<(String, GamePhase)>,
}

impl Recorder {
    pub fn open(path: &Path, labels: bool) -> Result<Self, String> {
        let create = |name: &str| {
            File::create(path.join(name))
                .map(BufWriter::new)
                .map_err(|e| e.to_string())
        };
        let mut received = create("received.tsv")?;
        writeln!(received, "frame\tkeys\tcaptured_us").map_err(|e| e.to_string())?;
        Ok(Self {
            result: create("outcome.jsonl")?,
            received,
            labels: labels.then(|| create("training.jsonl")).transpose()?,
            last: None,
        })
    }

    pub fn record(&mut self, world: &mut World, tick: u64) -> Result<(), String> {
        if world.resource::<DevStart>().god_mode {
            return Err("Invalid playtest: invulnerability enabled".into());
        }
        // The ordinary gameplay event clock pauses for cutscenes. Observe the
        // input plugin's actual held state on the recorder clock throughout.
        let keys = world.resource::<ButtonInput<KeyCode>>();
        let mut mask = 0u16;
        for (index, (key, _)) in super::KEYS.iter().enumerate() {
            if keys.pressed(*key) {
                mask |= 1 << index;
            }
        }
        // Match timestamped audio requests to the update which just ended.
        // Wall time is for the offline mixer only, never the simulation clock.
        let captured_us = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_micros();
        writeln!(self.received, "{tick}\t{mask}\t{captured_us}").map_err(|e| e.to_string())?;
        let phase = *world.resource::<State<GamePhase>>().get();
        let stage = world.resource::<StageBlueprint>().stage_id.as_str();
        let changed = self
            .last
            .as_ref()
            .is_none_or(|(s, p)| s != stage || *p != phase);
        if !changed
            && phase == GamePhase::Cleared
            && !crate::campaign_scene_host::active(world)
            && crate::stage_entry::pending_target_stage(world).is_none()
            && !crate::finale_host::active(world)
        {
            return Err(format!(
                "stage {stage} cleared without an accepted successor or scene"
            ));
        }
        if changed || tick % 15 == 0 || phase == GamePhase::Cinematic {
            self.last = Some((stage.to_owned(), phase));
            let mut actors = world.query::<(
                &Fighter,
                &Body,
                Has<Player>,
                Has<Enemy>,
                Option<&crate::game::ActorSlot>,
            )>();
            let mut hp = None;
            let mut position = None;
            let mut opponents = 0;
            for (fighter, body, is_player, is_enemy, slot) in actors.iter(world) {
                if is_player && slot.is_none_or(|owner| owner.0 == 0) {
                    hp = Some(fighter.health);
                    position = Some(body.position.to_array());
                }
                if is_enemy && fighter.health > 0 {
                    opponents += 1;
                }
            }
            let run = world.resource::<StageRun>();
            let lives = world.resource::<PlayerLives>().get(PlayerSlot::FIRST);
            let mut row = json!({"frame":tick,"stage": self.last.as_ref().unwrap().0,"phase":phase,
                "wave":run.wave,"kills":run.kills,"opponents":opponents,"lives":lives.remaining,
                "score":lives.score,"hp":hp,"position":position,"progress":run.progress,
                "god":false,"stage_tick":run.ticks});
            if phase == GamePhase::Cinematic {
                let scene = crate::campaign_scene_host::diagnostic_state(world);
                if let Some(error) = scene["error"].as_str() {
                    return Err(format!("campaign presentation at tick {tick}: {error}"));
                }
                row["scene"] = scene;
            }
            writeln!(self.result, "{row}").map_err(|e| e.to_string())?;
            if changed || tick % 150 == 0 {
                self.received.flush().map_err(|e| e.to_string())?;
                self.result.flush().map_err(|e| e.to_string())?;
            }
        }
        if let Some(labels) = self.labels.as_mut()
            && tick % super::PERIOD == 0
        {
            let objects = if phase == GamePhase::Playing {
                projected_meshes(world)
            } else {
                Vec::new()
            };
            writeln!(labels, "{}", json!({"frame":tick,"objects":objects}))
                .map_err(|e| e.to_string())?;
            if tick % 150 == 0 {
                labels.flush().map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    pub fn finish(mut self) -> Result<(), String> {
        self.received.flush().map_err(|e| e.to_string())?;
        self.result.flush().map_err(|e| e.to_string())?;
        if let Some(target) = &mut self.labels {
            target.flush().map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

// Offline training annotations. These are loose projected boxes, not a
// visibility oracle. Occluded examples need review when curating the set.
fn projected_meshes(world: &World) -> Vec<serde_json::Value> {
    let Some((camera, view)) = world.iter_entities().find_map(|e| {
        if !e.contains::<FollowCamera>() {
            return None;
        }
        Some((e.get::<Camera>()?, e.get::<GlobalTransform>()?))
    }) else {
        return vec![];
    };
    let meshes = world.resource::<Assets<Mesh>>();
    let props = world
        .iter_entities()
        .filter_map(|e| e.get::<Prop>())
        .map(|p| (p.source_mpd_offset, p))
        .collect::<std::collections::HashMap<_, _>>();
    let mut boxes = Vec::new();
    for e in world.iter_entities() {
        let Some((mesh, pose)) = e.get::<Mesh3d>().zip(e.get::<GlobalTransform>()) else {
            continue;
        };
        if e.get::<ViewVisibility>().is_some_and(|v| !v.get())
            || e.get::<InheritedVisibility>().is_some_and(|v| !v.get())
        {
            continue;
        }
        let origin = e
            .get::<StaticVisual>()
            .map(|v| v.source_mpd_offset)
            .or_else(|| e.get::<DamageableSceneObject>().map(|v| v.offset));
        let prop = e
            .get::<Prop>()
            .or_else(|| origin.and_then(|i| props.get(&i).copied()));
        let label = if e.contains::<Player>() {
            String::from("hero")
        } else if e.contains::<Enemy>() {
            if e.get::<Fighter>().is_some_and(|f| f.health <= 0) {
                "fallen"
            } else {
                "enemy"
            }
            .to_owned()
        } else if let Some(item) = e.get::<GroundItemVisual>() {
            format!("item_{}", item.model_id)
        } else if e.contains::<SlidingDoorVisual>()
            || e.contains::<FinalDoorVisual>()
            || e.contains::<Stage12GatePart>()
        {
            String::from("door")
        } else if let Some(p) = prop {
            format!("{:?}_{}", p.kind, p.model_id)
        } else {
            continue;
        };
        let Some(vertices) = meshes
            .get(&mesh.0)
            .and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION))
            .and_then(|a| a.as_float3())
        else {
            continue;
        };
        let mut lo = Vec2::splat(f32::INFINITY);
        let mut hi = Vec2::splat(f32::NEG_INFINITY);
        for point in vertices {
            if let Ok(screen) =
                camera.world_to_viewport(view, pose.transform_point(Vec3::from(*point)))
            {
                lo = lo.min(screen);
                hi = hi.max(screen);
            }
        }
        lo = lo.max(Vec2::ZERO);
        hi = hi.min(Vec2::new(super::WIDTH as f32, super::HEIGHT as f32));
        if (hi - lo).min_element() < 3. {
            continue;
        }
        let foot = camera
            .world_to_viewport(view, pose.translation())
            .ok()
            .map(|v| v.round().to_array());
        boxes.push(json!([
            label,
            lo.x as i32,
            lo.y as i32,
            hi.x as i32,
            hi.y as i32,
            foot
        ]));
    }
    boxes
}
