//! Full diagnostics stay available in private builds and deliberate recording
//! sessions. The review profile saves gameplay diagnostics only on request.
/// Carries an explicit recording across the relaunch on a level change.
pub(crate) const FULL_RECORDING: &str = "FF_REM_FULL_RECORDING";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Recording {
    Full,
    Minimal,
}

impl Recording {
    /// `explicit` is this command's --trace or --screen-player. `inherited` is
    /// the same choice made by the process that opened this level.
    pub(crate) fn choose(distribution: bool, explicit: bool, inherited: bool) -> Self {
        if !distribution || explicit || inherited {
            Self::Full
        } else {
            Self::Minimal
        }
    }
    pub(crate) fn is_full(self) -> bool {
        self == Self::Full
    }
}

/// The menu and HUD can appear in a shared screenshot. Never interpolate
/// arbitrary error details into the message shown during a quiet session.
pub(crate) fn ui_error(recording: bool, detail: String, advice: &'static str) -> String {
    if recording { detail } else { advice.into() }
}

pub(crate) const LOAD_HELP: &str = "Could not load the level. Check FFORCE.EXE and the original WAD files, then retry without mods.";
pub(crate) const SAVE_HELP: &str =
    "Could not save. Check free space and write permissions, then try again.";
pub(crate) const RESTORE_HELP: &str =
    "Could not load the save. Check the game files and try a compatible save.";

/// Both the egui receipt and the playing HUD display these messages.
/// Preserve numeric receipts, but never pass an unrecognized diagnostic through.
pub(crate) fn checkpoint_status(recording: bool, status: &str) -> &str {
    if recording || status.is_empty() {
        return status;
    }
    const CANCELLED: &str = "Load cancelled. Try again when the game is ready.";
    const UNAVAILABLE: &str = "Checkpoint unavailable. Check your game files and try again.";
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    match status {
        "GOD MODE ON"
        | "GOD MODE OFF"
        | "ENDING RESTORED"
        | "NO CHECKPOINT IN THIS SLOT"
        | "RESTORING CHECKPOINT PHASE…"
        | "FINISHING CHECKPOINT WRITES BEFORE QUIT…"
        | "CHECKPOINT READ; validating complete restore"
        | "CHECKPOINT REPLACED; durability unconfirmed — do not rely on this save"
        | "SAVE WORKER FAILED; publication unknown — checking slot metadata"
        | "LOAD FAILED; saved checkpoint retained"
        | SAVE_HELP
        | RESTORE_HELP
        | CANCELLED
        | UNAVAILABLE => status,
        _ if status.starts_with("SAVE FAILED") || status.starts_with("SAVE REJECTED") => SAVE_HELP,
        _ if status.starts_with("LOAD CANCELLED") => CANCELLED,
        _ if status.starts_with("LOAD REJECTED") || status.starts_with("ENDING LOAD FAILED") => {
            RESTORE_HELP
        }
        _ => match status.split(' ').collect::<Vec<_>>().as_slice() {
            ["LOADED", "TICK", n]
            | ["CAPTURE", "REQUESTED", "—", "capture", n]
            | ["READING", "CHECKPOINT", "—", "request", n]
            | ["CAPTURED", "TICK", n, "—", "waiting", "for", "disk"]
                if digits(n) =>
            {
                status
            }
            ["SAVED", "STAGE", stage, "TICK", tick]
                if crate::stage_catalog::StageId::parse(stage).is_ok() && digits(tick) =>
            {
                status
            }
            ["SAVING", "TICK", a, "—", "request", b] if digits(a) && digits(b) => status,
            _ => UNAVAILABLE,
        },
    }
}

/// Campaign transitions pass progress and raw errors through the same channel.
pub(crate) fn campaign_status(recording: bool, status: String) -> String {
    if recording {
        return status;
    }
    if status.starts_with("Level entered;") {
        return "Level entered. Could not save progress. Check free disk space and permissions."
            .into();
    }
    let level = status
        .strip_prefix("Entered level ")
        .or_else(|| status.strip_prefix("Entering level ")?.strip_suffix('…'));
    if level.is_some_and(|id| crate::stage_catalog::StageId::parse(id).is_ok()) {
        status
    } else {
        LOAD_HELP.into()
    }
}

/// Each report has its own directory. Keep the encoder's PNG extension and
/// publish only after the file is closed, including on Windows.
pub(crate) fn save_screenshot(
    dir: &std::path::Path,
    concise: bool,
    encode: impl FnOnce(&std::path::Path) -> Result<(), String>,
) -> Result<(), String> {
    let temp = dir.join("screenshot.partial.png");
    let result = encode(&temp).and_then(|()| {
        std::fs::rename(&temp, dir.join("screenshot.png")).map_err(|e| e.to_string())
    });
    if let Err(error) = result {
        let cleanup = std::fs::remove_file(&temp);
        if concise {
            let _ = std::fs::write(
                dir.join("screenshot-error.txt"),
                "Screenshot could not be saved.",
            );
        }
        if let Err(cleanup) = cleanup
            && cleanup.kind() != std::io::ErrorKind::NotFound
        {
            return Err(format!("{error} (screenshot cleanup failed: {cleanup})"));
        }
        return Err(error);
    }
    Ok(())
}

pub(crate) struct ReportSummary<'a> {
    pub id: &'a str,
    pub build: &'a str,
    pub level: &'a str,
    pub phase: &'a str,
    pub tick: u64,
    pub players: usize,
    pub graphics: &'a str,
    pub mean_frame_ms: f64,
    pub p95_frame_ms: f64,
}
/// The whole text of a distribution report. Add a field only if a stranger may read it.
pub(crate) fn report_text(report: &ReportSummary) -> String {
    format!(
        "Fighting Force Afterglow problem report\n\n\
        Check every file here before you share it. The screenshot shows your game.\n\nThis report stays on your PC. The game does not send it.\n\n\
        What went wrong?\n\n\n\
        Report: {}\nBuild: {}\nLevel: {}\nGame state: {}\nTick: {}\nPlayers: {}\nGraphics: {}\n\
        Average frame: {:.1} ms\nSlow frames (95th percentile): {:.1} ms\n",
        report.id,
        report.build,
        report.level,
        report.phase,
        report.tick,
        report.players,
        report.graphics,
        report.mean_frame_ms,
        report.p95_frame_ms
    )
}


