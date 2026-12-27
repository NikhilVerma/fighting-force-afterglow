//! Player-triggered reports. Input recording belongs only to this game window;
//! reports preserve evidence without exiting the game or overwriting F5 saves.
use crate::game::{PlayerIntents, PlayerSlot};
use super::{save_state, StageRun};
use super::save_state::checkpoint_controller::{
    capture_point, capture_receipt, timestamp_ms, CapturePoint, CaptureReceipt, CaptureRequestId,
    CheckpointControllerSet,
};
use crate::{recording::{report_text, save_screenshot, ReportSummary}, telemetry::Telemetry};
use bevy::{
    diagnostic::FrameCount,
    input::{keyboard::KeyboardInput, InputSystems},
    prelude::*,
    render::view::screenshot::{Screenshot, ScreenshotCaptured},
};
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    fs::{self, File},
    io::{BufWriter, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    time::Instant,
};

#[derive(Resource)]
pub struct IssueReporter {
    pub status: String,
    journal: Option<BufWriter<File>>,
    input_path: Option<PathBuf>,
    started: Instant,
    control_sequence: u64,
    report_sequence: u64,
    frame_ms: VecDeque<f64>,
    last_context: Instant,
    focus: Option<bool>,
    pending: Option<PendingReport>,
    requested: Option<ReportRequest>,
    checkpoint_receipts: Vec<ReportCheckpoint>,
    ui_focus: Value,
}
struct PendingReport {
    dir: PathBuf,
    started: Instant,
    was_paused: bool,
    /// Without traces the report is just text and a screenshot.
    concise: bool,
    request: CapturePoint,
    screenshot_request: CapturePoint,
}
struct ReportRequest {
    source: ReportRequestSource,
    point: CapturePoint,
}
struct ReportCheckpoint {
    path: PathBuf,
    id: CaptureRequestId,
    published: Option<CaptureReceipt>,
    // The controller's bounded history may evict a terminal result before a report path recovers.
    undelivered_terminal: Option<CaptureReceipt>,
}
const REPORT_HINT: &str = "F8 / Ctrl+B: report issue";
const REPORT_SAVED: &str = "Report saved in the game's Logs folder. Check its files before you share them.";
const REPORT_WITHOUT_SCREENSHOT: &str = "Report saved without a screenshot in the game's Logs folder. Check its files before you share them.";
impl Default for IssueReporter {
    fn default() -> Self {
        Self {
            status: REPORT_HINT.into(),
            journal: None,
            input_path: None,
            started: Instant::now(),
            control_sequence: 0,
            report_sequence: 0,
            frame_ms: VecDeque::new(),
            last_context: Instant::now(),
            focus: None,
            pending: None,
            requested: None,
            checkpoint_receipts: Vec::new(),
            ui_focus: Value::Null,
        }
    }
}
impl IssueReporter {
    fn write(&mut self, event: Value) {
        if let Some(writer) = self.journal.as_mut() {
            if let Err(error) = writeln!(writer, "{event}").and_then(|_| writer.flush()) {
                self.status = format!("Input recording failed: {error}");
            }
        }
    }
    fn open_journal(&mut self, path: &Path) -> Result<(), String> {
        if self.journal.is_some() {
            return Ok(());
        }
        let path = path.with_extension("inputs.jsonl");
        let file = File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        self.input_path = Some(path);
        self.journal = Some(BufWriter::new(file));
        self.write(json!({"event":"session","schema":1,"argv":std::env::args().collect::<Vec<_>>(),
            "build":option_env!("FF_BUILD_REVISION").unwrap_or("development"),
            "privacy":"physical keys received by the focused game window; no system-wide keys or text"}));
        Ok(())
    }
}
///A bounded request, not a synthetic key or an unbounded message journal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all="snake_case")]
pub enum ReportRequestSource { Keyboard, Menu, Gamepad, Verification }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportRequestOutcome { Queued, AlreadyQueued, CaptureInProgress, Unavailable }
///UI callers may enqueue one capture; the reporting system owns I/O/screenshot.
pub fn request_report(world:&mut World,source:ReportRequestSource)->ReportRequestOutcome {
    let Some(reporter)=world.get_resource::<IssueReporter>()else{return ReportRequestOutcome::Unavailable};
    if reporter.pending.is_some(){return ReportRequestOutcome::CaptureInProgress}
    if reporter.requested.is_some(){return ReportRequestOutcome::AlreadyQueued}
    let point = capture_point(world);
    world.resource_mut::<IssueReporter>().requested=Some(ReportRequest { source, point });
    ReportRequestOutcome::Queued
}
fn take_request(world:&mut World)->Option<ReportRequest>{
    let mut reporter=world.resource_mut::<IssueReporter>();
    if reporter.pending.is_some(){return None}reporter.requested.take()
}
///Presentation-only observation; no text, clipboard, device names or OS input.
fn sample_ui_focus(world:&mut World){
    let frame=world.get_resource::<FrameCount>().map(|frame|frame.0);
    let mut query=world.query_filtered::<&mut bevy_egui::EguiContext,With<bevy_egui::PrimaryEguiContext>>();
    let focus=query.iter_mut(world).take(2).map(|mut context|{
        //The dependency disables immutable_ctx. Clone its shared handle without
        //marking the component changed; this observes, never edits Egui state.
        let ctx=context.bypass_change_detection().get_mut().clone();
        json!({"focused_widget":ctx.memory(|memory|memory.focused().map(|id|format!("{:016x}",id.value()))),
            "wants_keyboard_input":ctx.egui_wants_keyboard_input(),"wants_pointer_input":ctx.egui_wants_pointer_input(),
            "pointer_over_ui":ctx.is_pointer_over_egui()})
    }).collect::<Vec<_>>();
    world.resource_mut::<IssueReporter>().ui_focus=json!({"sample_frame":frame,"phase":"Update before report capture","primary_contexts":focus});
}
pub(super) fn input_context(world:&World)->Value {
    let mut pads=Vec::new();let mut count=0usize;
    for entity in world.iter_entities(){if let Some(pad)=entity.get::<Gamepad>(){
        count+=1;if pads.len()==8{continue}
        let buttons=pad.get_pressed().take(32).map(|button|format!("{button:?}")).collect::<Vec<_>>();
        let just=pad.get_just_pressed().take(32).map(|button|format!("{button:?}")).collect::<Vec<_>>();
        pads.push(json!({"session_entity":entity.id().to_bits(),"pressed_buttons":buttons,"just_pressed_buttons":just,
            "left_stick":[pad.get(GamepadAxis::LeftStickX).unwrap_or(0.),pad.get(GamepadAxis::LeftStickY).unwrap_or(0.)]}));
    }}
    let primary=world.iter_entities().find(|entity|entity.contains::<bevy::window::PrimaryWindow>()).and_then(|entity|entity.get::<Window>());
    json!({"scope":"Instantaneous in-game input only; no typed text, device names, clipboard or OS enumeration",
        "window":primary.map(|window|json!({"focused":window.focused,"cursor_inside":window.cursor_position().is_some()})),
        "mouse_buttons":world.get_resource::<ButtonInput<MouseButton>>().map(|buttons|buttons.get_pressed().map(|button|format!("{button:?}")).take(8).collect::<Vec<_>>()),
        "gamepad_count":count,"gamepads":pads,"gamepads_truncated":count>8,
        "egui":world.get_resource::<IssueReporter>().map(|reporter|&reporter.ui_focus),
        "navigation_mapping":"up/down or stick Y: focus; dpad left/right: adjust; South: activate; East: back; shoulders: tabs",
        "navigation_repeat":"one shared Repeat Local; internal repeat deadline not serialized"})
}
pub struct IssueReportingPlugin;
impl Plugin for IssueReportingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<IssueReporter>()
            .add_systems(Startup, setup_status)
            .add_systems(PreUpdate, record_keys.after(InputSystems))
            .add_systems(PostUpdate, publish_checkpoint_receipts.after(CheckpointControllerSet::Poll))
            .add_systems(Update, (handle_reports, update_status).chain().after(crate::post_game_host::PostGameHostSet::Advance));
    }
}
#[derive(Component)]
struct ReportStatus;
fn setup_status(mut commands: Commands) {
    commands.spawn((
        ReportStatus,
        Text::default(),
        TextFont {
            font_size: 16.0.into(),
            ..default()
        },
        TextColor(Color::srgb(1.0, 0.9, 0.55)),
        Node {
            position_type: PositionType::Absolute,
            right: px(14),
            top: px(14),
            max_width: percent(50),
            ..default()
        },
    ));
}
fn update_status(
    reporter: Res<IssueReporter>,
    menu: Option<Res<crate::modern_menu::MenuState>>,
    mut text: Query<&mut Text, With<ReportStatus>>,
) {
    // The pause menu always advertises F8. Only the idle shortcut is optional.
    let visible = reporter.status != REPORT_HINT || menu.is_some_and(|m| m.settings.playtest_overlay);
    let status = if visible { reporter.status.as_str() } else { "" };
    for mut text in &mut text {
        if **text != status { **text = status.to_owned(); }
    }
}
fn record_keys(
    stage: Option<Res<crate::content::StageBlueprint>>,
    mut keys: MessageReader<KeyboardInput>,
    windows: Query<&Window>,
    run: Res<StageRun>,
    frame: Res<FrameCount>,
    telemetry: Res<Telemetry>,
    mut reporter: ResMut<IssueReporter>,
) {
    if !telemetry.records() { return; }
    if let Err(e) = reporter.open_journal(telemetry.path()) {
        reporter.status = e;
        return;
    }
    let focused = windows.iter().any(|w| w.focused);
    if reporter.focus != Some(focused) {
        reporter.focus = Some(focused);
        let ms = reporter.started.elapsed().as_millis();
        reporter.write(json!({"event":"focus","stage":stage.as_ref().map(|s|s.stage_id.as_str()),"focused":focused,"tick":run.ticks,"frame":frame.0,"elapsed_ms":ms,
            "clears_held_keys":!focused}));
    }
    for key in keys.read() {
        // Releases are kept even on a focus-loss frame; presses from unfocused
        //windows are excluded. No logical text/characters are ever recorded.
        if !windows.get(key.window).is_ok_and(|w| w.focused) && key.state.is_pressed() {
            continue;
        }
        let ms = reporter.started.elapsed().as_millis();
        reporter.write(json!({"event":"key","stage":stage.as_ref().map(|s|s.stage_id.as_str()),"key":format!("{:?}",key.key_code),"state":format!("{:?}",key.state),
            "repeat":key.repeat,"tick_next":run.ticks+1,"frame":frame.0,"elapsed_ms":ms}));
    }
}
/// Record the exact interpreted controls before the fixed simulation consumes
///them. A monotonic ordinal disambiguates ticks repeated by quick-load.
pub fn record_control_frame(
    stage: Option<Res<crate::content::StageBlueprint>>,
    run: Res<StageRun>,
    intents: Res<PlayerIntents>,
    controls: Option<Res<crate::modern_controls::ModernControlsSettings>>,
    assignments: Option<Res<crate::game::InputAssignments>>,
    mut last_profile: Local<Option<crate::modern_controls::ModernControlsSettings>>,
    telemetry: Option<Res<Telemetry>>,
    mut reporter: ResMut<IssueReporter>,
) {
    if telemetry.is_some_and(|telemetry| !telemetry.records()) { return; }
    reporter.control_sequence += 1;
    let ordinal = reporter.control_sequence;
    let ms = reporter.started.elapsed().as_millis();
    if let Some(profile) = controls.as_deref()
        && (last_profile.as_ref() != Some(profile) || ordinal == 1) {
        reporter.write(json!({"event":"control_profile", "tick":run.ticks+1,"ordinal":ordinal,
            "profile":profile,"attack_steps":profile.attack_steps(),"jump_steps":profile.jump_steps()}));
        *last_profile = Some(*profile);
    }

    let input = |player| {
        let intent = intents.get(player);
        json!({"movement":[intent.movement.x,intent.movement.y],"sprint":intent.sprint,
            "primary_held":intent.primary_held,"camera_distance_held":intent.camera_distance_held,
            "attack":intent.queued_attack.map(|a|format!("{a:?}")),"attack_expires":intent.queued_attack_expires_at,
            "primary_expires":intent.primary_buffer_expires_at,"buttons":intent.action_buffers,
            "jump":intent.queued_jump,"jump_expires":intent.queued_jump_expires_at})
    };
    // Keep P1 flat so existing replay tools can read both generations.
    let mut frame = input(PlayerSlot::FIRST);
    frame["event"] = json!("controls");
    frame["stage"] = json!(stage.as_ref().map(|s|s.stage_id.as_str()));
    frame["ordinal"] = json!(ordinal);
    frame["tick"] = json!(run.ticks+1);
    frame["elapsed_ms"] = json!(ms);
    if assignments.as_ref().is_some_and(|a| a.player_count() == 2) {
        frame["player_2"] = input(PlayerSlot::new(1).unwrap());
    }
    reporter.write(frame);
}
fn write_json(path: &Path, value: &Value) -> Result<(), String> {
    let temporary = path.with_extension("json.tmp");
    fs::write(
        &temporary,
        serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    fs::rename(temporary, path).map_err(|e| e.to_string())
}
fn tail_copy(source:&Path,destination:&Path,limit:u64)->Result<(),String>{
    let mut file=File::open(source).map_err(|e|e.to_string())?;
    let size=file.metadata().map_err(|e|e.to_string())?.len();
    if size<=limit {fs::copy(source,destination).map_err(|e|e.to_string())?;return Ok(());}
    file.seek(SeekFrom::Start(size-limit)).map_err(|e|e.to_string())?;
    let mut bytes=Vec::new();file.read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    let first=bytes.iter().position(|&b|b==b'\n').map_or(bytes.len(),|i|i+1);
    let mut output=File::create(destination).map_err(|e|e.to_string())?;
    if source.extension().is_some_and(|e|e=="tsv"){
        file.seek(SeekFrom::Start(0)).map_err(|e|e.to_string())?;
        let mut header=Vec::new();for byte in file.bytes(){let b=byte.map_err(|e|e.to_string())?;header.push(b);if b==b'\n'{break;}}
        output.write_all(&header).map_err(|e|e.to_string())?;
    }
    output.write_all(&bytes[first..]).map_err(|e|e.to_string())
}
fn handle_reports(world: &mut World) {
    // A fixed-step capture has no player-facing frame pacing to report.
    if !matches!(world.get_resource::<bevy::time::TimeUpdateStrategy>(),
                 Some(bevy::time::TimeUpdateStrategy::FixedTimesteps(_))) {
        let dt = world.resource::<Time<Real>>().delta_secs_f64() * 1000.0;
        let mut reporter = world.resource_mut::<IssueReporter>();
        reporter.frame_ms.push_back(dt);
        if reporter.frame_ms.len() > 300 {
            reporter.frame_ms.pop_front();
        }
    }
    let records=world.resource::<Telemetry>().records();
    let timed_out = world
        .resource::<IssueReporter>()
        .pending
        .as_ref()
        .is_some_and(|p| p.started.elapsed().as_secs_f64() > 3.0);
    if timed_out {
        if records && std::env::var("FF_VERIFY_ISSUE_REPORT").ok().as_deref()==Some("1") { world.write_message(AppExit::error()); }
        let pending = world
            .resource_mut::<IssueReporter>()
            .pending
            .take()
            .unwrap();
        if !pending.was_paused {
            world.resource_mut::<Time<Virtual>>().unpause();
        }
        let error = "GPU screenshot did not complete within three seconds";
        if !pending.concise && let Err(write_error) = write_json(&pending.dir.join("capture.json"), &json!({
            "request": pending.request, "screenshot_requested": pending.screenshot_request,
            "capture_event": null, "screenshot_saved": false, "error": error,
        })) {
            warn!("screenshot receipt: {write_error}");
        }
        let _=fs::write(pending.dir.join("screenshot-error.txt"),error);
        world.resource_mut::<IssueReporter>().status = if pending.concise { REPORT_WITHOUT_SCREENSHOT }
            else { "Context saved; screenshot timed out. F8 / Ctrl+B reports again." }.into();
    }
    let context_due=records && world.resource::<IssueReporter>().last_context.elapsed().as_secs_f64()>=1.0;
    if context_due {
        sample_ui_focus(world);
        let path = world
            .resource::<Telemetry>()
            .path()
            .with_extension("last-context.json");
        let context = save_state::issue_context(world);
        if let Err(e) = write_json(&path, &context) {
            warn!("last report context: {e}");
        }
        world.resource_mut::<IssueReporter>().last_context = Instant::now();
    }
    let pressed = {
        let keys = world.resource::<ButtonInput<KeyCode>>();
        keys.just_pressed(KeyCode::F8)
            || keys.just_pressed(KeyCode::KeyB)
                && (keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight))
    };
    let verify=records && std::env::var("FF_VERIFY_ISSUE_REPORT").ok().as_deref()==Some("1");
    let verify_due=verify && world.resource::<IssueReporter>().report_sequence==0
        && world.resource::<FrameCount>().0>=120 && world.iter_entities().any(|e|e.contains::<super::Player>());
    if pressed {let _=request_report(world,ReportRequestSource::Keyboard);}
    else if verify_due {let _=request_report(world,ReportRequestSource::Verification);}
    let Some(request)=take_request(world)else{return};
    if records && !context_due {sample_ui_focus(world);}
    if let Err(e) = begin_report(world,request) {
        // The next screenshot can include this line.
        let shown = if records { e.as_str() } else { "Could not save the local report" };
        world.resource_mut::<IssueReporter>().status = format!("Report failed: {shown}");
        error!("issue report: {e}");
    }
}
fn publish_checkpoint_receipts(world: &mut World) {
    let entries = std::mem::take(&mut world.resource_mut::<IssueReporter>().checkpoint_receipts);
    for mut entry in entries {
        let receipt = entry.undelivered_terminal.as_ref().or_else(|| capture_receipt(world, entry.id));
        if receipt.is_some() && receipt == entry.published.as_ref() {
            world.resource_mut::<IssueReporter>().checkpoint_receipts.push(entry);
            continue;
        }
        let terminal = receipt.is_none_or(CaptureReceipt::is_terminal);
        let value = match receipt {
            Some(receipt) => serde_json::to_value(receipt).map_err(|error| error.to_string()),
            None => Ok(json!({"capture_request_id": entry.id, "state": "receipt_unavailable"})),
        };
        match value.and_then(|value| write_json(&entry.path, &value)) {
            Ok(()) if terminal => continue,
            Ok(()) => entry.published = receipt.cloned(),
            Err(error) => {
                if terminal && entry.undelivered_terminal.is_none() {
                    entry.undelivered_terminal = receipt.cloned();
                }
                warn!("issue checkpoint receipt: {error}");
            }
        }
        world.resource_mut::<IssueReporter>().checkpoint_receipts.push(entry);
    }
}
/// Everything a developer needs to replay the moment, for a recorded session.
fn write_full_report(world: &mut World, dir: &Path, id: &str, request: &ReportRequest, trace: &Path,
    input_path: Option<PathBuf>, mut samples: Vec<f64>) -> Result<(), String> {
    let mut context = save_state::issue_context(world);
    context["control_profile"] = json!(world.get_resource::<crate::modern_controls::ModernControlsSettings>());
    context["impact_comfort"] = json!(world.get_resource::<crate::user_settings::ImpactComfort>());
    if let Some(menu) = world.get_resource::<crate::modern_menu::MenuState>() {
        context["bindings"] = json!(&menu.settings.bindings);
        context["stick_dead_zone"] = json!(menu.settings.gamepad_dead_zone);
    }
    samples.sort_by(f64::total_cmp);
    let mean = samples.iter().sum::<f64>() / samples.len().max(1) as f64;
    context["report"] = json!({"request_source":request.source,"request":request.point,"id":id,
        "checkpoint_receipt":"checkpoint.json",
        "frame_samples":samples.len(),"mean_frame_ms":mean,"approx_fps":if mean>0.0 {1000.0/mean}else{0.0},
        "p95_frame_ms":samples.get(samples.len().saturating_sub(1)*95/100),
        "trace_file":trace,"input_file":input_path,"screenshot":"screenshot.png",
        "bundle_scope":"Bounded recent log tails; full session journals remain at the paths above.",
        "terminal_restore_policy":"Terminal checkpoints resume as non-persisting diagnostic replay; fresh deaths persist normally.",
        "snapshot_scope":"Checkpoint status and capture boundary are recorded in checkpoint.json. This file is diagnostic context."});
    write_json(&dir.join("context.json"), &context)?;
    world.resource_mut::<Telemetry>().flush()?;
    tail_copy(&trace,&dir.join("state.tsv"),4*1024*1024)?;
    let events = trace.with_extension("events.tsv");
    if events.exists() {
        tail_copy(&events,&dir.join("events.tsv"),2*1024*1024)?;
    }
    if let Some(input) = input_path {
        tail_copy(&input,&dir.join("inputs.jsonl"),2*1024*1024)?;
    }
    for name in ["session.json", "game.log", "panic.log"] {
        let source = trace.parent().unwrap_or(Path::new(".")).join(name);
        if source.exists() {
            tail_copy(&source,&dir.join(name),2*1024*1024)?;
        }
    }
    fs::write(
        dir.join("notes.txt"),
        "Describe what went wrong here, or tell the developer this report ID.\n",
    )
    .map_err(|e| e.to_string())?;
    let receipt_path = dir.join("checkpoint.json");
    match save_state::request_issue_checkpoint(world, &id) {
        Ok(capture_id) => {
            world.resource_mut::<IssueReporter>().checkpoint_receipts
                .push(ReportCheckpoint { path: receipt_path, id: capture_id, published: None, undelivered_terminal: None });
            publish_checkpoint_receipts(world);
        }
        Err(error) => {
            if let Err(write_error) = write_json(&receipt_path, &json!({
                "state":"rejected", "capture_request_id":null,
                "write_request_id":null, "error":error,
            })) {
                warn!("issue checkpoint receipt: {write_error}");
            }
        }
    }
    Ok(())
}
/// A session without traces has no input history to copy. Do not add a scene
/// snapshot or checkpoint: this folder is meant for sharing.
fn write_concise_report(world: &World, dir: &Path, id: &str, request: &ReportRequest,
    mut samples: Vec<f64>) -> Result<(), String> {
    samples.sort_by(f64::total_cmp);
    let graphics = world.get_resource::<crate::remaster_rendering::RemasterRenderingSettings>().map_or_else(|| "unknown".into(), |s| {
        [("Afterglow", s.stylized()), ("modern raster", s.modern_raster), ("HD textures", s.modern_raster && s.hd_textures),
            ("ground relief", s.displaced_ground()), ("shadows", s.dynamic_shadows()),
            ("ambient occlusion", s.modern_raster && s.per_pixel_lighting && s.ambient_occlusion)]
            .map(|(name, on)| format!("{name} {}", if on { "on" } else { "off" })).join(", ")
    });
    let text = report_text(&ReportSummary {
        id,
        build: option_env!("FF_BUILD_REVISION").unwrap_or(env!("CARGO_PKG_VERSION")),
        level: request.point.stage.as_deref().unwrap_or("none"),
        phase: &request.point.phase.map_or_else(|| "unknown".into(), |phase| format!("{phase:?}")),
        tick: request.point.tick,
        players: world.get_resource::<crate::game::InputAssignments>().map_or(1, |a| a.player_count()),
        graphics: &graphics,
        mean_frame_ms: samples.iter().sum::<f64>() / samples.len().max(1) as f64,
        p95_frame_ms: samples.get(samples.len().saturating_sub(1)*95/100).copied().unwrap_or(0.0),
    });
    fs::write(dir.join("report.txt"), text).map_err(|e| e.to_string())?;
    Ok(())
}
fn begin_report(world: &mut World, request: ReportRequest) -> Result<(), String> {
    let stamp = request.point.created_ms;
    let (sequence, input_path, samples) = {
        let mut r = world.resource_mut::<IssueReporter>();
        r.report_sequence += 1;
        (
            r.report_sequence,
            r.input_path.clone(),
            r.frame_ms.iter().copied().collect::<Vec<_>>(),
        )
    };
    let id = format!("issue-{stamp}-{}-{sequence}", std::process::id());
    let trace = world.resource::<Telemetry>().path().clone();
    let dir = trace
        .parent()
        .unwrap_or(Path::new("."))
        .join("reports")
        .join(&id);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let concise = !world.resource::<Telemetry>().records();
    if concise { write_concise_report(world, &dir, &id, &request, samples)?; }
    else { write_full_report(world, &dir, &id, &request, &trace, input_path, samples)?; }
    let screenshot_request = capture_point(world);
    if !concise && let Err(error) = write_json(&dir.join("capture.json"), &json!({
        "request":request.point, "screenshot_requested":screenshot_request,
        "capture_event":null, "screenshot_saved":null, "error":null,
    })) {
        warn!("screenshot receipt: {error}");
    }
    let was_paused = world.resource::<Time<Virtual>>().is_paused();
    world.resource_mut::<Time<Virtual>>().pause();
    world.resource_mut::<IssueReporter>().pending = Some(PendingReport {
        dir: dir.clone(),
        started: Instant::now(),
        was_paused,
        concise,
        request: request.point.clone(),
        screenshot_request: screenshot_request.clone(),
    });
    world.resource_mut::<IssueReporter>().status = format!("Saving issue {sequence}...");
    let tick = world.resource::<StageRun>().ticks;
    world.resource_mut::<Telemetry>().record_event(
        tick,
        "issue_report",
        &dir.display().to_string(),
    );
    world.spawn(Screenshot::primary_window()).observe(move |
        shot: On<ScreenshotCaptured>, mut reporter: ResMut<IssueReporter>,
        mut time: ResMut<Time<Virtual>>, mut exit: MessageWriter<AppExit>,
        run: Res<StageRun>, frame: Res<FrameCount>,
    | {
        if !reporter.pending.as_ref().is_some_and(|p| p.dir == dir) {
            return;
        }
        let capture_event = json!({"received_ms":timestamp_ms(),"tick":run.ticks,"frame":frame.0});
        let result = save_screenshot(&dir, concise, |path| {
            let image = shot.image.clone().try_into_dynamic().map_err(|e| e.to_string())?;
            image.save(path).map_err(|e| e.to_string())
        });
        if !concise && let Err(error) = write_json(&dir.join("capture.json"), &json!({
            "request":request.point, "screenshot_requested":screenshot_request,
            "capture_event":capture_event, "tick":tick,
            "screenshot_saved":result.is_ok(), "error":result.as_ref().err(),
        })) {
            warn!("screenshot receipt: {error}");
        }
        let pending = reporter.pending.take().unwrap();
        if !pending.was_paused { time.unpause(); }
        reporter.status = match &result {
            Ok(()) if concise => REPORT_SAVED.into(),
            Err(_) if concise => REPORT_WITHOUT_SCREENSHOT.into(),
            Ok(()) => format!("Issue {sequence} report saved. Checkpoint status is in checkpoint.json."),
            Err(error) => format!("Context saved; screenshot failed: {error}"),
        };
        info!("issue report saved: {}", dir.display());
        if !concise && std::env::var("FF_VERIFY_ISSUE_REPORT").ok().as_deref() == Some("1") {
            exit.write(if result.is_ok() { AppExit::Success } else { AppExit::error() });
        }
    });
    Ok(())
}








