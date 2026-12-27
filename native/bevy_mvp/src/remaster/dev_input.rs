//! Fixed-tick input playback for repeatable native gameplay comparisons.
use bevy::prelude::*;
use std::path::Path;

#[derive(Clone, Copy, Debug)]
struct InputWindow {
    first_tick: u64,
    last_tick: u64,
    left: bool,
    right: bool,
    up: bool,
    down: bool,
    run: bool,
    jump: bool,
    attack: Option<char>,
    primary_held: bool,
    camera_distance: bool,
}

#[derive(Resource)]
pub struct InputScript {
    windows: Vec<InputWindow>,
}

#[derive(Default)]
pub struct InputFrame {
    pub movement: Vec2,
    pub run: bool,
    pub jump: bool,
    pub attack: Option<char>,
    pub primary_held: bool,
    pub camera_distance: bool,
}

impl InputScript {
    /// Lines: `first_tick last_tick W+SHIFT+SPACE`. Action keys pulse on first_tick.
    /// `HOLD_J` instead keeps primary input held for the whole window.
    pub fn from_path(path: &Path) -> Result<Self, String> {
        let source = std::fs::read_to_string(path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let mut windows = Vec::new();
        for (index, raw) in source.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let fields: Vec<_> = line.split_whitespace().collect();
            if fields.len() != 3 {
                return Err(format!(
                    "{}:{}: expected 'first last keys'",
                    path.display(),
                    index + 1
                ));
            }
            let first_tick: u64 = fields[0]
                .parse()
                .map_err(|_| format!("{}:{}: invalid first tick", path.display(), index + 1))?;
            let last_tick: u64 = fields[1]
                .parse()
                .map_err(|_| format!("{}:{}: invalid last tick", path.display(), index + 1))?;
            if first_tick == 0 || last_tick < first_tick {
                return Err(format!(
                    "{}:{}: tick range must begin at 1 and increase",
                    path.display(),
                    index + 1
                ));
            }
            let mut window = InputWindow {
                first_tick,
                last_tick,
                left: false,
                right: false,
                up: false,
                down: false,
                run: false,
                jump: false,
                attack: None,
                primary_held: false,
                camera_distance: false,
            };
            for key in fields[2].split('+') {
                match key.to_ascii_uppercase().as_str() {
                    "A" => window.left = true,
                    "D" => window.right = true,
                    "W" => window.up = true,
                    "S" => window.down = true,
                    "SHIFT" => window.run = true,
                    "C" => window.camera_distance = true,
                    "SPACE" if !window.jump => window.jump = true,
                    "HOLD_J" if !window.primary_held => window.primary_held = true,
                    "J" | "K" | "L" | "I" if window.attack.is_none() => {
                        window.attack = key.chars().next().map(|key| key.to_ascii_uppercase())
                    }
                    _ => {
                        return Err(format!(
                            "{}:{}: invalid or repeated key {key}",
                            path.display(),
                            index + 1
                        ));
                    }
                }
            }
            windows.push(window);
        }
        Ok(Self { windows })
    }

    pub fn frame(&self, tick: u64) -> InputFrame {
        let mut left = false;
        let mut right = false;
        let mut up = false;
        let mut down = false;
        let mut frame = InputFrame::default();
        for window in &self.windows {
            if !(window.first_tick..=window.last_tick).contains(&tick) {
                continue;
            }
            left |= window.left;
            right |= window.right;
            up |= window.up;
            down |= window.down;
            frame.run |= window.run;
            frame.primary_held |= window.primary_held;
            frame.camera_distance |= window.camera_distance;
            if window.first_tick == tick {
                frame.attack = window.attack.or(frame.attack);
                frame.jump |= window.jump;
            }
        }
        frame.movement = Vec2::new(
            (right as i8 - left as i8) as f32,
            (up as i8 - down as i8) as f32,
        )
        .normalize_or_zero();
        frame
    }
}
