//!Bounded publication of complete checkpoint bytes. Payload semantics stay in
//!the full checkpoint codec; this layer owns container integrity and file I/O.
//!Use a dedicated private application directory: fixed slot/staging/lock names
//!are reserved here. Publishers take a nonblocking per-slot OS advisory lock.
use std::{
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
};

///Eight times the expected sub-MiB complete state, without permitting an
///unbounded allocation from a corrupt file. Nine fixed slots cap data at72MiB;
///one fixed staging name per slot also bounds interrupted writes at72MiB.
pub(crate) const MAX_PAYLOAD_BYTES: usize = 8 * 1024 * 1024;
pub(crate) const ISSUE_SLOT_COUNT: u8 = 8;
const MAGIC: [u8; 8] = *b"FFCHKPT\0";
const VERSION: u32 = 1;
const HEADER_BYTES: usize = 8 + 4 + 8 + 32;
const LOCK_MARKER: &[u8] = b"FF checkpoint publication lock v1\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IssueSlot(u8);
impl IssueSlot {
    pub(crate) fn index(self)->u8{self.0}
    pub(crate) fn new(index: u8) -> Result<Self, StoreError> {
        if index >= ISSUE_SLOT_COUNT {
            return Err(StoreError::InvalidPayload("issue slot is outside0..7"));
        }
        Ok(Self(index))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CheckpointSlot {
    Quick,
    LocalQuick,
    Issue(IssueSlot),
}
impl CheckpointSlot {
    fn filename(self) -> String {
        match self {
            Self::Quick => "quick.ffcheckpoint".into(),
            Self::LocalQuick => "local-coop.ffcheckpoint".into(),
            Self::Issue(IssueSlot(index)) => format!("issue-{index}.ffcheckpoint"),
        }
    }
    fn staging_filename(self) -> String {
        format!(".{}.staging", self.filename())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WriteReceipt {
    pub slot: CheckpointSlot,
    pub path: PathBuf,
    pub payload_bytes: u64,
    pub digest: [u8; 32],
    pub recovered_interrupted_staging: bool,
}
#[derive(Debug)]
pub(crate) enum StoreError {
    InvalidPayload(&'static str),
    InvalidFile {
        path: PathBuf,
        reason: &'static str,
    },
    Io {
        operation: &'static str,
        path: PathBuf,
        source: io::Error,
    },
    ///Unknown/future staging is never opened for writing, truncated or deleted.
    ///Recognized interrupted v1 staging is recovered automatically under lock.
    StagingOccupied {
        path: PathBuf,
    },
    WriterBusy {
        path: PathBuf,
    },
    CleanupFailed {
        path: PathBuf,
        original: Box<StoreError>,
        source: io::Error,
    },
    ///Rename succeeded. The new bytes are visible, but this is NOT a durable
    ///success acknowledgement. Never claim that the previous file survived.
    PublishedButNotSynced {
        receipt: WriteReceipt,
        source: io::Error,
    },
}
impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPayload(reason) => write!(f, "checkpoint payload rejected: {reason}"),
            Self::InvalidFile { path, reason } => {
                write!(f, "checkpoint {} rejected: {reason}", path.display())
            }
            Self::Io {
                operation,
                path,
                source,
            } => write!(f, "{operation} {}: {source}", path.display()),
            Self::StagingOccupied { path } => write!(
                f,
                "unrecognized checkpoint staging {} was preserved; explicit recovery is required",
                path.display()
            ),
            Self::WriterBusy { path } => write!(
                f,
                "another checkpoint publisher holds {}; retry later",
                path.display()
            ),
            Self::CleanupFailed {
                path,
                original,
                source,
            } => write!(
                f,
                "{original}; could not remove this attempt's staging {}: {source}",
                path.display()
            ),
            Self::PublishedButNotSynced { receipt, source } => write!(
                f,
                "checkpoint {} was replaced, but directory sync failed; durability is unconfirmed: {source}",
                receipt.path.display()
            ),
        }
    }
}
impl std::error::Error for StoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. }
            | Self::CleanupFailed { source, .. }
            | Self::PublishedButNotSynced { source, .. } => Some(source),
            _ => None,
        }
    }
}
fn io_error(operation: &'static str, path: &Path, source: io::Error) -> StoreError {
    StoreError::Io {
        operation,
        path: path.to_owned(),
        source,
    }
}
fn invalid_file(path: &Path, reason: &'static str) -> StoreError {
    StoreError::InvalidFile {
        path: path.to_owned(),
        reason,
    }
}
#[cfg(not(windows))]
fn sync_directory(path: &Path) -> io::Result<()> {
    File::open(path)?.sync_all()
}

// On Windows the file is flushed before publication and MoveFileExW uses
// MOVEFILE_WRITE_THROUGH. Directory metadata still has to resolve, but there
// is no unprivileged POSIX-style directory fsync on that platform.
#[cfg(windows)]
fn sync_directory(path: &Path) -> io::Result<()> {
    if fs::metadata(path)?.is_dir() {
        Ok(())
    } else {
        Err(io::ErrorKind::NotADirectory.into())
    }
}

#[derive(Clone, Debug)]
pub(crate) struct CheckpointFileStore {
    directory: PathBuf,
}
impl CheckpointFileStore {
    ///No path is taken from checkpoint bytes or a report ID. The caller supplies
    ///the dedicated trusted application directory; every slot name is generated.
    pub(crate) fn new(directory: PathBuf) -> Self {
        Self { directory }
    }
    pub(crate) fn path(&self, slot: CheckpointSlot) -> PathBuf {
        self.directory.join(slot.filename())
    }
    fn staging_path(&self, slot: CheckpointSlot) -> PathBuf {
        self.directory.join(slot.staging_filename())
    }
    pub(crate) fn load(&self, slot: CheckpointSlot) -> Result<Option<Vec<u8>>, StoreError> {
        let path = self.path(slot);
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(io_error("inspect checkpoint", &path, error)),
            Ok(metadata) if !metadata.file_type().is_file() => {
                return Err(invalid_file(&path, "not a regular file"));
            }
            Ok(_) => {}
        }
        read_container(&path).map(Some)
    }
    ///Publish already-validated COMPLETE payload bytes. This does not validate
    ///game content/graph compatibility, nor turn a partial state into a save.
    pub(crate) fn publish(
        &self,
        slot: CheckpointSlot,
        payload: &[u8],
    ) -> Result<WriteReceipt, StoreError> {
        self.publish_with_io(slot, payload, || Ok(()), sync_directory)
    }
    fn lock_path(&self, slot: CheckpointSlot) -> PathBuf {
        self.directory.join(format!(".{}.lock", slot.filename()))
    }
    fn acquire_lock(&self, slot: CheckpointSlot) -> Result<File, StoreError> {
        let path = self.lock_path(slot);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if !metadata.file_type().is_file() => {
                return Err(invalid_file(&path, "checkpoint lock is not a regular file"));
            }
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                return Err(io_error("inspect checkpoint lock", &path, error));
            }
            _ => {}
        }
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&path)
            .map_err(|e| io_error("open checkpoint lock", &path, e))?;
        match file.try_lock() {
            Ok(()) => {}
            Err(fs::TryLockError::WouldBlock) => return Err(StoreError::WriterBusy { path }),
            Err(fs::TryLockError::Error(error)) => {
                return Err(io_error("lock checkpoint publisher", &path, error));
            }
        }
        let size = file
            .metadata()
            .map_err(|e| io_error("stat checkpoint lock", &path, e))?
            .len();
        if size > LOCK_MARKER.len() as u64 {
            return Err(invalid_file(&path, "unrecognized checkpoint lock file"));
        }
        let mut marker = vec![0; size as usize];
        file.read_exact(&mut marker)
            .map_err(|e| io_error("read checkpoint lock", &path, e))?;
        if marker != LOCK_MARKER[..marker.len()] {
            return Err(invalid_file(&path, "unrecognized checkpoint lock marker"));
        }
        if marker.len() < LOCK_MARKER.len() {
            //An empty or recognized partial reserved marker covers a process
            //exit during lock initialization. Unknown bytes remain untouched.
            file.rewind()
                .and_then(|_| file.write_all(LOCK_MARKER))
                .and_then(|_| file.sync_all())
                .map_err(|e| io_error("initialize checkpoint lock", &path, e))?;
            sync_directory(&self.directory)
                .map_err(|e| io_error("sync checkpoint lock name", &self.directory, e))?;
        }
        //Dropping this handle releases the OS lock, including process exit.
        Ok(file)
    }
    ///Only call under this slot's advisory lock. A dead publisher's bounded v1
    ///staging is unacknowledged, so discard it rather than promote it over a
    ///known acknowledged save. Unknown/future/nonregular files stay untouched.
    fn recover_staging_locked(&self, slot: CheckpointSlot) -> Result<bool, StoreError> {
        let path = self.staging_path(slot);
        let metadata = match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(io_error("inspect interrupted checkpoint", &path, error)),
            Ok(metadata) => metadata,
        };
        if !metadata.file_type().is_file()
            || metadata.len() > (HEADER_BYTES + MAX_PAYLOAD_BYTES) as u64
        {
            return Err(StoreError::StagingOccupied { path });
        }
        let mut header = [0u8; HEADER_BYTES];
        let count = usize::try_from(metadata.len().min(HEADER_BYTES as u64))
            .map_err(|_| invalid_file(&path, "staging prefix exceeds host index"))?;
        let mut file =
            File::open(&path).map_err(|e| io_error("open interrupted checkpoint", &path, e))?;
        file.read_exact(&mut header[..count])
            .map_err(|e| io_error("read interrupted checkpoint prefix", &path, e))?;
        drop(file);
        //The empty create gap and a prefix of our v1 header are recognized only
        //at this reserved name in the private application namespace. An empty
        //user file must not be placed in an application-owned staging name.
        let magic_bytes = count.min(8);
        if header[..magic_bytes] != MAGIC[..magic_bytes] {
            return Err(StoreError::StagingOccupied { path });
        }
        if count > 8 {
            let version_bytes = (count - 8).min(4);
            if header[8..8 + version_bytes] != VERSION.to_le_bytes()[..version_bytes] {
                return Err(StoreError::StagingOccupied { path });
            }
        }
        if count >= 20 {
            let payload_bytes = u64::from_le_bytes(header[12..20].try_into().unwrap());
            if payload_bytes == 0
                || payload_bytes > MAX_PAYLOAD_BYTES as u64
                || metadata.len() > HEADER_BYTES as u64 + payload_bytes
            {
                return Err(StoreError::StagingOccupied { path });
            }
        }
        fs::remove_file(&path)
            .map_err(|e| io_error("discard interrupted checkpoint staging", &path, e))?;
        sync_directory(&self.directory)
            .map_err(|e| io_error("sync discarded staging name", &self.directory, e))?;
        Ok(true)
    }
    //Private I/O seams let the filesystem tests stop after a fully synced temp
    //and report a failed directory sync. Production always executes real sync.
    fn publish_with_io(
        &self,
        slot: CheckpointSlot,
        payload: &[u8],
        before_rename: impl FnOnce() -> io::Result<()>,
        sync_parent: impl FnOnce(&Path) -> io::Result<()>,
    ) -> Result<WriteReceipt, StoreError> {
        if payload.is_empty() {
            return Err(StoreError::InvalidPayload("empty complete checkpoint"));
        }
        if payload.len() > MAX_PAYLOAD_BYTES {
            return Err(StoreError::InvalidPayload("payload exceeds8MiB budget"));
        }
        //Never replace an unrelated/corrupt/version-incompatible file that just
        //happens to use our reserved basename. Reads do not delete it either.
        ensure_directory(&self.directory)?;
        let _lock = self.acquire_lock(slot)?;
        let _ = self.load(slot)?;
        let recovered_interrupted_staging = self.recover_staging_locked(slot)?;
        let target = self.path(slot);
        let stage = self.staging_path(slot);
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = match options.open(&stage) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                return Err(StoreError::StagingOccupied { path: stage });
            }
            Err(error) => return Err(io_error("create checkpoint staging", &stage, error)),
        };
        let mut guard = OwnedStaging {
            path: stage.clone(),
            armed: true,
        };
        let digest = *blake3::hash(payload).as_bytes();
        let receipt = WriteReceipt {
            slot,
            path: target.clone(),
            payload_bytes: payload.len() as u64,
            digest,
            recovered_interrupted_staging,
        };
        let mut header = [0u8; HEADER_BYTES];
        header[..8].copy_from_slice(&MAGIC);
        header[8..12].copy_from_slice(&VERSION.to_le_bytes());
        header[12..20].copy_from_slice(&receipt.payload_bytes.to_le_bytes());
        header[20..].copy_from_slice(&digest);
        let staged = file
            .write_all(&header)
            .and_then(|_| file.write_all(payload))
            .and_then(|_| file.sync_all());
        drop(file);
        if let Err(error) = staged {
            return Err(guard.abort(io_error("write/sync checkpoint staging", &stage, error)));
        }
        if let Err(error) = before_rename() {
            return Err(guard.abort(io_error("prepare checkpoint rename", &stage, error)));
        }
        if let Err(error) = crate::user_storage::publish(&stage, &target) {
            return Err(guard.abort(io_error("rename checkpoint staging", &target, error)));
        }
        guard.armed = false; //The staging name may now belong to a later writer.
        if let Err(source) = sync_parent(&self.directory) {
            return Err(StoreError::PublishedButNotSynced { receipt, source });
        }
        Ok(receipt)
    }
}
struct OwnedStaging {
    path: PathBuf,
    armed: bool,
}
impl OwnedStaging {
    fn abort(&mut self, original: StoreError) -> StoreError {
        match fs::remove_file(&self.path) {
            Ok(()) => {
                self.armed = false;
                original
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                self.armed = false;
                original
            }
            Err(source) => StoreError::CleanupFailed {
                path: self.path.clone(),
                original: Box::new(original),
                source,
            },
        }
    }
}
impl Drop for OwnedStaging {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

///Sync newly created directory entries too, rather than silently claiming that
///syncing only the final save directory makes an entire new hierarchy durable.
pub(crate) fn ensure_directory(directory: &Path) -> Result<(), StoreError> {
    let absolute = if directory.is_absolute() {
        directory.to_owned()
    } else {
        std::env::current_dir()
            .map_err(|e| io_error("resolve checkpoint directory", directory, e))?
            .join(directory)
    };
    let mut missing = Vec::new();
    let mut cursor = absolute.as_path();
    loop {
        match fs::metadata(cursor) {
            Ok(metadata) if metadata.is_dir() => break,
            Ok(_) => {
                return Err(invalid_file(
                    cursor,
                    "checkpoint directory ancestor is not a directory",
                ));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                missing.push(cursor.to_owned());
                cursor = cursor.parent().ok_or_else(|| {
                    invalid_file(cursor, "checkpoint directory has no existing ancestor")
                })?;
            }
            Err(error) => return Err(io_error("inspect checkpoint directory", cursor, error)),
        }
    }
    for path in missing.into_iter().rev() {
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        if let Err(error) = builder.create(&path) {
            if error.kind() != io::ErrorKind::AlreadyExists || !path.is_dir() {
                return Err(io_error("create checkpoint directory", &path, error));
            }
        }
        sync_directory(&path).map_err(|e| io_error("sync new checkpoint directory", &path, e))?;
        let parent = path
            .parent()
            .ok_or_else(|| invalid_file(&path, "new checkpoint directory has no parent"))?;
        sync_directory(parent)
            .map_err(|e| io_error("sync checkpoint directory parent", parent, e))?;
    }
    Ok(())
}
fn read_container(path: &Path) -> Result<Vec<u8>, StoreError> {
    let mut file = File::open(path).map_err(|e| io_error("open checkpoint", path, e))?;
    let metadata = file
        .metadata()
        .map_err(|e| io_error("stat checkpoint", path, e))?;
    if !metadata.is_file()
        || metadata.len() < HEADER_BYTES as u64
        || metadata.len() > (HEADER_BYTES + MAX_PAYLOAD_BYTES) as u64
    {
        return Err(invalid_file(
            path,
            "file size lies outside bounded container",
        ));
    }
    let mut header = [0u8; HEADER_BYTES];
    file.read_exact(&mut header)
        .map_err(|e| io_error("read checkpoint header", path, e))?;
    if header[..8] != MAGIC {
        return Err(invalid_file(path, "wrong container magic"));
    }
    let version = u32::from_le_bytes(header[8..12].try_into().unwrap());
    if version != VERSION {
        return Err(invalid_file(path, "unsupported container version"));
    }
    let bytes = u64::from_le_bytes(header[12..20].try_into().unwrap());
    if bytes == 0
        || bytes > MAX_PAYLOAD_BYTES as u64
        || metadata.len() != HEADER_BYTES as u64 + bytes
    {
        return Err(invalid_file(
            path,
            "payload length is invalid or does not match file size",
        ));
    }
    let length = usize::try_from(bytes)
        .map_err(|_| invalid_file(path, "payload length exceeds host index"))?;
    let mut payload = vec![0; length];
    file.read_exact(&mut payload)
        .map_err(|e| io_error("read checkpoint payload", path, e))?;
    let mut extra = [0u8; 1];
    if file
        .read(&mut extra)
        .map_err(|e| io_error("finish checkpoint read", path, e))?
        != 0
    {
        return Err(invalid_file(path, "checkpoint grew while reading"));
    }
    if blake3::hash(&payload).as_bytes() != &header[20..] {
        return Err(invalid_file(path, "payload checksum differs"));
    }
    Ok(payload)
}


