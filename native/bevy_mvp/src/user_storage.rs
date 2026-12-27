//! Per-user files for the native hosts. A staged file must be fully written,
//! flushed and closed before it replaces its sibling in the same directory.
use std::{fs, io, path::Path};

/// Desktop logs belong to the current profile even when the original game is
/// installed in a read-only folder or the user launches it from a shortcut.
#[cfg(windows)]
pub(crate) fn log_directory() -> Result<std::path::PathBuf, String> {
    windows_directory().map(|directory| directory.join("Logs"))
}

#[cfg(not(windows))]
pub(crate) fn log_directory() -> Result<std::path::PathBuf, String> {
    std::env::home_dir()
        .map(|home| home.join("Library/Logs/FightingForceRemaster"))
        .ok_or_else(|| "Unable to locate the user log directory".to_owned())
}

#[cfg(windows)]
pub(crate) fn windows_directory() -> Result<std::path::PathBuf, String> {
    use std::{env, path::PathBuf};
    if let Some(dir) = env::var_os("FF_REM_USER_DATA").filter(|dir| !dir.is_empty()) {
        return std::path::absolute(dir).map_err(|e| format!("Invalid user data directory: {e}"));
    }
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| env::home_dir().map(|path| path.join("AppData/Local")))
        .map(|path| path.join("Fighting Force Remaster"))
        .ok_or_else(|| "Windows user profile is unavailable".to_owned())
}

#[cfg(not(windows))]
pub(crate) fn publish(staging: &Path, destination: &Path) -> io::Result<()> {
    fs::rename(staging, destination)
}

/// A Windows directory cannot be opened as an ordinary file and flushed.
/// Flush the staged file first, then request write-through on the actual rename.
/// Never fall back to copying over a live save or deleting the destination.
#[cfg(windows)]
pub(crate) fn publish(staging: &Path, destination: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    if staging.parent() != destination.parent() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Save must be staged beside its destination",
        ));
    }
    // Resolve the common directory only, never the destination. This obtains
    // Windows' extended-length prefix without following a destination symlink.
    let directory = fs::canonicalize(staging.parent().unwrap_or_else(|| Path::new(".")))?;
    let wide = |path: &Path| -> io::Result<Vec<u16>> {
        let name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?;
        let mut units: Vec<u16> = directory.join(name).as_os_str().encode_wide().collect();
        if units.contains(&0) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        units.push(0);
        Ok(units)
    };
    let from = wide(staging)?;
    let to = wide(destination)?;
    // SAFETY: both UTF-16 buffers are NUL-terminated, contain no embedded
    // NUL and remain alive for the whole synchronous call.
    let result = unsafe {
        MoveFileExW(
            from.as_ptr(),
            to.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if result == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}


