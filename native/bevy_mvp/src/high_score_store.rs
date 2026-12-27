//! Native file adapter for the PC's 120-byte `High Scores` registry value.
//!
//! `004223f0` loads the value at startup. `004222e0` writes it on confirmed
//! quit, after the input and sound settings. This adapter keeps those game
//! boundaries; the filesystem path is a documented macOS host choice.

use fighting_force_pc_core::pc_high_scores::HighScores;
use std::{
    fs,
    io::Write,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

pub struct HighScoreStore { path: PathBuf }

impl HighScoreStore {
    
    #[cfg(windows)]
    pub fn for_user() -> Result<Self, String> {
        Ok(Self { path: crate::user_storage::windows_directory()?.join("high-scores.bin") })
    }
    #[cfg(not(windows))]
    pub fn for_user() -> Result<Self, String> {
        let home = std::env::var_os("HOME").ok_or("HOME is unavailable for Mac score storage")?;
        Ok(Self { path: PathBuf::from(home).join("Library/Application Support")
            .join("FightingForcePCRemaster").join("high-scores.bin") })
    }

    /// Missing value leaves the original PE defaults, as `004223f0` does
    /// when the registry key has not yet been created.
    pub fn load(&self, defaults: HighScores) -> Result<HighScores, String> {
        match fs::read(&self.path) {
            Ok(bytes) => HighScores::from_bytes(&bytes)
                .map_err(|error| format!("{}: {error}", self.path.display())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(defaults),
            Err(error) => Err(format!("{}: {error}", self.path.display())),
        }
    }

    /// Same byte layout as the original REG_BINARY value. A temporary file
    /// and rename keep an interrupted Mac write from truncating a saved table.
    pub fn save(&self, table: &HighScores) -> Result<(), String> {
        let parent = self.path.parent().ok_or("score file has no parent directory")?;
        fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)
            .map_err(|error| error.to_string())?.as_nanos();
        let temp = parent.join(format!(".high-scores-{}-{stamp}.tmp", std::process::id()));
        let result = (|| -> Result<(), String> {
            let mut file = fs::OpenOptions::new().write(true).create_new(true)
                .open(&temp).map_err(|error| format!("{}: {error}", temp.display()))?;
            file.write_all(&table.bytes()).map_err(|error| error.to_string())?;
            file.sync_all().map_err(|error| error.to_string())?;
            drop(file);
            crate::user_storage::publish(&temp, &self.path)
                .map_err(|error| format!("{} -> {}: {error}", temp.display(), self.path.display()))
        })();
        if result.is_err() { let _ = fs::remove_file(&temp); }
        result
    }
}
