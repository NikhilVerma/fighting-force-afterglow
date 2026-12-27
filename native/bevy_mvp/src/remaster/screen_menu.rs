//! A controller smoke check of the actual title menu. This fixture has no
//! player socket, gameplay recorder, window, device backend or frame sampler.
#[path = "screen_graphics.rs"]
mod graphics;
use super::{HEIGHT, Monitor, Options, WIDTH};
use bevy::{
    diagnostic::FrameTimeDiagnosticsPlugin,
    input::gamepad::{
        GamepadConnection, GamepadConnectionEvent, RawGamepadButtonChangedEvent, RawGamepadEvent,
    },
    prelude::*,
};
use bevy_egui::{
    EguiContext, EguiFullOutput, EguiPostUpdateSet, PrimaryEguiContext,
    egui::{Rect, Shape},
    input::FocusedNonWindowEguiContext,
};
use serde_json::json;
use std::{ffi::OsString, fs::File, io::Write, path::Path};

/// A closed argument set separate from the screen-only player's protocol.
pub(super) fn parse(args: &[OsString]) -> Result<Options, String> {
    let mut args = args.iter().peekable();
    if args
        .peek()
        .is_some_and(|s| !s.as_encoded_bytes().starts_with(b"--"))
    {
        args.next();
    }
    let (mut menu, mut trace, mut pixel_ratio) = (false, false, 1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--menu-rehearsal") if !menu => menu = true,
            Some("--trace") if !trace => {
                let value = args.next().ok_or("Missing menu trace path")?;
                if value.is_empty() || value.as_encoded_bytes().starts_with(b"--") {
                    return Err("Missing menu trace path".into());
                }
                trace = true;
            }
            Some("--retina") if pixel_ratio == 1 => pixel_ratio = 2,
            _ => return Err(format!("Cannot combine menu rehearsal with {arg:?}")),
        }
    }
    if !trace || !menu {
        return Err("Menu rehearsal requires --trace in a dedicated directory".into());
    }
    Ok(Options {
        output: super::Output::Menu,
        labels: false,
        all_frames: false,
        pixel_ratio,
        rehearsal: false,
    })
}

#[derive(Resource, Default)]
struct Paint {
    labels: Vec<(String, Rect)>,
    focus: Option<String>,
    scale: f32,
}

/// Observe Egui's actual clipped text before the renderer tessellates it.
/// This never requests widget focus or dispatches a menu action.
fn observe(
    mut output: Query<(&mut EguiContext, &EguiFullOutput), With<PrimaryEguiContext>>,
    mut paint: ResMut<Paint>,
) {
    fn collect(shape: &Shape, clip: Rect, labels: &mut Vec<(String, Rect)>) {
        match shape {
            Shape::Text(text) => {
                let bounds = text.visual_bounding_rect();
                if clip.contains_rect(bounds) {
                    labels.push((text.galley.text().to_owned(), bounds));
                }
            }
            Shape::Vec(children) => {
                for child in children {
                    collect(child, clip, labels);
                }
            }
            _ => {}
        }
    }
    paint.labels.clear();
    paint.focus = None;
    let Ok((mut context, output)) = output.single_mut() else {
        return;
    };
    let Some(full) = &output.0 else { return };
    paint.scale = full.pixels_per_point;
    for clipped in &full.shapes {
        collect(&clipped.shape, clipped.clip_rect, &mut paint.labels);
    }
    let ctx = context.get_mut();
    let focus = ctx
        .memory(|m| m.focused())
        .and_then(|id| ctx.read_response(id))
        .and_then(|response| {
            paint
                .labels
                .iter()
                .find(|(_, rect)| response.rect.contains(rect.center()))
        })
        .map(|(text, _)| text.clone());
    paint.focus = focus;
}

pub(super) fn install(app: &mut App) -> Result<(), String> {
    if !app
        .world()
        .contains_resource::<crate::modern_menu::MenuState>()
        || app.is_plugin_added::<FrameTimeDiagnosticsPlugin>()
    {
        return Err("Menu rehearsal needs the normal menu with frame timings disabled".into());
    }
    for key in [
        "FF_REM_CAMPAIGN_STATE",
        "FF_REM_CAMPAIGN_TRACE_BASE",
        "FF_WAIT_FOR_PLAYER",
    ] {
        if std::env::var_os(key).is_some() {
            return Err(format!("Unset {key} for menu rehearsal"));
        }
    }
    if std::env::var_os("FF_REM_USER_DATA").is_none_or(|v| v.is_empty()) {
        return Err("Menu rehearsal requires a private FF_REM_USER_DATA directory".into());
    }
    app.init_resource::<Paint>().add_systems(
        PostUpdate,
        observe
            .after(EguiPostUpdateSet::EndPass)
            .before(EguiPostUpdateSet::ProcessOutput),
    );
    Ok(())
}

struct Tour<'a> {
    app: &'a mut App,
    pad: Entity,
    frame: u64,
    output: &'a Path,
    log: File,
    display: &'a Monitor,
    ratio: u32,
    enter_game: bool,
}

impl Tour<'_> {
    fn update(&mut self) -> Result<(), String> {
        self.app.update();
        self.frame += 1;
        if let Some(exit) = self.app.should_exit() {
            return Err(format!("Menu exited during rehearsal: {exit:?}"));
        }
        let world = self.app.world_mut();
        if world.query::<&Window>().iter(world).next().is_some() {
            return Err("Offscreen menu created a window".into());
        }
        if !self.enter_game && *world.resource::<State<crate::game::GamePhase>>().get() != crate::game::GamePhase::Title
        {
            return Err("Menu route left the title".into());
        }
        Ok(())
    }

    fn edge(&mut self, button: GamepadButton, pressed: bool) -> Result<(), String> {
        self.app.world_mut().write_message(RawGamepadEvent::Button(
            RawGamepadButtonChangedEvent::new(self.pad, button, if pressed { 1. } else { 0. }),
        ));
        self.update()?;
        let world = self.app.world();
        let pad = world
            .get::<Gamepad>(self.pad)
            .ok_or("Controller disconnected")?;
        let received = if pressed {
            pad.just_pressed(button)
        } else {
            pad.just_released(button)
        };
        if !received {
            return Err(format!(
                "Controller failed to receive {button:?}, pressed={pressed}"
            ));
        }
        writeln!(
            self.log,
            "{}",
            json!({"frame":self.frame, "button":format!("{button:?}"),
            "pressed":pressed, "received":received, "focus":world.resource::<Paint>().focus})
        )
        .map_err(|e| e.to_string())
    }

    fn tap(&mut self, button: GamepadButton) -> Result<(), String> {
        self.edge(button, true)?;
        self.edge(button, false)?;
        self.update()
    }

    fn choose(&mut self, label: &str) -> Result<(), String> {
        let mut visited = Vec::new();
        let steps = if self.enter_game { 56 } else { 20 };
        for _ in 0..steps {
            let focus = self.app.world().resource::<Paint>().focus.clone();
            if focus.as_deref() == Some(label) {
                // Wait for centered layouts to settle before pressing A.
                self.update()?;
                if self.app.world().resource::<Paint>().focus.as_deref() == Some(label) {
                    return self.tap(GamepadButton::South);
                }
            }
            visited.push(focus);
            self.tap(GamepadButton::DPadDown)?;
        }
        Err(format!("Could not focus {label}, visited {visited:?}"))
    }

    fn shot(
        &mut self,
        name: &str,
        page: &str,
        tab: Option<&str>,
        labels: &[&str],
    ) -> Result<(), String> {
        for _ in 0..5 {
            self.update()?;
        }
        let world = self.app.world();
        let menu = crate::modern_menu::diagnostic(world);
        // The isolated profile starts empty. Prove that both pad selections
        // reached the live renderer and disk, including the return to Classic.
        let render = world.resource::<crate::remaster_rendering::RemasterRenderingSettings>();
        let relit = !matches!(name, "home" | "classic" | "local-coop" | "levels");
        let store = crate::user_settings::SettingsStore::user_default();
        let saved = store.load()?;
        if render.modern_raster != relit || render.stylized() != relit
            || render.hd_textures != relit || render.anisotropic_atlases != relit
            || render.dynamic_shadows() != relit
            || *render != crate::remaster_rendering::RemasterRenderingSettings::from_preferences(&saved)
            || menu["committed_settings"] != json!(saved)
            || menu["has_unsaved_changes"] != false
            || store.directory.join("settings.json").exists() != (name != "home")
        {
            return Err(format!("Graphics mismatch on {name}, renderer {render:?}"));
        }
        let paint = world.resource::<Paint>();
        let names: Vec<_> = paint.labels.iter().map(|(text, _)| text.as_str()).collect();
        let (w, h) = (WIDTH * self.ratio, HEIGHT * self.ratio);
        let path = self.output.join(format!("{name}.png"));
        self.display.save_png(self.app, self.frame, self.ratio, &path)?;
        if menu["page"] != page
            || menu["captures_input"] != true
            || tab.is_some_and(|t| menu["tab"] != t)
            || !labels.iter().all(|label| names.contains(label))
        {
            return Err(format!(
                "Expected {name}, saw page {}, tab {}, labels {names:?}",
                menu["page"], menu["tab"]
            ));
        }
        // A successful menu transition alone cannot prove the GPU painted
        // its text. Keep the actual on-screen bounds for the pixel check.
        let boxes: Vec<_> = paint.labels.iter().filter(|(text,_)|labels.contains(&text.as_str()))
            .map(|(text,rect)|json!({"text":text,"bounds":[rect.min.x,rect.min.y,rect.max.x,rect.max.y]}))
            .collect();
        writeln!(
            self.log,
            "{}",
            json!({"frame":self.frame,"view":name,"page":menu["page"],
            "tab":menu["tab"],"focus":paint.focus,"labels":boxes,"pixels_per_point":paint.scale,
            "style": if relit { "Afterglow" } else { "Classic" },
            "size":[w,h],"windows":0})
        )
        .map_err(|e| e.to_string())
    }
}

pub(super) fn capture(
    app: &mut App,
    display: &Monitor,
    ratio: u32,
    output: &Path,
) -> Result<(), String> {
    let pad = app.world_mut().spawn_empty().id();
    app.world_mut().write_message(GamepadConnectionEvent::new(
        pad,
        GamepadConnection::Connected {
            name: "Controller".into(),
            vendor_id: None,
            product_id: None,
        },
    ));
    let log = File::create(output.join("menu.jsonl")).map_err(|e| e.to_string())?;
    let mut t = Tour {
        app,
        pad,
        frame: 0,
        output,
        log,
        display,
        ratio,
        enter_game: false,
    };
    t.update()?;
    let world = t.app.world_mut();
    let target = world
        .query_filtered::<Entity, With<PrimaryEguiContext>>()
        .single(world)
        .map_err(|e| format!("No offscreen primary Egui camera: {e}"))?;
    // Route pad navigation to the texture-backed camera. Nothing asks for OS focus.
    world.insert_resource(FocusedNonWindowEguiContext(target));
    eprintln!(
        "Offscreen menu, zero windows, desktop input, audio output and frame metrics disabled"
    );
    if let Ok(run) = std::env::var("FF_MENU_GRAPHICS_CHECK") {
        return graphics::capture(&mut t, &run);
    }
    t.shot(
        "home",
        "Home",
        None,
        &["New game", "Local co-op", "Settings", "GRAPHICS", "Classic", "Afterglow"],
    )?;
    t.choose("Afterglow")?;
    t.shot("afterglow", "Home", None, &["New game", "GRAPHICS", "Classic", "Afterglow"])?;
    t.choose("Settings")?;
    t.shot(
        "settings",
        "Settings",
        Some("Gameplay"),
        &["Gameplay", "Difficulty", "Normal", "Modern controls", "Action input buffer", "Cancel light attacks early", "Hold punch to chain strikes", "Protection after a hit", "Animation blend time", "Apply", "Back"],
    )?;
    t.tap(GamepadButton::RightTrigger)?;
    let mut controls = vec!["Keyboard & controller", "P1 controller", "P2 controller", "Apply", "Back"];
    use crate::user_settings::controls::Action;
    controls.extend(Action::ALL.map(Action::label));
    t.shot("controls", "Settings", Some("Controls"), &controls)?;
    t.tap(GamepadButton::RightTrigger)?;
    t.shot(
        "moves",
        "Settings",
        Some("Moves"),
        &["Fighting moves", "Walking grab", "Jump kick", "Flying kick", "Slide kick", "Shift + K", "Shift + J", "The left stick always moves. Esc or Start pauses the game.", "Back"],
    )?;
    t.tap(GamepadButton::RightTrigger)?;
    t.shot(
        "graphics",
        "Settings",
        Some("Graphics"),
        &[
            "Display",
            "Classic", "Afterglow",
            "High-resolution textures",
            "Per-pixel lighting",
            "Ground relief",
            "Afterglow · cinematic lighting and reflections",
            "Temporal anti-aliasing",
            "Motion blur",
            "Scenery detail",
            "Living city",
            "Fade obstructions",
            "Impact effects",
            "Finisher slow motion",
            "Dynamic shadows",
            "Ambient occlusion",
            "Apply",
            "Back",
        ],
    )?;
    t.tap(GamepadButton::East)?;
    t.choose("Classic")?;
    t.shot("classic", "Home", None, &["New game", "GRAPHICS", "Classic", "Afterglow"])?;
    t.choose("Local co-op")?;
    t.shot(
        "local-coop",
        "Local",
        None,
        &["Local co-op", "P1    Hawk", "P2    Mace", "Start together", "Stage 11 · Car Park"],
    )?;
    t.tap(GamepadButton::East)?;
    t.choose("Select level")?;
    t.shot(
        "levels",
        "Levels",
        None,
        &["Select level", "Stage 12 · Reception", "Stage 15 · Zeng’s Office", "Load selected level"],
    )?;
    t.log.flush().map_err(|e| e.to_string())
}


