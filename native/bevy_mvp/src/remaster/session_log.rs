//! Bounded session logging. Never deletes reports or older sessions.
use std::{
    fs::{File, OpenOptions},
    io::{self, Write},
    path::Path,
    sync::{Arc, Mutex},
};

const LOG_LIMIT: u64 = 16 * 1024 * 1024;
const LIMIT_NOTICE: &[u8] =
    b"\nSession log limit reached; further log events omitted. Panic evidence uses panic.log.\n";

#[derive(Clone)]
pub(crate) struct SessionWriter(Arc<Mutex<BoundedFile>>);
struct BoundedFile {
    file: File,
    remaining: u64,
    saturated: bool,
}

impl SessionWriter {
    pub(crate) fn open(path: &Path) -> io::Result<Self> {
        Self::with_limit(path, LOG_LIMIT)
    }
    fn with_limit(path: &Path, limit: u64) -> io::Result<Self> {
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        let length = file.metadata()?.len();
        let remaining = limit.saturating_sub(length);
        Ok(Self(Arc::new(Mutex::new(BoundedFile {
            file,
            remaining,
            saturated: length > limit,
        }))))
    }
}
impl Write for SessionWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut log = self
            .0
            .lock()
            .map_err(|_| io::Error::other("session log lock poisoned"))?;
        if bytes.len() as u64 <= log.remaining {
            log.file.write_all(bytes)?;
            log.remaining -= bytes.len() as u64;
        } else if !log.saturated {
            // Stop at a write boundary rather than copying a partial buffer.
            log.file.write_all(LIMIT_NOTICE)?;
            log.remaining = 0;
            log.saturated = true;
        }
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0
            .lock()
            .map_err(|_| io::Error::other("session log lock poisoned"))?
            .file
            .flush()
    }
}

pub(crate) fn install_panic_log(directory: &Path) {
    let destination = directory.join("panic.log");
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        // A separate file preserves fatal evidence even after game.log is full.
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&destination)
        {
            let _ = writeln!(
                file,
                "pid={} {panic}\n{}",
                std::process::id(),
                std::backtrace::Backtrace::force_capture()
            );
            let _ = file.flush();
        }
        previous(panic);
    }));
}


