//! Persistent remaster preferences. Campaign state belongs to a different file.
#[path = "control_bindings.rs"]
pub(crate) mod controls;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub(crate) const CONTROL_HINT_MS: u32 = 1000;
pub(crate) const MAX_HIT_GRACE_MS: u32 = 500;
pub(crate) const MAX_ACTION_BUFFER_MS: u32 = 300;
pub(crate) const STICK_RESPONSE_POWER: f32 = 1.5;
// Hold the current 45° heading another 5.625° past the midpoint.
pub(crate) const STICK_HYSTERESIS_SECTORS: f32 = 1.0 / 8.0;

#[derive(bevy::prelude::Resource, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ImpactComfort {
    pub shake_percent: u8,
    pub hit_flash_percent: u8,
}

impl Default for ImpactComfort {
    fn default() -> Self {
        Self { shake_percent: 100, hit_flash_percent: 100 }
    }
}

impl ImpactComfort {
    /// Scale only the projected image. Overlay polygons share this exact offset.
    pub(crate) fn horizontal_offset(self, timer: i32) -> f32 {
        if self.shake_percent == 0 { return 0.; }
        fighting_force_pc_core::pc_impact_view::horizontal_offset(timer)
            * (f32::from(self.shake_percent) / 100.)
    }

    pub(crate) fn flash_strength(self) -> f32 {
        f32::from(self.hit_flash_percent) / 100.
    }
}


/// Independent presentation switches. Old profiles receive the defaults, and
/// switching back to source rendering leaves these choices intact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct SceneOptions {
    pub details: bool,
    pub clear_view: bool,
    pub impacts: bool,
    pub ambience: bool,
    pub finisher_slow_motion: bool,
}

impl Default for SceneOptions {
    fn default() -> Self {
        Self {
            details: true, clear_view: true, impacts: true,
            ambience: true, finisher_slow_motion: false,
        }
    }
}

/// The two one-click choices. Existing advanced setups can also use the modern
/// renderer without its cinematic lighting, which the menu shows as Custom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GraphicsStyle {
    Classic,
    Afterglow,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    pub version: u32,
    pub responsive_controls: bool,
    pub walk_scale: f32,
    pub run_scale: f32,
    pub animation_blend_ms: u32,
    pub action_buffer_ms: u32,
    pub animation_cancels: bool,
    pub hold_to_chain: bool,
    pub toggle_run: bool,
    pub precision_stick: bool,
    pub newest_direction: bool,
    pub separate_interact: bool,
    pub hit_grace_ms: u32,
    pub action_hints: bool,
    pub impact: ImpactComfort,
    pub gamepad_dead_zone: f32,
    pub bindings: controls::Bindings,
    pub modern_raster: bool,
    // Profiles that predate the separate lighting toggle inherited Afterglow
    // when the modern renderer was enabled. A missing file still starts Classic.
    #[serde(default = "legacy_afterglow")]
    pub afterglow: bool,
    pub afterglow_ev: f32,
    pub hd_textures: bool,
    pub ground_relief: bool,
    pub temporal_aa: bool,
    pub motion_blur: bool,
    pub scene: SceneOptions,
    pub lighting: bool,
    pub shadows: bool,
    pub ambient_occlusion: bool,
    pub anisotropic_filtering: bool,
    pub ambient_brightness: u16,
    pub master_volume: f32,
    pub mute: bool,
    pub fullscreen: bool,
    pub vsync: bool,
    pub ui_scale: f32,
    pub show_performance: bool,
    pub playtest_overlay: bool,
    pub god_mode: bool,
    pub difficulty: crate::damage::Difficulty,
}

fn legacy_afterglow() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            responsive_controls: true,
            walk_scale: 1.25,
            run_scale: 1.25,
            animation_blend_ms: 60,
            action_buffer_ms: 100,
            animation_cancels: true,
            hold_to_chain: true,
            toggle_run: false,
            precision_stick: true,
            newest_direction: true,
            separate_interact: false,
            // First trial at the short end of Second Nature's post-hit range.
            hit_grace_ms: MAX_HIT_GRACE_MS,
            action_hints: true,
            impact: ImpactComfort::default(),
            gamepad_dead_zone: 0.18,
            bindings: controls::Bindings::default(),
            // The master switch gates the whole enhanced pipeline. Keep the
            // player's choices underneath it, even while playing in Classic.
            modern_raster: false,
            afterglow: false,
            afterglow_ev: -0.25,
            hd_textures: true,
            ground_relief: false,
            temporal_aa: true,
            motion_blur: true,
            scene: SceneOptions::default(),
            lighting: true,
            shadows: true,
            ambient_occlusion: true,
            anisotropic_filtering: true,
            ambient_brightness: 300,
            master_volume: 1.0,
            mute: false,
            fullscreen: false,
            vsync: true,
            ui_scale: 1.0,
            show_performance: false,
            playtest_overlay: false,
            god_mode: false,
            difficulty: crate::damage::Difficulty::Normal,
        }
    }
}
impl Settings {
    pub(crate) fn graphics_style(&self) -> Option<GraphicsStyle> {
        if !self.modern_raster {
            Some(GraphicsStyle::Classic)
        } else if self.lighting && self.afterglow {
            Some(GraphicsStyle::Afterglow)
        } else {
            None
        }
    }

    pub(crate) fn select_graphics(&mut self, style: GraphicsStyle) {
        self.modern_raster = style == GraphicsStyle::Afterglow;
        self.afterglow = self.modern_raster;
        if self.modern_raster {
            self.lighting = true;
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err(format!("unsupported settings version {}", self.version));
        }
        self.bindings.validate()?;
        for (name, value, min, max) in [
            ("walking speed", self.walk_scale, 0.5, 2.0),
            ("running speed", self.run_scale, 0.5, 2.0),
            ("controller dead zone", self.gamepad_dead_zone, 0.05, 0.45),
            ("Afterglow exposure", self.afterglow_ev, -1.0, 1.0),
            ("volume", self.master_volume, 0.0, 1.0),
            ("UI scale", self.ui_scale, 0.75, 1.75),
        ] {
            if !value.is_finite() || !(min..=max).contains(&value) {
                return Err(format!("invalid {name}"));
            }
        }
        if self.animation_blend_ms > 150
            || self.action_buffer_ms > MAX_ACTION_BUFFER_MS
            || self.hit_grace_ms > MAX_HIT_GRACE_MS
            || self.impact.shake_percent > 100
            || self.impact.hit_flash_percent > 100
            || self.ambient_brightness > 1000
        {
            return Err("setting exceeds supported range".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub(crate) struct SettingsStore {
    pub directory: PathBuf,
}
impl SettingsStore {
    pub fn user_default() -> Self {
        #[cfg(windows)]
        if let Ok(directory) = crate::user_storage::windows_directory() {
            return Self { directory };
        }
        let directory = std::env::var_os("FF_REM_USER_DATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let home = std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("."));
                home.join("Library/Application Support/Fighting Force Remaster")
            });
        Self { directory }
    }
    pub fn load(&self) -> Result<Settings, String> {
        let path = self.directory.join("settings.json");
        if !path.exists() {
            return Ok(Settings::default());
        }
        let settings: Settings =
            serde_json::from_slice(&fs::read(&path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        settings.validate()?;
        Ok(settings)
    }
    pub fn save(&self, settings: &Settings) -> Result<(), String> {
        settings.validate()?;
        atomic_json(&self.directory.join("settings.json"), settings)
    }
}

pub(crate) fn atomic_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let parent = path.parent().ok_or("settings path has no parent")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create(&temp).map_err(|e| e.to_string())?;
    file.write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())?;
    drop(file);
    crate::user_storage::publish(&temp, path).map_err(|e| e.to_string())
}


