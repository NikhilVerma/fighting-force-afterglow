//! Bounded, polled checkpoint I/O. Accepted requests are FIFO; none are superseded.
//! A loaded payload is bytes ready for decoding, never an acknowledged world restore.
use super::checkpoint_file_store::{
    CheckpointFileStore, CheckpointSlot, MAX_PAYLOAD_BYTES, StoreError, WriteReceipt,
};
use std::{
    collections::VecDeque,
    io,
    sync::Arc,
    thread::{self, JoinHandle},
};

const CAPACITY: usize = 4;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RequestId(pub u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CaptureContext {
    pub tick: u64,
    pub epoch: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operation {
    Save,
    Load,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RequestInfo {
    pub id: RequestId,
    pub slot: CheckpointSlot,
    pub operation: Operation,
    pub context: CaptureContext,
}
#[derive(Debug)]
pub(crate) enum Outcome {
    /// Only emitted after the store's directory sync succeeded.
    Saved(WriteReceipt),
    Loaded(Option<Vec<u8>>),
    PublishedButNotSynced {
        receipt: WriteReceipt,
        source: io::Error,
    },
    Failed(StoreError),
    SpawnFailed(io::Error),
    /// A panic can occur after publication. Its publication status is unknown.
    WorkerPanicked,
}
#[derive(Debug)]
pub(crate) struct Completion {
    pub request: RequestInfo,
    pub outcome: Outcome,
}
impl Completion {
    /// Safe metadata for Telemetry::record_event; never includes checkpoint bytes.
    pub(crate) fn telemetry_detail(&self) -> String {
        let status = match &self.outcome {
            Outcome::Saved(r) => format!("saved bytes={}", r.payload_bytes),
            Outcome::Loaded(bytes) => format!(
                "bytes_ready present={} bytes={}",
                bytes.is_some(),
                bytes.as_ref().map_or(0, Vec::len)
            ),
            Outcome::PublishedButNotSynced { source, .. } => {
                format!("published_durability_unconfirmed error={source}")
            }
            Outcome::Failed(e) => format!("failed error={e}"),
            Outcome::SpawnFailed(e) => format!("spawn_failed error={e}"),
            Outcome::WorkerPanicked => "worker_panicked publication_unknown".into(),
        };
        format!(
            "request={} slot={:?} operation={:?} capture_tick={} capture_epoch={} {}",
            self.request.id.0,
            self.request.slot,
            self.request.operation,
            self.request.context.tick,
            self.request.context.epoch,
            status
        )
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SubmitError {
    ShuttingDown,
    Busy,
    InvalidPayload,
    IdExhausted,
}
struct Request {
    info: RequestInfo,
    bytes: Option<Arc<[u8]>>,
}
trait Backend: Send + Sync {
    fn save(&self, slot: CheckpointSlot, bytes: &[u8]) -> Result<WriteReceipt, StoreError>;
    fn load(&self, slot: CheckpointSlot) -> Result<Option<Vec<u8>>, StoreError>;
}
impl Backend for CheckpointFileStore {
    fn save(&self, slot: CheckpointSlot, bytes: &[u8]) -> Result<WriteReceipt, StoreError> {
        self.publish(slot, bytes)
    }
    fn load(&self, slot: CheckpointSlot) -> Result<Option<Vec<u8>>, StoreError> {
        self.load(slot)
    }
}
/// At most four outstanding requests total (queued, running, and undrained).
/// Drop does not join an unfinished filesystem operation. Normal application
/// shutdown must keep polling/draining until shutdown_complete(). Forced process
/// exit has no completion guarantee; the store recovers interrupted staging.
pub(crate) struct CheckpointIoWorker {
    backend: Arc<dyn Backend>,
    pending: VecDeque<Request>,
    active: Option<(RequestInfo, JoinHandle<Outcome>)>,
    completed: VecDeque<Completion>,
    next_id: u64,
    closing: bool,
}
impl CheckpointIoWorker {
    pub(crate) fn new(store: CheckpointFileStore) -> Self {
        Self::with_backend(Arc::new(store))
    }
    fn with_backend(backend: Arc<dyn Backend>) -> Self {
        Self {
            backend,
            pending: VecDeque::new(),
            active: None,
            completed: VecDeque::new(),
            next_id: 1,
            closing: false,
        }
    }
    /// Bytes must already represent one immutable, complete captured state.
    pub(crate) fn save(
        &mut self,
        slot: CheckpointSlot,
        context: CaptureContext,
        bytes: Arc<[u8]>,
    ) -> Result<RequestId, SubmitError> {
        if bytes.is_empty() || bytes.len() > MAX_PAYLOAD_BYTES {
            return Err(SubmitError::InvalidPayload);
        }
        self.submit(slot, context, Some(bytes))
    }
    pub(crate) fn load(
        &mut self,
        slot: CheckpointSlot,
        context: CaptureContext,
    ) -> Result<RequestId, SubmitError> {
        self.submit(slot, context, None)
    }
    fn submit(
        &mut self,
        slot: CheckpointSlot,
        context: CaptureContext,
        bytes: Option<Arc<[u8]>>,
    ) -> Result<RequestId, SubmitError> {
        if self.closing {
            return Err(SubmitError::ShuttingDown);
        }
        if self.outstanding() == CAPACITY {
            return Err(SubmitError::Busy);
        }
        let next = self
            .next_id
            .checked_add(1)
            .ok_or(SubmitError::IdExhausted)?;
        let id = RequestId(self.next_id);
        self.next_id = next;
        self.pending.push_back(Request {
            info: RequestInfo {
                id,
                slot,
                context,
                operation: if bytes.is_some() {
                    Operation::Save
                } else {
                    Operation::Load
                },
            },
            bytes,
        });
        Ok(id)
    }
    pub(crate) fn outstanding(&self) -> usize {
        self.pending.len() + self.completed.len() + usize::from(self.active.is_some())
    }
    /// Never waits for filesystem work. Join is used only after is_finished().
    pub(crate) fn poll(&mut self) {
        if self.active.as_ref().is_some_and(|(_, h)| h.is_finished()) {
            let (request, handle) = self.active.take().unwrap();
            self.completed.push_back(Completion {
                request,
                outcome: handle.join().unwrap_or(Outcome::WorkerPanicked),
            });
        }
        if self.active.is_some() {
            return;
        }
        let Some(request) = self.pending.pop_front() else {
            return;
        };
        let info = request.info;
        let backend = self.backend.clone();
        match thread::Builder::new()
            .name(format!("checkpoint-io-{}", info.id.0))
            .spawn(move || {
                let result = match request.bytes {
                    Some(bytes) => backend.save(info.slot, &bytes).map(Outcome::Saved),
                    None => backend.load(info.slot).map(Outcome::Loaded),
                };
                match result {
                    Ok(outcome) => outcome,
                    Err(StoreError::PublishedButNotSynced { receipt, source }) => {
                        Outcome::PublishedButNotSynced { receipt, source }
                    }
                    Err(e) => Outcome::Failed(e),
                }
            }) {
            Ok(handle) => self.active = Some((info, handle)),
            Err(e) => self.completed.push_back(Completion {
                request: info,
                outcome: Outcome::SpawnFailed(e),
            }),
        }
    }
    pub(crate) fn pop_completion(&mut self) -> Option<Completion> {
        self.completed.pop_front()
    }
    /// Reject new work, but finish every already accepted request in FIFO order.
    pub(crate) fn begin_shutdown(&mut self) {
        self.closing = true;
    }
    pub(crate) fn shutdown_complete(&self) -> bool {
        self.closing && self.outstanding() == 0
    }
}


