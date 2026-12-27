//! Private controller rehearsal. Three launches share one disposable profile.
//! Only physical pad messages drive the game. The assertions observe its normal
//! save, camera and movement paths without injecting game or renderer state.
use super::{Paint, Tour};
use crate::{
    content::StageBlueprint,
    game::{Body, Fighter, GamePhase, Player, StageRun},
    remaster_rendering::RemasterRenderingSettings,
    user_settings::{GraphicsStyle, Settings, SettingsStore},
};
use bevy::prelude::*;
use serde_json::{Value, json};
use std::io::Write;

fn phase(world: &World) -> GamePhase {
    *world.resource::<State<GamePhase>>().get()
}

fn sample(world: &World) -> Result<Value, String> {
    let player = world
        .iter_entities()
        .find(|e| e.contains::<Player>())
        .ok_or("No local player")?;
    let fighter = player.get::<Fighter>().ok_or("Player has no health")?;
    let body = player.get::<Body>().ok_or("Player has no position")?;
    let run = world.resource::<StageRun>();
    Ok(json!({
        "stage":world.resource::<StageBlueprint>().stage_id.as_str(),
        "tick":run.ticks,"health":fighter.health,"position":body.position.to_array(),
        "wave":run.wave,"kills":run.kills
    }))
}

impl Tour<'_> {
    fn observe_style(
        &mut self,
        name: &str,
        expected: GraphicsStyle,
        state: GamePhase,
    ) -> Result<(), String> {
        let world = self.app.world();
        let menu = crate::modern_menu::diagnostic(world);
        let saved = SettingsStore::user_default().load()?;
        let mut wanted = Settings::default();
        wanted.select_graphics(expected);
        let render = world.resource::<RemasterRenderingSettings>();
        let focus = &world.resource::<Paint>().focus;
        if saved != wanted
            || menu["committed_settings"] != json!(wanted)
            || menu["has_unsaved_changes"] != false
            || phase(world) != state
            || menu["captures_input"] != (state != GamePhase::Playing)
            || *render != RemasterRenderingSettings::from_preferences(&wanted)
        {
            return Err(format!(
                "Mismatch on {name} in {:?} with focus {focus:?}, expected {expected:?} in {state:?}",
                phase(world)
            ));
        }
        let now = if state == GamePhase::Title {
            Value::Null
        } else {
            sample(world)?
        };
        self.display.save_png(
            self.app,
            self.frame,
            self.ratio,
            &self.output.join(format!("{name}.png")),
        )?;
        writeln!(
            self.log,
            "{}",
            json!({
                "view":name,"frame":self.frame,"style":format!("{expected:?}"),
                "phase":format!("{state:?}"),"state":now,"focus":focus,
                "relit":render.stylized(),"original_textures":!render.hd_textures,
                "anisotropy":render.anisotropic_atlases,"windows":0
            })
        )
        .map_err(|e| e.to_string())
    }

    fn play_until(&mut self, tick: u64) -> Result<(), String> {
        let mut playing = false;
        for _ in 0..900 {
            let world = self.app.world();
            if phase(world) == GamePhase::Playing {
                playing = true;
                let now = world.resource::<StageRun>().ticks;
                if now == tick {
                    return Ok(());
                }
                if now > tick {
                    return Err(format!("Stepped past tick {tick} at {now}"));
                }
            } else if playing {
                return Err(format!("Left play before tick {tick}"));
            }
            self.update()?;
        }
        let world = self.app.world();
        Err(format!(
            "Could not reach tick {tick} in {:?}, menu {}",
            phase(world),
            crate::modern_menu::diagnostic(world)["status"]
        ))
    }

    fn switch_on_pause(
        &mut self,
        prior: GraphicsStyle,
        next: GraphicsStyle,
        label: &str,
    ) -> Result<(), String> {
        self.tap(GamepadButton::Start)?;
        for _ in 0..4 {
            self.update()?;
        }
        self.observe_style(&format!("{label}-paused"), prior, GamePhase::Paused)?;
        let frozen = sample(self.app.world())?;
        self.choose(match next {
            GraphicsStyle::Classic => "Classic",
            GraphicsStyle::Afterglow => "Afterglow",
        })?;
        for _ in 0..6 {
            self.update()?;
        }
        self.observe_style(&format!("{label}-selected"), next, GamePhase::Paused)?;
        if sample(self.app.world())? != frozen {
            return Err("The simulation advanced or changed while paused".into());
        }
        self.tap(GamepadButton::Start)
    }
}

pub(super) fn capture(t: &mut Tour<'_>, run: &str) -> Result<(), String> {
    use GraphicsStyle::*;
    let [initial, middle, last] = match run {
        "enable" => [Classic, Afterglow, Afterglow],
        "disable" => [Afterglow, Afterglow, Classic],
        "restart" => [Classic, Classic, Classic],
        _ => return Err("Unknown graphics rehearsal".into()),
    };
    for _ in 0..8 {
        t.update()?;
    }
    t.observe_style("title", initial, GamePhase::Title)?;
    t.choose("Select level")?;
    for _ in 0..6 {
        t.update()?;
    }
    let menu = crate::modern_menu::diagnostic(t.app.world());
    if menu["page"] != "Levels"
        || menu["selected_stage"] != "11"
        || menu["recorded_entry_selected"] == true
    {
        return Err("Expected a fresh Car Park entry".into());
    }
    t.enter_game = true;
    t.choose("Load selected level")?;
    t.play_until(30)?;
    t.observe_style("opening", initial, GamePhase::Playing)?;
    t.switch_on_pause(initial, middle, "first")?;
    t.play_until(60)?;
    t.observe_style("middle", middle, GamePhase::Playing)?;
    t.switch_on_pause(middle, last, "second")?;
    t.play_until(90)?;
    t.observe_style("resumed", last, GamePhase::Playing)?;
    t.log.flush().map_err(|e| e.to_string())
}
