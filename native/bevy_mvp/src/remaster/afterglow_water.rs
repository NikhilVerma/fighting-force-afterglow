//! Ground disturbance belongs to the drawn pose. The two lowest patches on
//! the skinned fighter are normally the boots. A hand or shoulder hitting
//! the ground during a fall is allowed to leave a ring too.

use bevy::{mesh::VertexAttributeValues, prelude::*};
use std::collections::VecDeque;

pub(super) const CAPACITY: usize = 16;
const DURATION: f32 = 0.77;
const WET_PLANE: f32 = 0.065;
const LIFT: f32 = 0.115;

#[derive(Default)]
pub(super) struct Wakes {
    soles: std::collections::HashMap<Entity, [Sole; 2]>,
    active: VecDeque<Splash>,
}

#[derive(Clone, Copy)]
struct Splash {
    point: Vec2,
    start: f32,
    strength: f32,
}

#[derive(Default)]
struct Sole {
    planted: Option<Vec3>,
    crest: f32,
    last: Option<f32>,
}

impl Sole {
    fn observe(&mut self, point: Vec3, now: f32) -> Option<Splash> {
        let Some(plant) = self.planted else {
            self.planted = Some(point);
            self.crest = point.y;
            return None;
        };
        if point.distance_squared(plant) > 2.25 && self.crest < LIFT {
            // New placement or a restored pose. No trail through the jump.
            *self = Self::default();
            return self.observe(point, now);
        }
        self.crest = self.crest.max(point.y);
        if point.y > WET_PLANE {
            return None;
        }
        let hit = self.crest > LIFT;
        // Slides skim the water without lifting clear of the ground.
        let skid = point.xz().distance_squared(plant.xz()) > 0.40 * 0.40;
        if !(hit || skid) {
            return None;
        }
        self.planted = Some(point);
        let rise = std::mem::replace(&mut self.crest, point.y);
        if point.y < -0.18 || self.last.is_some_and(|then| now - then < 0.18) {
            return None;
        }
        self.last = Some(now);
        Some(Splash {
            point: point.xz(),
            start: now,
            strength: if hit {
                (0.50 + rise * 1.42).min(1.35)
            } else {
                0.37
            },
        })
    }
}

pub(super) fn contacts(mesh: &Mesh, pose: &GlobalTransform) -> [Option<Vec3>; 2] {
    let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return [None; 2];
    };
    let mut lowest = [f32::INFINITY; 2];
    for &[x, y, _] in positions {
        let i = usize::from(x > 0.0);
        lowest[i] = lowest[i].min(y);
    }
    let mut points = [Vec3::ZERO; 2];
    let mut count = [0; 2];
    for &pos in positions {
        let i = usize::from(pos[0] > 0.0);
        if pos[1] < lowest[i] + 0.035 {
            count[i] += 1;
            points[i] += Vec3::from(pos);
        }
    }
    std::array::from_fn(|i| {
        (count[i] > 0).then(|| pose.transform_point(points[i] / count[i] as f32))
    })
}

impl Wakes {
    

    pub(super) fn step_contacts(
        &mut self,
        now: f32,
        actors: impl Iterator<Item = (Entity, [Option<Vec3>; 2])>,
    ) -> [Vec4; CAPACITY] {
        self.active
            .retain(|wake| (0.0..DURATION).contains(&(now - wake.start)));
        let mut present = Vec::with_capacity(self.soles.len());
        for (entity, contacts) in actors {
            present.push(entity);
            let feet = self.soles.entry(entity).or_default();
            for (foot, contact) in feet.iter_mut().zip(contacts) {
                if let Some(pos) = contact
                    && let Some(wake) = foot.observe(pos, now)
                {
                    if self.active.len() == CAPACITY {
                        self.active.pop_front();
                    }
                    self.active.push_back(wake);
                }
            }
        }
        self.soles.retain(|entity, _| present.contains(entity));
        if present.is_empty() {
            self.active.clear();
        }
        let mut visible = [Vec4::ZERO; CAPACITY];
        for (out, wake) in visible.iter_mut().zip(&self.active) {
            *out = Vec4::new(
                wake.point.x,
                wake.point.y,
                (now - wake.start) / DURATION,
                wake.strength,
            );
        }
        visible
    }
}


