//! Device-local steering before the ordinary PC action and facing checks.
//! Only physical state lives here. Never restore a held key from a save.
use super::{Action, DeviceKind, DeviceSample, PlayerSlot, RoutedFrames, combine, route};
use bevy::prelude::*;
use std::{
    collections::HashMap,
    f32::consts::{FRAC_1_SQRT_2, FRAC_PI_4},
};

#[derive(Clone, Copy, Debug)]
struct Axis {
    held: [bool; 2],
    pressed: [bool; 2],
}

fn difference([negative, positive]: [bool; 2]) -> f32 {
    (positive as i8 - negative as i8) as f32
}

/// Preserve both sides until the control mode is known. Subtracting them
/// while sampling would make an opposed pair indistinguishable from rest.
#[derive(Clone, Copy, Debug)]
pub(super) struct Directions([Axis; 2]);

impl Directions {
    pub(super) fn sample(held: impl Fn(Action) -> bool, edge: impl Fn(Action) -> bool) -> Self {
        use Action::*;
        Self([[Left, Right], [Back, Forward]].map(|pair| Axis {
            held: pair.map(&held),
            pressed: pair.map(&edge),
        }))
    }

    pub(super) fn axis(self) -> Vec2 {
        Vec2::from_array(self.0.map(|axis| difference(axis.held)))
    }

    fn any_held(self) -> bool {
        self.0.iter().any(|axis| axis.held.contains(&true))
    }
}

#[derive(Default)]
struct Opposites {
    previous: [bool; 2],
    winner: f32,
}

impl Opposites {
    fn update(&mut self, axis: Axis) -> f32 {
        self.winner = match axis.held {
            [true, true] => match axis.pressed {
                // Two fresh edges have no reliable order. With no reported
                // edges we can still detect a new hold from sampled levels.
                [false, false] => match self.previous {
                    [true, true] => self.winner,
                    [false, false] => 0.0,
                    previous => -difference(previous),
                },
                pressed => difference(pressed),
            },
            held => difference(held),
        };
        self.previous = axis.held;
        self.winner
    }
}

// 0044F14A–0044F19D maps down to zero, then down-right, right, etc.
// Use exact zeros so the PC sign tests cannot turn a cardinal into a diagonal.
const D: f32 = FRAC_1_SQRT_2;
const HEADINGS: [Vec2; 8] = [
    Vec2::NEG_Y,
    Vec2::new(D, -D),
    Vec2::X,
    Vec2::new(D, D),
    Vec2::Y,
    Vec2::new(-D, D),
    Vec2::NEG_X,
    Vec2::new(-D, -D),
];

use crate::user_settings::{STICK_HYSTERESIS_SECTORS, STICK_RESPONSE_POWER};

#[derive(Default)]
struct DeviceSteering {
    axes: [Opposites; 2],
    sector: Option<usize>,
    seen: bool,
}

impl DeviceSteering {
    /// Input already passed through the saved radial dead zone and rescale.
    fn precision(&mut self, analog: Vec2) -> Vec2 {
        let radius = analog.length();
        if !radius.is_finite() || radius == 0.0 {
            self.sector = None;
            return Vec2::ZERO;
        }
        let count = HEADINGS.len() as f32;
        let angle = (analog.x.atan2(-analog.y) / FRAC_PI_4).rem_euclid(count);
        let sector = self
            .sector
            .filter(|&last| {
                let delta = (angle - last as f32).abs();
                delta.min(count - delta) <= 0.5 + STICK_HYSTERESIS_SECTORS
            })
            .unwrap_or_else(|| angle.round() as usize % HEADINGS.len());
        self.sector = Some(sector);
        let speed = if radius >= 1.0 - f32::EPSILON {
            1.0
        } else {
            radius.powf(STICK_RESPONSE_POWER)
        };
        HEADINGS[sector] * speed
    }

    fn movement(&mut self, sample: &DeviceSample, newest: bool, precision: bool) -> (Vec2, Vec2) {
        let digital = if newest {
            let [x, y] = sample.digital.0;
            Vec2::new(self.axes[0].update(x), self.axes[1].update(y))
        } else {
            self.axes = Default::default();
            sample.digital.axis()
        };
        if precision && matches!(sample.kind, DeviceKind::Gamepad(_)) {
            // Even a tied pair owns the D-pad. Drifting sticks must not
            // turn simultaneous opposite presses into a directional step.
            if sample.digital.any_held() {
                self.sector = None;
                return (Vec2::ZERO, digital.normalize_or_zero());
            }
            return (self.precision(sample.analog), digital);
        }
        self.sector = None;
        (sample.analog, digital)
    }
}

/// Entity identity includes the gamepad generation. Routing also drops a
/// device's history if its player changes or it misses a sample.
#[derive(Resource, Default)]
pub(crate) struct SteeringMemory {
    devices: HashMap<(PlayerSlot, DeviceKind), DeviceSteering>,
}

impl SteeringMemory {
    pub(crate) fn clear(&mut self) {
        self.devices.clear();
    }
}

pub(in crate::game) fn route_with_steering(
    samples: impl IntoIterator<Item = DeviceSample>,
    memory: Option<&mut SteeringMemory>,
    newest_direction: bool,
    precision_stick: bool,
) -> RoutedFrames {
    if !newest_direction && !precision_stick {
        if let Some(memory) = memory {
            memory.clear();
        }
        return route(samples);
    }
    let Some(memory) = memory else {
        return combine(samples, |sample| {
            DeviceSteering::default().movement(sample, newest_direction, precision_stick)
        });
    };
    for device in memory.devices.values_mut() {
        device.seen = false;
    }
    let frames = combine(samples, |sample| {
        // Anonymous samples from the compatibility wrappers have no stable
        // identity and cannot inherit another pad's history.
        let mut anonymous = DeviceSteering::default();
        let device = match sample.kind {
            DeviceKind::Gamepad(None) => &mut anonymous,
            kind => memory.devices.entry((sample.owner, kind)).or_default(),
        };
        device.seen = true;
        device.movement(sample, newest_direction, precision_stick)
    });
    memory.devices.retain(|_, device| device.seen);
    frames
}


