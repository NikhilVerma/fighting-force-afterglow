//! A screen and a keyboard for an external playtester. The ordinary remaster
//! owns every stage, actor, physics update, camera, HUD and campaign handoff.
//! No game data is serialised to the player. Diagnostic data goes to disk.
use bevy::{
    app::{PluginGroupBuilder, PluginsState},
    camera::RenderTarget,
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    },
    prelude::*,
    render::{
        RenderApp, RenderPlugin,
        pipelined_rendering::PipelinedRenderingPlugin,
        render_asset::RenderAssets,
        render_resource::*,
        renderer::{RenderAdapterInfo, RenderDevice, RenderQueue},
        texture::GpuImage,
    },
    winit::WinitPlugin,
};
use std::{
    ffi::OsString,
    fs::File,
    io::{BufWriter, Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
#[path = "screen_menu.rs"]
mod menu;
#[path = "screen_recorder.rs"]
mod recorder;
#[path = "screen_rehearsal.rs"]
mod rehearsal;
#[path = "render_profile.rs"]
mod render_profile;

// Each RGBA row is a multiple of wgpu's 256-byte alignment.
const WIDTH: u32 = 960;
const HEIGHT: u32 = 600;
const PERIOD: u64 = 5;
const STOP: u16 = u16::MAX;
const KEYS: [(KeyCode, &str); 11] = [
    (KeyCode::KeyW, "w"),
    (KeyCode::KeyA, "a"),
    (KeyCode::KeyS, "s"),
    (KeyCode::KeyD, "d"),
    (KeyCode::ShiftLeft, "Shift"),
    (KeyCode::KeyJ, "j"),
    (KeyCode::KeyK, "k"),
    (KeyCode::KeyL, "l"),
    (KeyCode::Space, "Space"),
    (KeyCode::KeyI, "i"),
    (KeyCode::KeyC, "c"),
];

// Only the player mode accepts external inputs. The other two are fixed
// offscreen inspections with no player socket and no qualifying run report.
enum Output {
    Player(PathBuf),
    Menu,
    HeldItem,
}

pub(crate) struct Options {
    output: Output,
    all_frames: bool,
    labels: bool,
    pixel_ratio: u32,
    rehearsal: bool,
}

impl Options {
    pub(crate) fn is_menu_rehearsal(&self) -> bool {
        matches!(self.output, Output::Menu)
    }

    pub(crate) fn is_rehearsal(&self) -> bool {
        self.rehearsal
    }

    pub(crate) fn parse(arguments: impl Iterator<Item = OsString>) -> Result<Option<Self>, String> {
        let args: Vec<_> = arguments.collect();
        if args.iter().any(|s| s == "--held-inspection") {
            return Self::held_inspection(&args).map(Some);
        }
        if args.iter().any(|s| s == "--menu-rehearsal") {
            return menu::parse(&args).map(Some);
        }
        if !args.iter().any(|s| s == "--screen-player") {
            if args.iter().any(|s| {
                matches!(
                    s.to_str(),
                    Some("--record-frames" | "--label-frames" | "--retina" | "--coop-rehearsal")
                )
            }) {
                return Err("Frame export needs --screen-player".into());
            }
            return Ok(None);
        }
        // Closed list. New dev fixtures, saves and cheat flags default to forbidden.
        let mut endpoint = None;
        let mut all_frames = false;
        let mut labels = false;
        let mut pixel_ratio = 1;
        let mut rehearsal = false;
        let mut it = args.iter().peekable();
        if it
            .peek()
            .is_some_and(|s| !s.as_encoded_bytes().starts_with(b"--"))
        {
            it.next();
        }
        while let Some(arg) = it.next() {
            match arg.to_str() {
                Some("--screen-player") if endpoint.is_none() => {
                    let value = it.next().ok_or("Expected screen player endpoint")?;
                    if value.is_empty() || value.as_encoded_bytes().starts_with(b"--") {
                        return Err("Expected screen player endpoint".into());
                    }
                    endpoint = Some(PathBuf::from(value));
                }
                Some("--trace" | "--stage") => {
                    let value = it.next().ok_or("Expected flag argument")?;
                    if value.as_encoded_bytes().starts_with(b"--") {
                        return Err("Expected flag value".into());
                    }
                }
                Some("--record-frames") => all_frames = true,
                Some("--label-frames") => labels = true,
                Some("--retina") => pixel_ratio = 2,
                Some("--coop-rehearsal") if !rehearsal => rehearsal = true,
                Some(
                    "--play"
                    | "--modern-controls"
                    | "--modern-raster"
                    | "--afterglow"
                    | "--ground-relief"
                    | "--original-textures"
                    | "--original-grade",
                ) => {}
                _ => return Err(format!("Cannot combine screen play with {arg:?}")),
            }
        }
        for variable in [
            "FF_REM_CAMPAIGN_STATE",
            "FF_REM_CAMPAIGN_TRACE_BASE",
            "FF_WAIT_FOR_PLAYER",
        ] {
            if std::env::var_os(variable).is_some() {
                return Err(format!("Unset {variable} for screen play"));
            }
        }
        if rehearsal && labels {
            return Err("Co-op rehearsals cannot supply solo training labels".into());
        }
        Ok(Some(Self {
            output: Output::Player(endpoint.ok_or("Missing player socket")?),
            all_frames,
            labels,
            pixel_ratio,
            rehearsal,
        }))
    }

    fn held_inspection(args: &[OsString]) -> Result<Self, String> {
        let mut args = args.iter().peekable();
        if args
            .peek()
            .is_some_and(|arg| !arg.as_encoded_bytes().starts_with(b"-"))
        {
            args.next();
        }
        let mut required = vec!["--stage", "--give-model", "--trace"];
        let mut inspection = false;
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--held-inspection") if !inspection => inspection = true,
                Some("--afterglow" | "--modern-raster" | "--modern-controls") => {}
                Some(flag) if required.contains(&flag) => {
                    required.retain(|s| *s != flag);
                    if args
                        .next()
                        .is_none_or(|v| v.is_empty() || v.as_encoded_bytes().starts_with(b"--"))
                    {
                        return Err(format!("Missing {flag} value"));
                    }
                }
                _ => return Err(format!("Cannot combine held inspection with {arg:?}")),
            }
        }
        if !inspection || !required.is_empty() {
            return Err("Held inspection requires --stage, --give-model and --trace".into());
        }
        Ok(Self {
            output: Output::HeldItem,
            all_frames: false,
            labels: false,
            pixel_ratio: 1,
            rehearsal: false,
        })
    }
}

pub(crate) fn offscreen_plugins(plugins: PluginGroupBuilder) -> PluginGroupBuilder {
    plugins
        .set(WindowPlugin {
            primary_window: None,
            exit_condition: bevy::window::ExitCondition::DontExit,
            ..default()
        })
        .set(RenderPlugin {
            synchronous_pipeline_compilation: true,
            ..default()
        })
        .disable::<WinitPlugin>()
        .disable::<bevy::gilrs::GilrsPlugin>()
        .disable::<bevy::audio::AudioPlugin>()
        .disable::<PipelinedRenderingPlugin>()
}

#[derive(Resource)]
struct Display(bevy::camera::ImageRenderTarget);

fn route_cameras(display: Res<Display>, mut targets: Query<&mut RenderTarget, With<Camera>>) {
    for mut target in &mut targets {
        if matches!(*target, RenderTarget::Window(_)) {
            *target = RenderTarget::Image(display.0.clone());
        }
    }
}

fn validate(frame: u16) -> Result<(), String> {
    if frame >= (1u16 << KEYS.len()) || frame & 5 == 5 || frame & 10 == 10 {
        return Err("Unknown key or opposed directions".into());
    }
    Ok(())
}

fn keys(world: &mut World, before: u16, after: u16) {
    for (index, (key_code, label)) in KEYS.into_iter().enumerate() {
        let bit = 1u16 << index;
        if (before ^ after) & bit == 0 {
            continue;
        }
        world.write_message(KeyboardInput {
            key_code,
            logical_key: match key_code {
                KeyCode::Space => Key::Space,
                KeyCode::ShiftLeft => Key::Shift,
                _ => Key::Character(label.into()),
            },
            state: if after & bit == 0 {
                ButtonState::Released
            } else {
                ButtonState::Pressed
            },
            repeat: false,
            text: None,
            window: Entity::PLACEHOLDER,
        });
    }
}

struct Monitor {
    target: Handle<Image>,
    buffer: Buffer,
}

impl Monitor {
    fn new(app: &mut App, pixel_ratio: u32) -> Self {
        let world = app.world_mut();
        // The scene, UI, actor projection and input all use the same logical
        // viewport. Only the number of pixels sent to the recorder changes.
        let (width, height) = (WIDTH * pixel_ratio, HEIGHT * pixel_ratio);
        let mut image =
            Image::new_target_texture(width, height, TextureFormat::Rgba8UnormSrgb, None);
        image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
        let target = world.resource_mut::<Assets<Image>>().add(image);
        world.insert_resource(Display(bevy::camera::ImageRenderTarget {
            handle: target.clone(),
            scale_factor: pixel_ratio as f32,
        }));
        let device = world.resource::<RenderDevice>();
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("Fighting Force screen readback"),
            size: u64::from(width * height * 4),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self { target, buffer }
    }

    fn save_png(&self, app: &App, tick: u64, ratio: u32, path: &Path) -> Result<(), String> {
        let (w, h) = (WIDTH * ratio, HEIGHT * ratio);
        let mut packet = Vec::with_capacity((4 * w * h + 8) as usize);
        self.send(app, &mut packet, tick)?;
        if packet.len() != (4 * w * h + 8) as usize {
            return Err("Incomplete frame".into());
        }
        let mut image = Image::new_target_texture(w, h, TextureFormat::Rgba8UnormSrgb, None);
        image.data = Some(packet.split_off(8));
        image
            .try_into_dynamic()
            .map_err(|e| e.to_string())?
            .to_rgb8()
            .save(path)
            .map_err(|e| format!("{}: {e}", path.display()))
    }

    fn send(&self, app: &App, socket: &mut impl Write, tick: u64) -> Result<(), String> {
        let world = app.sub_app(RenderApp).world();
        let device = world.resource::<RenderDevice>();
        let image = world
            .resource::<RenderAssets<GpuImage>>()
            .get(&self.target)
            .ok_or("Game display has not reached the GPU")?;
        let mut encoder = device.create_command_encoder(&default());
        encoder.copy_texture_to_buffer(
            image.texture.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &self.buffer,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(image.texture_descriptor.size.width * 4),
                    rows_per_image: None,
                },
            },
            image.texture_descriptor.size,
        );
        world.resource::<RenderQueue>().submit([encoder.finish()]);
        let slice = self.buffer.slice(..);
        let (done, result) = std::sync::mpsc::sync_channel(1);
        slice.map_async(MapMode::Read, move |status| {
            let _ = done.send(status);
        });
        device
            .poll(PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        result
            .recv_timeout(Duration::from_secs(10))
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let pixels = slice.get_mapped_range().map_err(|e| e.to_string())?;
        let result = socket
            .write_all(&tick.to_le_bytes())
            .and_then(|_| socket.write_all(&pixels));
        drop(pixels);
        self.buffer.unmap();
        result.map_err(|e| format!("screen write: {e}"))
    }
}

fn connect(endpoint: &Path) -> std::io::Result<impl Read + Write> {
    #[cfg(unix)]
    let stream = std::os::unix::net::UnixStream::connect(endpoint)?;
    #[cfg(not(unix))]
    let mut stream = {
        // Windows Python has no AF_UNIX. Never accept a remote host here.
        use std::net::{Ipv4Addr, TcpStream};
        let port = endpoint
            .to_str()
            .and_then(|s| s.strip_prefix("loopback:"))
            .and_then(|s| s.parse::<u16>().ok())
            .filter(|p| *p != 0)
            .ok_or_else(|| std::io::Error::other("Expected loopback:PORT"))?;
        let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))?;
        stream.set_nodelay(true)?;
        stream
    };
    let timeout = Some(Duration::from_secs(120));
    stream.set_read_timeout(timeout)?;
    stream.set_write_timeout(timeout)?;
    #[cfg(not(unix))]
    {
        // Pair this child with its recorder before sending any pictures.
        let ticket = std::env::var("FF_SCREEN_TICKET")
            .ok()
            .filter(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(|| std::io::Error::other("Missing recorder ticket"))?;
        stream.write_all(ticket.as_bytes())?;
    }
    Ok(stream)
}

pub(crate) fn drive(mut app: App, options: Options, directory: &Path) -> Result<(), String> {
    if app.is_plugin_added::<WinitPlugin>()
        || app.is_plugin_added::<bevy::audio::AudioPlugin>()
        || app.is_plugin_added::<bevy::gilrs::GilrsPlugin>()
    {
        return Err("Screen player requires desktop input and audio output disabled".into());
    }
    if app.is_plugin_added::<crate::frame_metrics::FrameMetricsPlugin>() {
        return Err("Screen player requires frame pacing measurements disabled".into());
    }
    let mut profile =
        render_profile::Profile::install(&mut app, directory).map_err(|e| e.to_string())?;
    let socket = match &options.output {
        Output::Player(endpoint) => {
            Some(connect(endpoint).map_err(|e| format!("screen player: {e}"))?)
        }
        Output::Menu => {
            menu::install(&mut app)?;
            None
        }
        Output::HeldItem => None,
    };
    app.insert_resource(bevy::time::TimeUpdateStrategy::FixedTimesteps(1))
        .add_systems(
            PostStartup,
            route_cameras.before(bevy::camera::CameraUpdateSystems),
        )
        .add_systems(
            PostUpdate,
            route_cameras.before(bevy::camera::CameraUpdateSystems),
        );
    let start = Instant::now();
    while app.plugins_state() != PluginsState::Ready {
        bevy::tasks::tick_global_task_pools_on_main_thread();
        if start.elapsed() > Duration::from_secs(90) {
            return Err("Renderer startup timed out".into());
        }
        std::thread::yield_now();
    }
    app.finish();
    app.cleanup();
    let display = Monitor::new(&mut app, options.pixel_ratio);
    let adapter = app.world().resource::<RenderAdapterInfo>();
    eprintln!(
        "Fighting Force screen player on {} {:?}, {}x{}",
        adapter.name,
        adapter.backend,
        WIDTH * options.pixel_ratio,
        HEIGHT * options.pixel_ratio
    );
    let Some(mut socket) = socket else {
        if matches!(options.output, Output::HeldItem) {
            // Fixed idle pose only. Never accept inputs or start the gameplay recorder.
            for frame in 0..=30 {
                app.update();
                if app.should_exit().is_some()
                    || app
                        .world_mut()
                        .query::<&Window>()
                        .iter(app.world())
                        .next()
                        .is_some()
                {
                    return Err("Unexpected exit or window during held inspection".into());
                }
                if frame == 10 || frame == 30 {
                    display.save_png(
                        &app,
                        frame,
                        options.pixel_ratio,
                        &directory.join(format!("held-{frame}.png")),
                    )?;
                }
            }
            eprintln!("Held item inspection complete, zero windows, no player connection");
            return Ok(());
        }
        return menu::capture(&mut app, &display, options.pixel_ratio, directory);
    };
    let mut report = recorder::Recorder::open(directory, options.labels)?;
    let mut audit =
        BufWriter::new(File::create(directory.join("keyboard.tsv")).map_err(|e| e.to_string())?);
    writeln!(audit, "seen\tapplied\tkeys").map_err(|e| e.to_string())?;
    let mut held = 0;
    let mut pending = None;
    let mut pair = options
        .is_rehearsal()
        .then(|| rehearsal::Pair::connect(app.world_mut(), directory))
        .transpose()?;
    // The first update establishes the clock and creates the offscreen viewport.
    app.update();
    if let Some(pair) = &pair {
        pair.start(app.world_mut())?;
    }
    let windows = app.world_mut().query::<&Window>().iter(app.world()).count();
    if windows != 0 {
        return Err("Screen player created a window".into());
    }
    // Use only for isolated comparison runs. Wait for the GPU after each
    // submitted frame, before image readback, socket I/O or encoding. This
    // is serialized update + render time, not an interactive FPS counter.
    let mut timing = (std::env::var_os("FF_RENDER_COST").is_some())
        .then(|| File::create(directory.join("render-cost.tsv")))
        .transpose()
        .map_err(|e| e.to_string())?
        .map(BufWriter::new);
    if let Some(file) = &mut timing {
        writeln!(file, "frame\tsubmit_us\tcomplete_us").map_err(|e| e.to_string())?;
        eprintln!(
            "Offscreen check passed, zero windows, desktop input and audio output disabled, serialized render timing"
        );
    } else {
        eprintln!(
            "Offscreen check passed, zero windows, desktop input, audio output and frame metrics disabled"
        );
    }
    let initial = app.world().resource::<Time<Fixed>>().elapsed();
    let step = app.world().resource::<Time<Fixed>>().timestep();
    if step * (PERIOD as u32) < Duration::from_millis(150) {
        return Err("Reaction delay too short".into());
    }
    for tick in 1u64.. {
        let started = timing.as_ref().map(|_| Instant::now());
        app.update();
        if let (Some(file), Some(start)) = (&mut timing, started) {
            let submitted = start.elapsed().as_micros();
            app.sub_app(RenderApp)
                .world()
                .resource::<RenderDevice>()
                .poll(PollType::wait_indefinitely())
                .map_err(|e| format!("render measurement at {tick}: {e}"))?;
            writeln!(file, "{tick}\t{submitted}\t{}", start.elapsed().as_micros())
                .map_err(|e| e.to_string())?;
            if let Some(probe) = &mut profile {
                probe.sample(&app, start, tick).map_err(|e| e.to_string())?;
            }
        }
        if app.world().resource::<Time<Fixed>>().elapsed() != initial + step * tick as u32 {
            return Err(format!("Expected one fixed tick at frame {tick}"));
        }
        report.record(app.world_mut(), tick)?;
        if let Some(pair) = &mut pair {
            pair.record(app.world(), tick)?;
        }
        if let Some(exit) = app.should_exit() {
            return Err(format!("Remaster exited at frame {tick}: {exit:?}"));
        }
        if options.all_frames || tick % PERIOD == 0 {
            display.send(&app, &mut socket, tick)?;
        }
        if tick % PERIOD == 0 {
            let mut reply = [0u8; 2];
            socket
                .read_exact(&mut reply)
                .map_err(|e| format!("keyboard response at tick {tick}: {e}"))?;
            let mask = u16::from_le_bytes(reply);
            if mask == STOP {
                break;
            }
            validate(mask)?;
            let pad = if pair.is_some() {
                let mut bytes = [0; 2];
                socket
                    .read_exact(&mut bytes)
                    .map_err(|e| format!("pad response at tick {tick}: {e}"))?;
                let buttons = u16::from_le_bytes(bytes);
                validate(buttons)?;
                buttons
            } else {
                0
            };
            // A new sample cannot preempt the previous one. Apply only once
            // five more complete game frames have elapsed, before PreUpdate.
            if let Some((seen, requested, buttons)) = pending.take() {
                if tick - seen < PERIOD {
                    return Err("Overlapping responses".into());
                }
                keys(app.world_mut(), held, requested);
                if let Some(pair) = &mut pair {
                    pair.press(app.world_mut(), buttons);
                }
                held = requested;
                writeln!(audit, "{seen}\t{}\t{held}", tick + 1).map_err(|e| e.to_string())?;
                if tick % 150 == 0 {
                    audit.flush().map_err(|e| e.to_string())?;
                }
            }
            pending = Some((tick, mask, pad));
        }
    }
    audit.flush().map_err(|e| e.to_string())?;
    if let Some(file) = &mut timing {
        file.flush().map_err(|e| e.to_string())?;
    }
    if let Some(pair) = pair {
        pair.finish()?;
    }
    report.finish()
}


