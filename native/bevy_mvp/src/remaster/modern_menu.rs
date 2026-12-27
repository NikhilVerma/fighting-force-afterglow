//! Native remaster menus. Egui owns desktop widgets/focus; game state stays in ECS.
#[path = "menu_style.rs"]
mod menu_style;
use menu_style::{action as button, theme};
#[path="control_editor.rs"]
mod control_editor;
#[path = "gameplay_settings.rs"]
mod gameplay_settings;
#[path = "graphics_settings.rs"]
mod graphics_settings;
#[path="coop_lobby.rs"]
mod coop_lobby;
use crate::{
    campaign_state::CampaignState,
    content::StageBlueprint,
    game::{DevStart, GamePhase, StageRun},
    level_entries::{EntryStore, LevelEntry},
    recording::{campaign_status, checkpoint_status, ui_error, LOAD_HELP, SAVE_HELP, RESTORE_HELP},
    telemetry::Telemetry,
    stage_catalog::{StageId, campaign_stages},
    user_settings::{GraphicsStyle, Settings, SettingsStore},
};
use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    input::InputSystems,
    prelude::*,
};
use bevy_egui::{
    EguiContexts, EguiGlobalSettings, EguiInput, EguiPlugin, EguiPreUpdateSet,
    EguiPrimaryContextPass, PrimaryEguiContext, egui,
};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
};


#[derive(Clone, Debug)]
pub(crate) struct LaunchRequest {
    pub stage: StageId,
    pub state: Option<CampaignState>,
}
#[derive(Resource, Clone, Default)]
pub(crate) struct Navigation(Arc<Mutex<Option<LaunchRequest>>>);
impl Navigation {
    pub fn take(&self) -> Option<LaunchRequest> {
        self.0.lock().expect("menu navigation").take()
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Home,
    Local,
    Levels,
    Settings,
    HighScores,
}
#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Gameplay,
    Controls,
    Moves,
    Graphics,
    Audio,
    Interface,
    Developer,
}
impl Tab {
    const ALL: [Self; 7] = [
        Self::Gameplay,
        Self::Controls,
        Self::Moves,
        Self::Graphics,
        Self::Audio,
        Self::Interface,
        Self::Developer,
    ];
    fn name(self) -> &'static str {
        match self {
            Self::Gameplay => "Gameplay",
            Self::Controls => "Controls",
            Self::Moves => "Moves",
            Self::Graphics => "Graphics",
            Self::Audio => "Audio",
            Self::Interface => "Interface",
            Self::Developer => "Developer",
        }
    }
}
struct Validation {
    handle: Option<JoinHandle<Result<LaunchRequest, String>>>,
    cancel: Arc<AtomicBool>,
}
impl Drop for Validation {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}
#[derive(Resource)]
pub(crate) struct MenuState {
    pub settings: Settings,
    pub capture: bool,
    pub wait_for_release: bool,
    draft: Settings,
    lobby: coop_lobby::Lobby,
    binding: Option<control_editor::Capture>,
    binding_consumed: bool,
    page: Page,
    tab: Tab,
    status: String,
    focus_first: bool,
    closing: bool,
    last_phase: GamePhase,
    selected_stage: String,
    use_entry: bool,
    draft_player: Option<fighting_force_pc_core::pc_player_character::PcPlayerCharacter>,
    entries: BTreeMap<String, LevelEntry>,
    store: SettingsStore,
    game_root: PathBuf,
    mods: Vec<PathBuf>,
    validation: Option<Validation>,
}
impl MenuState {
    pub(crate) fn binding_input_active(&self) -> bool { self.binding.is_some() || self.binding_consumed }
    pub(crate) fn restore_checkpoint_phase(&mut self,phase:GamePhase){
        self.binding = None;
        self.last_phase=phase;self.page=Page::Home;self.capture=phase!=GamePhase::Playing;
        self.closing=false;self.focus_first=true;self.wait_for_release=false;self.draft_player=None;
    }
    pub(crate) fn return_home(&mut self) {
        self.binding = None;
        self.page=Page::Home;self.capture=true;self.wait_for_release=true;
        self.focus_first=true;self.closing=false;self.status.clear();
    }
}
///Accepted checkpoint restore supersedes only the still-pending entry request.
///Keep this World boundary shared with future prepared-stage cancellation.
pub(crate) fn cancel_pending_entry(world:&mut World){
    crate::stage_entry::cancel_pending_entry(world);
    cancel_validation(world);
}
fn cancel_validation(world:&mut World){
    let pending=world.get_resource_mut::<MenuState>().and_then(|mut menu|{
        let pending=menu.validation.take();if pending.is_some(){menu.status.clear();}pending
    });
    let cancelled=pending.is_some();
    //Validation::drop signals cancellation and joins; discard even a completed
    //success BEFORE Update can publish it. Do not clear Navigation/AppExit.
    drop(pending);
    if cancelled {
        let tick=world.get_resource::<StageRun>().map_or(0,|run|run.ticks);
        if let Some(mut telemetry)=world.get_resource_mut::<crate::telemetry::Telemetry>(){
            telemetry.record_event(tick,"menu_pending_entry_cancelled","accepted checkpoint restore");
        }
    }
}

#[derive(Message, Clone, Debug)]
enum Action {
    Resume,
    QuickSave,
    Join,
    Reconnect(usize, crate::local_coop::Device),
    QuickLoad,
    ContinueCampaign,
    StartCurrent,
    NewGame,
    Open(Page),
    ShowHighScores,
    ReturnFromHighScores,
    Launch,
    Apply,
    SelectGraphics(GraphicsStyle),
    Revert,
    Defaults,
    Quit,
    CancelLoad,
    ReportIssue,
    RestoreIssue(String),
}

pub(crate) fn install(
    app: &mut App,
    store: SettingsStore,
    settings: Settings,
    entry_store: EntryStore,
    game_root: PathBuf,
    mods: Vec<PathBuf>,
    stage: String,
    navigation: Navigation,
    status: String,
) {
    let entries = entry_store.entries();
    let recording = app.world().get_resource::<Telemetry>().is_some_and(Telemetry::records);
    let status = if status.is_empty() { status } else {
        ui_error(recording, status, "Settings could not be read. Review the defaults and save your settings again.")
    };
    // A shared offscreen machine must never collect frame timings. The
    // menu still needs the empty store for its optional FPS readout.
    if app.is_plugin_added::<bevy::winit::WinitPlugin>() {
        app.add_plugins(FrameTimeDiagnosticsPlugin::default());
    } else {
        app.init_resource::<DiagnosticsStore>();
    }
    app.insert_resource(navigation)
        .insert_resource(settings.impact)
        .insert_resource(MenuState {
            draft: settings.clone(),
            lobby: coop_lobby::Lobby::with_entries(entry_store.local_coop().entries()),
            binding: None,
            binding_consumed: false,
            settings,
            capture: true,
            wait_for_release: false,
            page: Page::Home,
            tab: Tab::Gameplay,
            status,
            focus_first: true,
            closing: false,
            last_phase: GamePhase::Title,
            selected_stage: stage,
            use_entry: true,
            draft_player: None,
            entries,
            store,
            game_root,
            mods,
            validation: None,
        })
        .insert_resource(EguiGlobalSettings {
            auto_create_primary_context: false,
            ..default()
        })
        .add_plugins(EguiPlugin::default())
        .add_message::<Action>()
        .add_systems(PostStartup, attach_context)
        .add_systems(bevy::app::RunFixedMainLoop, protect_checkpoint_hud
            .in_set(bevy::app::RunFixedMainLoopSystems::AfterFixedMainLoop))
        .add_systems(
            PreUpdate,
            (menu_keys, gamepad_navigation)
                .chain()
                .after(InputSystems)
                .after(EguiPreUpdateSet::ProcessInput)
                .before(EguiPreUpdateSet::BeginPass),
        )
        .add_systems(EguiPrimaryContextPass, (draw, apply_actions).chain())
        .add_systems(Update, (poll_validation, sync_cheat_preference));
    apply_settings(app.world_mut());
}
// The gameplay HUD reads QuickSave directly in Update, after hotkeys,
// checkpoint phase changes and fixed simulation have run.
fn protect_checkpoint_hud(
    telemetry: Option<Res<Telemetry>>,
    checkpoint: Option<ResMut<crate::game::save_state::QuickSave>>,
) {
    let Some(mut checkpoint) = checkpoint else { return };
    if !checkpoint.is_changed() { return; }
    let recording = telemetry.as_ref().is_some_and(|t| t.records());
    let shown = checkpoint_status(recording, &checkpoint.status);
    if shown != checkpoint.status {
        let safe = shown.to_owned();
        checkpoint.status = safe;
    }
}



fn attach_context(
    mut commands: Commands,
    cameras: Query<Entity, With<crate::presentation::FollowCamera>>,
) {
    for e in &cameras {
        commands.entity(e).insert(PrimaryEguiContext);
    }
}
pub(crate) fn pauses_simulation(menu: Option<Res<MenuState>>) -> bool {
    menu.is_some_and(|m| m.capture)
}
fn menu_keys(
    telemetry: Option<Res<Telemetry>>,
    keys: Res<ButtonInput<KeyCode>>,
    finale: Option<Res<crate::finale_host::FinaleHost>>,
    campaign: Option<Res<crate::campaign_scene_host::CampaignSceneHost>>,
    pads: Query<&Gamepad>,
    assignments: Option<Res<crate::game::InputAssignments>>,
    phase: Res<State<GamePhase>>,
    mut next: ResMut<NextState<GamePhase>>,
    mut menu: ResMut<MenuState>,
    mut actions: MessageWriter<Action>,
) {
    menu.binding_consumed = false;
    if let Some(host) = campaign {
        menu.capture = host.error.is_some();
        menu.last_phase = *phase.get();
        if let Some(error) = &host.error {
            menu.status = ui_error(telemetry.as_ref().is_some_and(|t| t.records()),
                format!("Scene stopped: {error}"), "Scene stopped. Check the original game files and retry without mods.");
        }
        return;
    }
    if finale.is_some() { menu.capture=false; menu.last_phase=*phase.get(); return; }
    if *phase.get() != menu.last_phase {
        let opening_pause = menu.capture
            && *phase.get() == GamePhase::Paused
            && menu.last_phase == GamePhase::Playing;
        menu.last_phase = *phase.get();
        menu.binding = None;
        menu.closing = false;
        menu.capture = *phase.get() != GamePhase::Playing;
        if !opening_pause {
            menu.page = Page::Home;
        }
        menu.focus_first = true;
    }
    if *phase.get() == GamePhase::Playing && coop_lobby::disconnected(assignments.as_deref(), &pads) {
        next.set(GamePhase::Paused);
        menu.return_home();
        return;
    }
    if let Some(capture) = menu.binding {
        menu.binding_consumed = true;
        capture.read(&mut menu, &keys, &pads);
        return;
    }
    if menu.wait_for_release
        && ![KeyCode::Enter, KeyCode::Space, KeyCode::Escape]
            .iter()
            .any(|k| keys.pressed(*k))
        && !pads.iter().any(|p| {
            [
                GamepadButton::South,
                GamepadButton::East,
                GamepadButton::Start,
            ]
            .iter()
            .any(|b| p.pressed(*b))
        })
    {
        menu.wait_for_release = false;
    }
    if keys.just_pressed(KeyCode::F2) || keys.just_pressed(KeyCode::F10) {
        if *phase.get() == GamePhase::Playing {
            next.set(GamePhase::Paused);
        }
        menu.capture = true;
        menu.closing = false;
        menu.page = if keys.just_pressed(KeyCode::F2) {
            Page::Levels
        } else {
            Page::Settings
        };
        menu.draft = menu.settings.clone();
        menu.focus_first = true;
    }
    let back = keys.just_pressed(KeyCode::Escape)
        || (menu.capture && pads.iter().any(|p| p.just_pressed(GamepadButton::East)));
    let start = pads.iter().any(|p| p.just_pressed(GamepadButton::Start));
    if menu.validation.is_some() {
        if back {
            actions.write(Action::CancelLoad);
        }
        return;
    }
    if (back || start) && *phase.get() == GamePhase::Playing {
        next.set(GamePhase::Paused);
        menu.capture = true;
        menu.closing = false;
        menu.page = Page::Home;
        menu.focus_first = true;
    } else if back || start {
        if menu.page == Page::HighScores {
            actions.write(Action::ReturnFromHighScores);
        } else if menu.page != Page::Home {
            menu.page = Page::Home;
            menu.focus_first = true;
            menu.draft = menu.settings.clone();
        } else if *phase.get() == GamePhase::Paused {
            actions.write(Action::Resume);
        }
    }
    if menu.capture && menu.page == Page::Settings {
        let delta = if pads
            .iter()
            .any(|p| p.just_pressed(GamepadButton::RightTrigger))
        {
            1
        } else if pads
            .iter()
            .any(|p| p.just_pressed(GamepadButton::LeftTrigger))
        {
            -1
        } else {
            0
        };
        if delta != 0 {
            let at = Tab::ALL.iter().position(|t| *t == menu.tab).unwrap() as i32;
            menu.tab = Tab::ALL[(at + delta).rem_euclid(Tab::ALL.len() as i32) as usize];
            menu.focus_first = true;
        }
    }
}
#[derive(Default)]
struct Repeat {
    direction: i32,
    next: f64,
    active: bool,
    armed: bool,
}
fn gamepad_navigation(
    pads: Query<&Gamepad>,
    time: Res<Time<Real>>,
    menu: Res<MenuState>,
    mut inputs: Query<&mut EguiInput, With<PrimaryEguiContext>>,
    mut repeat: Local<Repeat>,
) {
    if menu.binding_consumed || menu.binding.is_some() {
        if let Ok(mut input) = inputs.single_mut() {
            input.0.events.retain(|event| !matches!(event,
                egui::Event::Key { .. } | egui::Event::Text(_)));
        }
        repeat.active = false;
        return;
    }
    if !menu.capture {
        repeat.active = false;
        return;
    }
    if !repeat.active {
        repeat.active = true;
        repeat.armed = false;
    }
    if !repeat.armed {
        repeat.armed = pads.iter().all(|p| p.get(GamepadAxis::LeftStickY).unwrap_or(0.0).abs() < 0.3 && !p.pressed(GamepadButton::DPadUp) && !p.pressed(GamepadButton::DPadDown));
        if !repeat.armed { return; }
    }
    let Ok(mut input) = inputs.single_mut() else {
        return;
    };
    let key = |input: &mut EguiInput, key: egui::Key, shift: bool| {
        for pressed in [true, false] {
            input.0.events.push(egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers { shift, ..default() },
            });
        }
    };
    let mut direction = 0;
    for pad in &pads {
        if pad.just_pressed(GamepadButton::South) {
            key(&mut input, egui::Key::Space, false);
        }
        if pad.just_pressed(GamepadButton::DPadLeft) {
            key(&mut input, egui::Key::ArrowLeft, false);
        }
        if pad.just_pressed(GamepadButton::DPadRight) {
            key(&mut input, egui::Key::ArrowRight, false);
        }
        let y = pad.get(GamepadAxis::LeftStickY).unwrap_or(0.0);
        direction = if pad.pressed(GamepadButton::DPadUp) || y > 0.55 {
            -1
        } else if pad.pressed(GamepadButton::DPadDown) || y < -0.55 {
            1
        } else {
            direction
        };
    }
    {
        let now = time.elapsed_secs_f64();
        if direction != 0 && (direction != repeat.direction || now >= repeat.next) {
            key(&mut input, egui::Key::Tab, direction < 0);
            repeat.next = now
                + if direction != repeat.direction {
                    0.35
                } else {
                    0.11
                };
        }
        repeat.direction = direction;
    }
}
fn draw(
    finale: Option<Res<crate::finale_host::FinaleHost>>,
    mut contexts: EguiContexts,
    mut menu: ResMut<MenuState>,
    phase: Res<State<GamePhase>>,
    lives: Res<crate::player_life::PlayerLives>,
    run: Res<StageRun>,
    stage: Res<StageBlueprint>,
    diagnostics: Res<DiagnosticsStore>,
    mut actions: MessageWriter<Action>,
    mut styled: Local<bool>,
    score_screen:Option<Res<crate::post_game_host::PostGameScreen>>,
    scores: Option<Res<crate::post_game_host::PostGameHost>>,
    reporter:Option<Res<crate::game::issue_reporting::IssueReporter>>,
    loaded_player:Option<Res<crate::player_content::LoadedPlayerContent>>,
    checkpoint:Option<Res<crate::game::save_state::QuickSave>>,
    local: (Query<(Entity,&Gamepad,Option<&Name>)>, Option<Res<crate::game::InputAssignments>>,
        Option<Res<crate::game::save_state::checkpoint_controller::CheckpointController>>,
        Option<Res<crate::telemetry::Telemetry>>),
) -> Result {
    let archive = local.2.as_ref();
    let recording = local.3.as_ref().is_some_and(|session| session.records());
    if *phase.get()!=GamePhase::Playing&&let Some(checkpoint)=&checkpoint&& !checkpoint.status.is_empty(){
        let ctx=contexts.ctx_mut()?;
        egui::Area::new("checkpoint_receipt".into()).anchor(egui::Align2::RIGHT_TOP,egui::vec2(-18.,18.)).show(ctx,|ui|{ui.label(checkpoint_status(recording, &checkpoint.status));});
    }
    if finale.is_some() { return Ok(()) }
    //ReturnToMenu still owns its final opaque clear until host acknowledgement.
    if score_screen.as_ref().is_some_and(|s|s.showing) {
        return Ok(())
    }
    let ctx = contexts.ctx_mut()?;
    if !*styled {
        theme(ctx, menu.settings.ui_scale);
        *styled = true;
    } else {
        ctx.set_zoom_factor(menu.settings.ui_scale);
    }
    if *phase.get() == GamePhase::Playing && !menu.capture {
        if menu.settings.show_performance {
            egui::Area::new("fps".into())
                .anchor(egui::Align2::RIGHT_TOP, [-16.0, 16.0])
                .interactable(false)
                .show(ctx, |ui| {
                    let fps = diagnostics
                        .get(&FrameTimeDiagnosticsPlugin::FPS)
                        .and_then(|v| v.smoothed())
                        .unwrap_or(0.0);
                    ui.label(format!("{fps:.0} FPS"));
                });
        }
        return Ok(());
    }
    if menu.closing {
        return Ok(());
    }
    let home = menu.page == Page::Home && *phase.get() == GamePhase::Title
        && !lives.get(crate::game::PlayerSlot::FIRST).is_dying()
        && menu.validation.is_none();
    let (window, height) = menu_style::panel(ctx, menu.page, home);
    let mut focus = menu.focus_first;
    window.show(ctx,|ui|{
        menu_style::masthead(ui, home, menu.page);
        if menu.validation.is_some(){ui.heading("Loading level…");ui.spinner();ui.label("Checking the level and its saved entry state.");if button(ui,"Cancel",&mut focus).clicked(){actions.write(Action::CancelLoad);}return;}
        if let Some(capture) = menu.binding {
            if capture.prompt(ui) { menu.binding = None; menu.status.clear(); }
            if !menu.status.is_empty() { ui.label(&menu.status); }
            return;
        }
        match menu.page{
            Page::Home=>{
                if !home { ui.add_space(4.0); }
                if *phase.get() == GamePhase::Paused {
                    let disconnected = coop_lobby::recovery(ui,local.1.as_deref(),&local.0,&mut focus,&mut actions);
                    if !disconnected && button(ui,"Resume game",&mut focus).clicked(){actions.write(Action::Resume);}
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Quick save    F5").clicked() { actions.write(Action::QuickSave); }
                        if ui.button("Quick load    F9").clicked() { actions.write(Action::QuickLoad); }
                        if ui.button("Report issue    F8").clicked() { actions.write(Action::ReportIssue); }
                    });
                }
                //The PC post-game host releases its screen only AFTER it
                //returns Lost→Title. Keep the existing same-process retry
                //action reachable at that actual handoff, not only during
                //the Lost phase whose score screen owns all input.
                if matches!(phase.get(),GamePhase::Lost|GamePhase::Cleared)
                    || (*phase.get()==GamePhase::Title && lives.get(crate::game::PlayerSlot::FIRST).is_dying()) {
                    ui.heading(if *phase.get()==GamePhase::Cleared{"Stage complete"}else{"Game over"});
                    if *phase.get()==GamePhase::Cleared && button(ui,"Continue campaign",&mut focus).clicked(){actions.write(Action::ContinueCampaign);}
                    if button(ui,"Retry this level",&mut focus).clicked(){actions.write(Action::StartCurrent);}
                }
                if button(ui,"New game",&mut focus).clicked(){actions.write(Action::NewGame);}
                entry::choice(ui,&mut menu,loaded_player.as_ref().map(|p|p.player()));
                if button(ui,"Local co-op",&mut focus).clicked(){actions.write(Action::Open(Page::Local));}
                if button(ui,"Select level",&mut focus).clicked(){actions.write(Action::Open(Page::Levels));}
                if button(ui,"Settings",&mut focus).clicked(){actions.write(Action::Open(Page::Settings));}
                if button(ui,"Quit to desktop",&mut focus).clicked(){actions.write(Action::Quit);}
                if home || *phase.get() == GamePhase::Paused {
                    ui.add_space(6.);
                    if let Some(style) = menu_style::graphics_choice(ui, menu.settings.graphics_style()) {
                        actions.write(Action::SelectGraphics(style));
                    }
                }
                if !home { ui.add_space(8.); ui.label(stage.stage_id.menu_title()); }
            }
            Page::Local => coop_lobby::draw(ui,&mut menu.lobby,&local.0,&mut focus,&mut actions),
            Page::Levels=>{
                ui.heading("Select level");ui.label("Choose a fresh start or return with your saved health, lives and score.");
                ui.columns(2, |columns| {
                    egui::ScrollArea::vertical().id_salt("level_list")
                        .max_height((height - 178.).max(80.)).show(&mut columns[0], |ui| {
                            for level in campaign_stages() {
                                let id=level.as_str();let enabled=crate::native_stage_admitted(&level);
                                let mut label = level.menu_title();
                                if !enabled { label.push_str(" · unavailable"); }
                                else if menu.entries.contains_key(id) { label.push_str(" · saved"); }
                                let response=ui.add_enabled(enabled,egui::Button::new(label).selected(menu.selected_stage==id).min_size(egui::vec2(ui.available_width(),32.0)));
                                if focus&&enabled{response.request_focus();focus=false;}
                                if response.gained_focus() { response.scroll_to_me(None); }
                                if response.clicked(){menu.selected_stage=id.into();menu.use_entry=menu.entries.contains_key(id);menu.draft_player=None;}
                            }
                        });
                    let ui=&mut columns[1];
                    if let Ok(selected) = StageId::parse(&menu.selected_stage) {
                        ui.heading(selected.menu_title());
                    }
                    let entry=menu.entries.get(&menu.selected_stage).cloned();
                    if let Some(entry)=entry {
                        ui.radio_value(&mut menu.use_entry,true,"Recorded campaign entry");
                        ui.label(format!("HP {} · Lives {}\nScore {} · Route {}",entry.state.health,entry.state.lives,entry.state.score,entry.state.route));
                        ui.radio_value(&mut menu.use_entry,false,"Fresh start");
                    } else {
                        menu.use_entry=false;ui.label("Fresh start");
                        ui.label("Default health and lives, without campaign history.");
                    }
                    if menu.use_entry {
                        if let Some(entry)=menu.entries.get(&menu.selected_stage) {
                            let name=entry.state.player_character().map(|p|format!("{p:?}")).unwrap_or_else(|_|"Invalid recorded fighter".into());
                            ui.label(format!("Recorded fighter: {name}"));
                        }
                    } else {
                        entry::choice(ui,&mut menu,loaded_player.as_ref().map(|p|p.player()));
                    }
                    ui.add_space(12.0);ui.small("You start each area unarmed.");
                    ui.add_space(12.0);
                    let load = ui.button("Load selected level");
                    if load.gained_focus() { load.scroll_to_me(None); }
                    if load.clicked() { actions.write(Action::Launch); }
                });
                ui.separator();if ui.button("Back").clicked(){actions.write(Action::Open(Page::Home));}
            }
            Page::HighScores => {
                ui.heading("High scores");
                if let Some(host) = &scores {
                    egui::Grid::new("high_score_standings").striped(true).show(ui, |ui| {
                        ui.strong("Name");
                        ui.strong("Score");
                        ui.end_row();
                        for row in host.standings().rows() {
                            let name = row.name.split(|byte| *byte == 0).next().unwrap_or_default();
                            ui.label(String::from_utf8_lossy(name));
                            let marker = if row.marker & 1 != 0 { "?" } else { "" };
                            ui.monospace(format!("{}{marker}", row.score));
                            ui.end_row();
                        }
                    });
                } else {
                    ui.label("High scores are unavailable in this session.");
                }
                if button(ui, "Back", &mut focus).clicked() {
                    actions.write(Action::ReturnFromHighScores);
                }
            }
            Page::Settings=>{
                ui.horizontal_wrapped(|ui| {
                    for tab in Tab::ALL {
                        let selected = menu.tab == tab;
                        let response = ui.selectable_label(selected, tab.name());
                        if focus && selected {
                            response.request_focus();
                            focus = false;
                        }
                        if response.clicked() { menu.tab = tab; }
                    }
                });
                ui.separator();
                let tab=menu.tab;
                let mut request = None;
                // Keep the action row outside the content viewport. The height
                // includes the frame margins, the heading and the tab strip.
                let reserve = if tab == Tab::Developer && recording { 314. } else { 180. };
                let narrow_grid = matches!(tab, Tab::Controls | Tab::Moves)
                    && ui.available_width() < 570.;
                egui::ScrollArea::new([narrow_grid, true]).id_salt(("settings_scroll",tab.name()))
                    .auto_shrink([false, false])
                    .max_height((height - reserve).max(80.)).show(ui,|ui|{
                    if narrow_grid { ui.set_min_width(570.); }
                    settings_panel(ui,&mut menu.draft,tab,recording);
                    if tab == Tab::Controls { request = control_editor::draw(ui, &menu.draft.bindings, menu.draft.responsive_controls, menu.draft.separate_interact); }
                });
                if request.is_some() { menu.binding = request; menu.status.clear(); }
                if menu.tab==Tab::Developer {
                    if ui.button("Report an issue").clicked(){actions.write(Action::ReportIssue);}
                    if let Some(reporter)=&reporter {ui.label(&reporter.status);}
                }
                if menu.tab == Tab::Developer && recording {
                    ui.separator();
                    ui.label("Restore a reported issue");
                    if let Some(archive)=&archive {
                        let reports=archive.issue_checkpoints();
                        if reports.is_empty(){ui.small("No stored issue checkpoints available.");}
                        egui::ScrollArea::vertical().id_salt("issue_checkpoint_archive").max_height(120.).show(ui,|ui|{
                            for report in reports {
                                ui.horizontal(|ui|{
                                    if ui.add_enabled(archive.can_restore_issues(),egui::Button::new("Restore")).clicked(){actions.write(Action::RestoreIssue(report.id.clone()));}
                                    ui.label(format!("Level {} · tick {}",report.stage,report.tick));
                                    ui.small(&report.id);
                                });
                            }
                        });
                        if !archive.can_restore_issues(){ui.small("Checkpoint storage is busy or unavailable. Restore waits for it to finish.");}
                    }else{ui.small("Checkpoint storage is unavailable in this session.");}
                }
                ui.separator();ui.horizontal_wrapped(|ui|{
                    if ui.add_enabled(menu.draft!=menu.settings,egui::Button::new("Apply")).clicked(){actions.write(Action::Apply);}
                    if ui.button("Revert").clicked(){actions.write(Action::Revert);}
                    if ui.button("Restore defaults").clicked(){actions.write(Action::Defaults);}
                    if ui.button("High scores").clicked(){actions.write(Action::ShowHighScores);}
                    if ui.button("Back").clicked(){actions.write(Action::Open(Page::Home));}
                    if menu.draft!=menu.settings{ui.small("Unsaved changes");}
                    if !menu.status.is_empty(){ui.label(&menu.status);}
                });
            }
        }
        if menu.page != Page::Settings && !menu.status.is_empty(){ui.add_space(8.0);ui.label(&menu.status);}
        menu_style::help(ui, menu.page);
    });
    menu.focus_first = false;
    Ok(())
}
fn settings_panel(ui: &mut egui::Ui, s: &mut Settings, tab: Tab, recording: bool) {
    match tab {
        Tab::Gameplay => gameplay_settings::draw(ui, s),
        Tab::Controls => {
            ui.horizontal_wrapped(|ui| {
                ui.heading("Keyboard & controller");
                ui.add_space(12.);
                ui.add(egui::Slider::new(&mut s.gamepad_dead_zone, 0.05..=0.45)
                    .text("Left-stick dead zone"));
            });
        }
        Tab::Moves => control_editor::moves(ui, &s.bindings, s.responsive_controls, s.separate_interact),
        Tab::Graphics => graphics_settings::draw(ui, s),
        Tab::Audio => {
            ui.heading("Audio");
            ui.checkbox(&mut s.mute, "Mute");
            ui.add(egui::Slider::new(&mut s.master_volume, 0.0..=1.0).text("Master volume"));
        }
        Tab::Interface => {
            ui.heading("Interface");
            ui.add(
                egui::Slider::new(&mut s.ui_scale, 0.75..=1.75)
                    .text("Menu scale")
                    .suffix("×"),
            );
            ui.checkbox(&mut s.show_performance, "Show frame rate during gameplay");
            ui.separator();
            ui.heading("Impact effects");
            ui.add(egui::Slider::new(&mut s.impact.shake_percent, 0..=100).text("Camera shake on impact").suffix("%"));
            ui.add(egui::Slider::new(&mut s.impact.hit_flash_percent, 0..=100).text("Hit flashes").suffix("%"));
            ui.small("0% turns the effect off. Explosions and stage lighting are separate.");
            menu_style::credits(ui);
        }
        Tab::Developer => {
            ui.heading("Cheats & playtesting");
            ui.checkbox(&mut s.playtest_overlay, "Show playtest overlay")
                .on_hover_text("Show wave and enemy counts and the issue report shortcut during play.");
            ui.checkbox(&mut s.god_mode, "God mode — prevent health loss");
            if recording {
                ui.label("Recording is on. Game inputs, events and timing are saved locally.");
                ui.label("F8 saves a screenshot, diagnostic logs and a report. It also requests a checkpoint.");
            } else {
                ui.label("Input recording is off. F8 saves a screenshot and a short report on this PC.");
            }
            ui.label("Check the files before sharing. Nothing is sent automatically.");
            ui.label("F5 quick saves to disk. F9 quick loads. Saves survive quitting.");
        }
    }
}
fn apply_actions(world: &mut World) {
    let actions: Vec<_> = world.resource_mut::<Messages<Action>>().drain().collect();
    let recording = world.get_resource::<Telemetry>().is_some_and(Telemetry::records);
    for action in actions {
        let tick = world.resource::<StageRun>().ticks;
        world
            .resource_mut::<crate::telemetry::Telemetry>()
            .record_event(tick, "menu_action", &format!("{action:?}"));
        match action {
            Action::Open(page) => {
                let mut menu = world.resource_mut::<MenuState>();
                menu.page = page;
                menu.draft = menu.settings.clone();
                menu.focus_first = true;
            }
            Action::ShowHighScores => {
                if world.get_resource::<crate::post_game_host::PostGameScreen>()
                    .is_some_and(|screen| screen.showing)
                {
                    continue;
                }
                let mut menu = world.resource_mut::<MenuState>();
                if menu.page == Page::Settings {
                    menu.page = Page::HighScores;
                    menu.focus_first = true;
                    menu.status.clear();
                }
            }
            Action::ReturnFromHighScores => {
                let mut menu = world.resource_mut::<MenuState>();
                if menu.page == Page::HighScores {
                    menu.page = Page::Settings;
                    menu.focus_first = true;
                }
            }
            Action::StartCurrent => {
                if let Err(error) = entry::retry(world) {
                    world.resource_mut::<MenuState>().status = ui_error(recording, error, LOAD_HELP);
                }
            }
            Action::ContinueCampaign => {
                //Checkpoint restore deliberately retains Cleared for inspection.
                //Only an explicit user action resumes the existing source handoff.
                if *world.resource::<State<GamePhase>>().get() == GamePhase::Cleared
                    && crate::stage_entry::pending_target_stage(world).is_none()
                    && !crate::finale_host::active(world)
                    && !crate::campaign_scene_host::active(world)
                {
                    crate::campaign_transition::request(world);
                }
            }
            Action::Join => {
                let lobby = world.resource::<MenuState>().lobby.clone();
                match lobby.start(world) {
                    Ok(()) => entry::close_after_accepted(world),
                    Err(error) => world.resource_mut::<MenuState>().status = ui_error(recording, error,
                        "Could not start co-op. Check both controllers and the level files."),
                }
            }
            Action::Reconnect(seat,device) => {
                let result = coop_lobby::reconnect(world,seat,device);
                world.resource_mut::<MenuState>().status = result.err().map(|e| ui_error(recording, e, "Reconnect the controller and select it again.")).unwrap_or_default();
            }
            Action::QuickSave | Action::QuickLoad => {
                use crate::game::save_state::checkpoint_controller;
                let result = match action {
                    Action::QuickSave => checkpoint_controller::request_quick_save(world).map(|_| ()),
                    _ => checkpoint_controller::request_quick_load(world).map(|_| ()),
                };
                world.resource_mut::<MenuState>().status = result.err().map(|e| ui_error(recording, e,
                    if matches!(action, Action::QuickSave) { SAVE_HELP } else { RESTORE_HELP })).unwrap_or_default();
            }
            Action::Resume => {
                if world.get_resource::<crate::game::InputAssignments>().and_then(crate::game::InputAssignments::devices)
                    .is_some_and(|devices| devices.iter().any(|device| !device.available(world))) {
                    world.resource_mut::<MenuState>().status = "Reconnect both players before resuming".into();
                    continue;
                }
                if crate::finale_host::active(world)||crate::campaign_scene_host::active(world) { continue; }
                world
                    .resource_mut::<NextState<GamePhase>>()
                    .set(GamePhase::Playing);
                let mut menu = world.resource_mut::<MenuState>();
                menu.capture = false;
                menu.wait_for_release = true;
                menu.closing = true;
            }
            Action::Apply | Action::SelectGraphics(_) => {
                let menu = world.resource::<MenuState>();
                let quick = matches!(action, Action::SelectGraphics(_));
                let next = if let Action::SelectGraphics(style) = action {
                    // Esc may leave an abandoned draft. Only change the active
                    // look, never apply unrelated changes from Settings here.
                    let mut next = menu.settings.clone();
                    next.select_graphics(style);
                    next
                } else {
                    menu.draft.clone()
                };
                match menu.store.save(&next) {
                    Ok(()) => {
                        let snapshot = serde_json::to_string(&next).unwrap_or_default();
                        {
                            let mut menu = world.resource_mut::<MenuState>();
                            menu.settings = next.clone();
                            menu.draft = next;
                            menu.status = if quick { String::new() } else { "Settings saved".into() };
                        }
                        if quick {
                            apply_graphics(world);
                        } else {
                            apply_settings(world);
                        }
                        world.resource_mut::<Telemetry>().record_event(tick, "settings_applied", &snapshot);
                    }
                    Err(e) => {
                        world.resource_mut::<MenuState>().status =
                            ui_error(recording, format!("Settings could not be saved: {e}"), SAVE_HELP)
                    }
                }
            }
            Action::Revert => {
                let mut m = world.resource_mut::<MenuState>();
                m.draft = m.settings.clone();
            }
            Action::Defaults => world.resource_mut::<MenuState>().draft = Settings::default(),
            Action::Launch | Action::NewGame => {
                let (target,recorded)={
                    let menu=world.resource::<MenuState>();
                    let target=if matches!(action,Action::NewGame) {
                        StageId::parse("11")
                    } else {StageId::parse(&menu.selected_stage)};
                    let recorded=if matches!(action,Action::Launch) && menu.use_entry {
                        target.as_ref().ok().and_then(|target|menu.entries.get(target.as_str()).map(|entry|entry.state))
                    } else {None};
                    (target,recorded)
                };
                let result=target.and_then(|target| {
                    if !crate::native_stage_admitted(&target) {
                        return Err(format!("Stage {} is unavailable",target.as_str()));
                    }
                    let entry=match recorded {
                        Some(state)=>Ok(crate::stage_entry::StageEntry::Recorded{state}),
                        None=>entry::fresh_player(world).map(|player|crate::stage_entry::StageEntry::Fresh{player}),
                    }?;
                    if matches!(action,Action::NewGame){
                        crate::campaign_scene_host::request_new_campaign(world,entry.player()?)?;
                        entry::close_after_accepted(world);Ok(())
                    }else{entry::accept_target(world,target,entry)}
                });
                if let Err(error) = result {
                    world.resource_mut::<MenuState>().status = ui_error(recording, error, LOAD_HELP);
                }
            }
            Action::CancelLoad => {
                if let Some(v) = &world.resource::<MenuState>().validation {
                    v.cancel.store(true, Ordering::Relaxed);
                }
            }
            Action::ReportIssue => {
                use crate::game::issue_reporting::{request_report, ReportRequestSource, ReportRequestOutcome};
                let outcome=request_report(world,ReportRequestSource::Menu);
                world.resource_mut::<MenuState>().status=match outcome {
                    ReportRequestOutcome::Queued|ReportRequestOutcome::AlreadyQueued|ReportRequestOutcome::CaptureInProgress=>"",
                    ReportRequestOutcome::Unavailable=>"Issue reporting is unavailable in this session",
                }.into();
            }
            Action::RestoreIssue(id) => {
                let result=crate::game::save_state::request_issue_restore(world,&id);
                world.resource_mut::<MenuState>().status=match result {
                    Ok(_)=>"Reading issue checkpoint…".into(),
                    Err(error)=>ui_error(recording, error, RESTORE_HELP),
                };
            }
            Action::Quit => {crate::game::save_state::request_quit(world);}
        }
    }
}
fn poll_validation(
    mut menu: ResMut<MenuState>,
    nav: Res<Navigation>,
    mut commands: Commands,
    run: Res<StageRun>,
    mut telemetry: ResMut<crate::telemetry::Telemetry>,
) {
    if !menu
        .validation
        .as_ref()
        .is_some_and(|v| v.handle.as_ref().is_some_and(|h| h.is_finished()))
    {
        return;
    }
    let mut pending = menu.validation.take().unwrap();
    let result = pending
        .handle
        .take()
        .unwrap()
        .join()
        .unwrap_or_else(|_| Err("Level loader stopped unexpectedly".into()));
    match result {
        Ok(request) => {
            telemetry.record_event(
                run.ticks,
                "menu_level_selected",
                &format!(
                    "stage={} recorded_entry={}",
                    request.stage.as_str(),
                    request.state.is_some()
                ),
            );
            *nav.0.lock().unwrap() = Some(request);
            commands.queue(crate::game::save_state::request_quit);
        }
        Err(error) => {
            telemetry.record_event(run.ticks, "menu_level_load_failed", &error);
            menu.status = ui_error(telemetry.records(), error, LOAD_HELP);
        }
    }
}
fn sync_cheat_preference(
    telemetry: Option<Res<Telemetry>>,
    dev: Res<DevStart>,
    damage: Option<Res<crate::damage::DamageRules>>,
    mut menu: ResMut<MenuState>,
) {
    let god_changed = dev.is_changed() && menu.settings.god_mode != dev.god_mode;
    let difficulty = damage.as_ref().map(|rules| rules.difficulty());
    let difficulty_changed = difficulty.is_some_and(|value| value != menu.settings.difficulty);
    if god_changed || difficulty_changed {
        menu.settings.god_mode = dev.god_mode;
        if let Some(value) = difficulty {
            menu.settings.difficulty = value;
        }
        if let Err(e) = menu.store.save(&menu.settings) {
            menu.status = ui_error(telemetry.as_ref().is_some_and(|t| t.records()), e, SAVE_HELP);
        }
    }
}
fn apply_graphics(world: &mut World) {
    use crate::remaster_rendering::RemasterRenderingSettings;
    let next = RemasterRenderingSettings::from_preferences(&world.resource::<MenuState>().settings);
    if let Some(mut render) = world.get_resource_mut::<RemasterRenderingSettings>() {
        render.set_if_neq(next);
    }
}

fn apply_settings(world: &mut World) {
    let settings = world.resource::<MenuState>().settings.clone();
    world.insert_resource(settings.impact);
    if let Some(mut damage) = world.get_resource_mut::<crate::damage::DamageRules>() {
        damage.set_difficulty(settings.difficulty);
    }
    if let Some(mut controls) =
        world.get_resource_mut::<crate::modern_controls::ModernControlsSettings>()
    {
        *controls = crate::modern_controls::ModernControlsSettings::from(&settings);
    }
    apply_graphics(world);
    if let Some(mut dev) = world.get_resource_mut::<DevStart>() {
        dev.god_mode = settings.god_mode;
    }
    world.insert_resource(crate::game_audio::MasterAudioGain(if settings.mute {
        0.0
    } else {
        settings.master_volume
    }));
    crate::character_visual::character_smoothing::configure(world, settings.animation_blend_ms);
    let mut windows = world.query_filtered::<&mut Window, With<bevy::window::PrimaryWindow>>();
    for mut window in windows.iter_mut(world) {
        window.mode = if settings.fullscreen {
            bevy::window::WindowMode::BorderlessFullscreen(bevy::window::MonitorSelection::Current)
        } else {
            bevy::window::WindowMode::Windowed
        };
        window.present_mode = if settings.vsync {
            bevy::window::PresentMode::AutoVsync
        } else {
            bevy::window::PresentMode::AutoNoVsync
        };
    }
}

pub(crate) fn diagnostic(world: &World) -> serde_json::Value {
    world.get_resource::<MenuState>().map_or(serde_json::Value::Null, |m| serde_json::json!({
        "page":format!("{:?}",m.page),"tab":m.tab.name(),"captures_input":m.capture,
        "selected_stage":m.selected_stage,"recorded_entry_selected":m.use_entry,
        "draft_player":m.draft_player.map(|player|serde_json::json!({"source_kind":player.index(),"name":format!("{player:?}")})),
        "loaded_player":world.get_resource::<crate::player_content::LoadedPlayerContent>().map(|content|serde_json::json!({"source_kind":content.player().index(),"name":format!("{:?}",content.player())})),
        "validating_stage":m.validation.is_some(),"settings":m.settings,"status":m.status,
        "committed_settings":m.settings,"draft_settings":m.draft,"has_unsaved_changes":m.draft!=m.settings,
        "focus_first_pending":m.focus_first,"closing":m.closing,"wait_for_release":m.wait_for_release,
        "last_observed_phase":format!("{:?}",m.last_phase),"loaded_anisotropy":m.settings.modern_raster && m.settings.anisotropic_filtering
    }))
}







#[path="modern_menu_entry.rs"]
mod entry;


///Campaign completion feedback updates the existing menu cache, never a second store.
pub(crate) fn campaign_feedback(world:&mut World,status:String,entry:Option<LevelEntry>){
    let recording = world.get_resource::<Telemetry>().is_some_and(Telemetry::records);
    if let Some(mut menu)=world.get_resource_mut::<MenuState>() {
        menu.status=campaign_status(recording, status);
        if let Some(entry) = entry {
            if entry.state.cooperative.is_some() { menu.lobby.entries.insert(entry.stage.clone(), entry); }
            else { menu.entries.insert(entry.stage.clone(), entry); }
        }
    }
}



