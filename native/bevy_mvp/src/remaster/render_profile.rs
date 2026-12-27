//! Optional diagnostic capture for a single isolated, fixed-control run.
//! Bevy GPU queries resolve asynchronously. Each row labels the observation
//! tick, never claims the GPU sample came from that simulation tick.
use bevy::{
    diagnostic::DiagnosticsStore,
    prelude::*,
    render::{Render, RenderApp, RenderSystems, diagnostic::RenderDiagnosticsPlugin},
};
use std::{
    collections::HashMap,
    fs::File,
    io::{BufWriter, Write},
    path::Path,
    time::Instant,
};

#[derive(Resource)]
struct EndOfUpdate(Instant);

// This runs exclusively in the capture app, with pipelined rendering
// disabled. These are wall-clock boundaries, not sums of worker times.
#[derive(Resource, Default)]
struct Marks([Option<Instant>; 4]);

fn stamp<const INDEX: usize>(mut marks: ResMut<Marks>) {
    marks.0[INDEX] = Some(Instant::now());
}

pub(super) struct Profile {
    file: BufWriter<File>,
    seen: HashMap<String, bevy::platform::time::Instant>,
}

impl Profile {
    pub(super) fn install(app: &mut App, dir: &Path) -> std::io::Result<Option<Self>> {
        if std::env::var_os("FF_RENDER_PROFILE").is_none() {
            return Ok(None);
        }
        if !app.is_plugin_added::<RenderDiagnosticsPlugin>() {
            app.add_plugins(RenderDiagnosticsPlugin);
        }
        app.insert_resource(EndOfUpdate(Instant::now()))
            .add_systems(Last, |mut t: ResMut<EndOfUpdate>| t.0 = Instant::now());
        use RenderSystems as Set;
        app.sub_app_mut(RenderApp)
            .init_resource::<Marks>()
            .add_systems(
                Render,
                (
                    stamp::<0>
                        .after(Set::ExtractCommands)
                        .before(Set::PrepareAssets),
                    stamp::<1>
                        .after(Set::PrepareAssets)
                        .before(Set::PrepareMeshes),
                    stamp::<2>.after(Set::PhaseSort).before(Set::Prepare),
                    stamp::<3>.after(Set::Prepare).before(Set::Render),
                ),
            );
        let mut file = BufWriter::new(File::create(dir.join("render-passes.tsv"))?);
        writeln!(file, "observed_tick\tpass\tms")?;
        Ok(Some(Self {
            file,
            seen: default(),
        }))
    }

    pub(super) fn sample(&mut self, app: &App, started: Instant, tick: u64) -> std::io::Result<()> {
        let world = app.world();
        let end = world.resource::<EndOfUpdate>().0;
        let mut previous = end;
        let marks = &app.sub_app(RenderApp).world().resource::<Marks>().0;
        for (name, stamp) in ["extract", "assets", "queue", "prepare"]
            .into_iter()
            .zip(marks)
        {
            if let Some(now) = *stamp {
                writeln!(
                    self.file,
                    "{tick}\t{name}_wall\t{:.6}",
                    now.saturating_duration_since(previous).as_secs_f64() * 1000.
                )?;
                previous = now;
            }
        }
        writeln!(
            self.file,
            "{tick}\tmain_world\t{:.6}",
            end.saturating_duration_since(started).as_secs_f64() * 1000.
        )?;
        for d in world.resource::<DiagnosticsStore>().iter() {
            let name = d.path().as_str();
            if !name.ends_with("elapsed_cpu") && !name.ends_with("elapsed_gpu") {
                continue;
            }
            let Some(m) = d.measurement() else { continue };
            if self.seen.get(name).is_some_and(|&t| t == m.time) {
                continue;
            }
            self.seen.insert(name.to_owned(), m.time);
            writeln!(self.file, "{tick}\t{name}\t{:.6}", m.value)?;
        }
        Ok(())
    }
}
