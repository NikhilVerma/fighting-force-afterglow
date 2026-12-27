//!F5/F9/F8 own request/receipt state. Disk bytes never imply a restored World.
use super::*;
use super::checkpoint_file_store::{CheckpointFileStore,CheckpointSlot,IssueSlot,ISSUE_SLOT_COUNT,MAX_PAYLOAD_BYTES};
use super::checkpoint_io_resource::CheckpointIo;
use super::checkpoint_io_worker::{CheckpointIoWorker,CaptureContext,Outcome,RequestId,SubmitError};
use super::checkpoint_wire::GameSnapshotWire;
use serde::{Serialize,Deserialize};
use std::{collections::{BTreeMap,BTreeSet,VecDeque},path::{Path,PathBuf},sync::Arc,time::{SystemTime,UNIX_EPOCH}};

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
enum CaptureKind{Quick,Issue{id:String}}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Metadata{sequence:u64,created_ms:u64,tick:u64,epoch:u64,stage:String,phase:GamePhase,effective_phase:GamePhase,snapshot_bytes:u64,capture:CaptureKind}
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct DiskCheckpoint{version:u32,metadata:Metadata,snapshot:GameSnapshotWire}
impl DiskCheckpoint{
    fn validate(&self,slot:CheckpointSlot)->Result<(),String>{
        if self.version!=1||self.metadata.sequence==0||self.metadata.tick!=self.snapshot.run.ticks||self.metadata.phase!=self.snapshot.phase||self.metadata.effective_phase!=self.snapshot.pending_phase.unwrap_or(self.snapshot.phase){return Err("Checkpoint metadata is incompatible".into())}
        let descriptor=self.snapshot.stage_entry.as_ref().ok_or("Checkpoint source descriptor is missing")?;
        if descriptor.stage_name()!=self.metadata.stage{return Err("Checkpoint stage metadata differs from its body".into())}
        let body_size=u64::try_from(serde_json::to_vec(&self.snapshot).map_err(|_|"Checkpoint body serialization rejected")?.len()).map_err(|_|"Checkpoint body size exceeds format")?;
        if body_size!=self.metadata.snapshot_bytes||body_size==0||body_size>MAX_PAYLOAD_BYTES as u64{return Err("Checkpoint body size differs from metadata".into())}
        crate::stage_catalog::StageId::parse(&self.metadata.stage)?;
        match(&self.metadata.capture,slot){
            (CaptureKind::Quick,CheckpointSlot::Quick) if self.snapshot.partner.is_none()=>{},
            (CaptureKind::Quick,CheckpointSlot::LocalQuick) if self.snapshot.partner.is_some()=>{},
            (CaptureKind::Issue{id},CheckpointSlot::Issue(_))=>validate_issue_id(id)?,
            _=>return Err("Checkpoint slot metadata does not match".into()),
        }
        self.snapshot.validate_format_and_ids()
    }
}
fn validate_issue_id(id:&str)->Result<(),String>{
    if id.is_empty()||id.len()>160||!id.bytes().all(|c|c.is_ascii_alphanumeric()||matches!(c,b'-'|b'_')){return Err("Issue ID must be1..160 letters, digits, hyphens or underscores".into())}Ok(())
}
#[derive(Clone)]struct IssueEntry{index:u8,metadata:Metadata}
enum Purpose{Scan(u8),Save(CaptureRequestId,Metadata),Load{expected_issue:Option<String>}}

const CAPTURE_INBOX_CAPACITY: usize = 4;
const TERMINAL_RECEIPT_CAPACITY: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub(crate) struct CaptureRequestId(u64);

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct CapturePoint {
    pub(crate) created_ms: u64,
    pub(crate) tick: u64,
    pub(crate) epoch: u64,
    pub(crate) stage: Option<String>,
    pub(crate) phase: Option<GamePhase>,
    pub(crate) effective_phase: Option<GamePhase>,
    pub(crate) frame: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CaptureState {
    PendingCapture,
    Captured,
    Queued,
    Persisted,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct CaptureReceipt {
    pub(crate) capture_request_id: CaptureRequestId,
    capture: CaptureKind,
    pub(crate) requested: CapturePoint,
    pub(crate) captured: Option<CapturePoint>,
    pub(crate) write_request_id: Option<u64>,
    pub(crate) state: CaptureState,
    pub(crate) error: Option<String>,
}
impl CaptureReceipt {
    pub(crate) fn is_terminal(&self) -> bool {
        matches!(self.state, CaptureState::Persisted | CaptureState::Failed)
    }
}
struct CaptureRequest {
    id: CaptureRequestId,
    slot: CheckpointSlot,
    kind: CaptureKind,
}
struct CapturedPayload {
    id: CaptureRequestId,
    slot: CheckpointSlot,
    metadata: Metadata,
    context: CaptureContext,
    bytes: Arc<[u8]>,
}

#[derive(Resource)]
pub(crate) struct CheckpointController{
    pending:BTreeMap<u64,Purpose>,issues:Vec<IssueEntry>,reserved:BTreeSet<u8>,scan_next:u8,scan_inflight:bool,
    sequence:u64,active_restore:Option<RestoreTicket>,ready:Option<ReadyRestore>,phase_receipt:Option<(RestoreTicket,super::checkpoint_restore::RestoreReceipt)>,closing:bool,exit_sent:bool,
    unavailable:Option<String>,
    next_capture: u64,
    capture_inbox: VecDeque<CaptureRequest>,
    prepared_payloads: VecDeque<CapturedPayload>,
    capture_receipts: BTreeMap<CaptureRequestId, CaptureReceipt>,
    terminal_receipts: VecDeque<CaptureRequestId>,
    worker_closing: bool,
}
///Read-only menu data; report IDs stay metadata, never caller-selected paths.
pub(crate) struct IssueCheckpointSummary {
    pub(crate) id: String,
    pub(crate) stage: String,
    pub(crate) tick: u64,
}
impl CheckpointController {
    pub(crate) fn issue_checkpoints(&self) -> Vec<IssueCheckpointSummary> {
        let mut entries = self.issues.iter().collect::<Vec<_>>();
        entries.sort_by_key(|entry|std::cmp::Reverse(entry.metadata.sequence));
        entries.into_iter().filter_map(|entry|match &entry.metadata.capture {
            CaptureKind::Issue{id}=>Some(IssueCheckpointSummary{id:id.clone(),stage:entry.metadata.stage.clone(),tick:entry.metadata.tick}),
            CaptureKind::Quick=>None,
        }).collect()
    }
    pub(crate) fn can_restore_issues(&self) -> bool {
        self.unavailable.is_none() && !self.closing && self.scan_next==ISSUE_SLOT_COUNT
            && !self.scan_inflight && self.pending.is_empty() && self.active_restore.is_none()
            && self.capture_inbox.is_empty() && self.prepared_payloads.is_empty()
    }
}
impl Default for CheckpointController{
    fn default()->Self{Self{pending:BTreeMap::new(),issues:Vec::new(),reserved:BTreeSet::new(),scan_next:0,scan_inflight:false,sequence:0,active_restore:None,ready:None,phase_receipt:None,closing:false,exit_sent:false,unavailable:None,next_capture:0,capture_inbox:VecDeque::new(),prepared_payloads:VecDeque::new(),capture_receipts:BTreeMap::new(),terminal_receipts:VecDeque::new(),worker_closing:false}}
}
#[derive(Resource,Default,Clone,Copy)]
pub(crate) struct RestoreSupport{pub(crate) ordinary:bool,pub(crate) terminal:bool,pub(crate) finale:bool,pub(crate) campaign_scene:bool}
///The final transaction owns commit acknowledgement. Register support only once
///its complete accepted-domain/audio/phase/view path is installed.
impl RestoreSupport{
    fn accepts(self,wire:&GameSnapshotWire)->bool{
        if wire.campaign_scene.get().is_some(){self.campaign_scene}else if wire.finale.is_some(){self.finale}else{match wire.pending_phase.unwrap_or(wire.phase){GamePhase::Playing|GamePhase::Paused=>self.ordinary,GamePhase::Lost|GamePhase::Cleared=>self.terminal,_=>false}}
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct RestoreTicket{request:u64,request_epoch:u64}
pub(crate) struct ReadyRestore{pub(crate) ticket:RestoreTicket,pub(crate) wire:GameSnapshotWire,pub(crate) captured_tick:u64}
///Create only AFTER accepted canonical/projection/phase publication is complete.
pub(crate) struct CommittedRestore{tick:u64}
impl CommittedRestore{pub(crate) fn after_commit(tick:u64)->Self{Self{tick}}}
#[derive(Clone,Copy,Debug)]
pub(crate) enum RestoreRejection{Unsupported,Incompatible,SourceUnavailable,AdmissionFailed,Cancelled}
#[derive(SystemSet,Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub(crate) enum CheckpointControllerSet{Poll,Restore}
pub struct CheckpointControllerPlugin;
impl Plugin for CheckpointControllerPlugin{
    fn build(&self,app:&mut App){install_controller(app,private_directory());}
}
//One registration path: production uses its trusted user directory; focused
//receipt checks supply an isolated owned store without changing HOME.
fn install_controller(app:&mut App,directory:Result<PathBuf,String>){
        let mut controller=CheckpointController::default();
        match directory{Ok(path)=>{app.insert_resource(CheckpointIo(CheckpointIoWorker::new(CheckpointFileStore::new(path))));},Err(reason)=>controller.unavailable=Some(reason)}
        app.insert_resource(controller).init_resource::<RestoreSupport>()
            .add_message::<bevy::window::WindowCloseRequested>()
            .configure_sets(PostUpdate,(CheckpointControllerSet::Poll,CheckpointControllerSet::Restore).chain())
            .add_systems(PreUpdate,window_quit)
            .add_systems(Last,drain_normal_exit_requests)
            .add_systems(PostUpdate,poll.in_set(CheckpointControllerSet::Poll))
            .add_systems(PostUpdate,drive_restore.in_set(CheckpointControllerSet::Restore))
            .add_systems(bevy::state::state::StateTransition,acknowledge_phase.in_set(crate::post_game_host::CheckpointFinalizeSet::Receipt));

}

#[cfg(windows)]
fn private_directory() -> Result<PathBuf, String> {
    private_application_directory(&crate::user_storage::windows_directory()?)
}
#[cfg(not(windows))]
fn private_directory()->Result<PathBuf,String>{
    let home=std::env::var_os("HOME").map(PathBuf::from).ok_or("Private checkpoint directory needs the current user's home")?;
    private_directory_at(&home)
}
#[cfg(any(not(windows), test))]
fn private_directory_at(home:&Path)->Result<PathBuf,String>{
    if !home.is_absolute()||!home.is_dir(){return Err("Private checkpoint home is not an absolute directory".into())}
    //No path comes from report IDs, loaded bytes, current directory or game data.
    let app=home.join("Library/Application Support/Fighting Force Remaster");
    for path in [home.join("Library"),home.join("Library/Application Support")] {
        if let Ok(metadata)=std::fs::symlink_metadata(&path){if !metadata.file_type().is_dir(){return Err("Private checkpoint directory is not a real directory".into())}}
    }
    private_application_directory(&app)
}
fn private_application_directory(app: &Path) -> Result<PathBuf, String> {
    if !app.is_absolute() {
        return Err("Checkpoint storage needs an absolute application directory".into());
    }
    let directory=app.join("checkpoints");
    for path in [app, directory.as_path()]{
        if let Ok(metadata)=std::fs::symlink_metadata(&path){if !metadata.file_type().is_dir(){return Err("Private checkpoint directory is not a real directory".into())}}
    }
    //Reuse the store's durable hierarchy creation, including parent fsyncs;
    //precreating with create_dir_all would hide unsynced ancestor entries.
    super::checkpoint_file_store::ensure_directory(&directory).map_err(|_|"Could not prepare durable private checkpoint directory")?;
    #[cfg(unix)]{use std::os::unix::fs::PermissionsExt;std::fs::set_permissions(&directory,std::fs::Permissions::from_mode(0o700)).map_err(|_|"Could not protect private checkpoint directory")?;}
    Ok(directory)
}
fn context(world:&World)->CaptureContext{CaptureContext{tick:world.get_resource::<StageRun>().map_or(0,|r|r.ticks),epoch:world.get_resource::<Telemetry>().map_or(0,|t|t.ordinary_decision_epoch())}}
fn status(world:&mut World,text:String){world.init_resource::<QuickSave>();world.resource_mut::<QuickSave>().status=text;}
fn bounded_error(error:&str)->String{error.chars().take(1024).map(|c|if c.is_control(){' '}else{c}).collect()}
fn event(world:&mut World,kind:&str,detail:&str){let tick=context(world).tick;if let Some(mut t)=world.get_resource_mut::<Telemetry>(){t.record_event(tick,kind,detail);}}
fn available(world:&World)->Result<(),String>{
    let c=world.get_resource::<CheckpointController>().ok_or("Persistent checkpoints are unavailable in this session")?;
    if let Some(reason)=&c.unavailable{return Err(reason.clone())}
    if c.closing{return Err("Checkpoint I/O is draining before quit".into())}
    if !world.contains_resource::<CheckpointIo>(){return Err("Checkpoint I/O is unavailable".into())}Ok(())
}
pub(crate) fn timestamp_ms() -> u64 {
    u64::try_from(SystemTime::now().duration_since(UNIX_EPOCH)
        .unwrap_or_default().as_millis()).unwrap_or(u64::MAX)
}

pub(crate) fn capture_point(world: &World) -> CapturePoint {
    let ctx = context(world);
    let phase = world.get_resource::<State<GamePhase>>().map(|state| *state.get());
    let pending_phase = world.get_resource::<NextState<GamePhase>>().and_then(|next| match next {
        NextState::Pending(next) | NextState::PendingIfDifferent(next) => Some(*next),
        NextState::Unchanged => None,
    });
    CapturePoint {
        created_ms: timestamp_ms(),
        tick: ctx.tick,
        epoch: ctx.epoch,
        stage: world.get_resource::<crate::content::StageBlueprint>()
            .map(|stage| stage.stage_id.as_str().to_owned()),
        phase,
        effective_phase: pending_phase.or(phase),
        frame: world.get_resource::<bevy::diagnostic::FrameCount>().map(|frame| frame.0),
    }
}

pub(crate) fn capture_receipt(world: &World, id: CaptureRequestId) -> Option<&CaptureReceipt> {
    world.get_resource::<CheckpointController>()?.capture_receipts.get(&id)
}

enum CaptureReadiness {
    Ready,
    Deferred(&'static str),
    Rejected(String),
}

fn capture_readiness(world: &World) -> CaptureReadiness {
    let controller = world.resource::<CheckpointController>();
    if controller.active_restore.is_some()
        || controller.pending.values().any(|purpose| matches!(purpose, Purpose::Load { .. }))
    {
        return CaptureReadiness::Deferred("checkpoint restore is completing");
    }
    use crate::campaign_scene_host::{CampaignSceneHost, HostPhase};
    if let Some(host) = world.get_resource::<CampaignSceneHost>() {
        // Activation, advancement and handoff all stop once this owner fails.
        if let Some(error) = &host.error {
            return CaptureReadiness::Rejected(format!("Campaign scene stopped: {error}"));
        }
        match host.phase {
            HostPhase::Prepared => return CaptureReadiness::Deferred("campaign scene is preparing"),
            HostPhase::AwaitStagePublished => return CaptureReadiness::Deferred("destination stage publication is pending"),
            HostPhase::Playing => {}
        }
    }
    if crate::stage_entry::checkpoint_capture_ready(world).is_err() {
        return CaptureReadiness::Deferred("stage entry is still being published");
    }
    if crate::finale_host::checkpoint_capture_ready(world).is_err()
        || world.contains_resource::<crate::post_game_host::PendingCheckpointRestore>()
    {
        return CaptureReadiness::Deferred("checkpoint restore is still being published");
    }
    if world.get_resource::<crate::game::enemy_fire::PendingShots>().is_some_and(|q| !q.0.is_empty())
        || world.get_resource::<crate::player_jump::SpecialMotionContacts>().is_some_and(|q| !q.0.is_empty())
    {
        return CaptureReadiness::Deferred("queued simulation work is pending");
    }
    CaptureReadiness::Ready
}

fn slot_for_issue(controller: &CheckpointController, id: &str) -> Result<CheckpointSlot, String> {
    validate_issue_id(id)?;
    if controller.scan_next < ISSUE_SLOT_COUNT || controller.scan_inflight {
        return Err("Issue checkpoint archive is still opening; report context is still available".into());
    }
    let existing = controller.issues.iter()
        .find(|entry| matches!(&entry.metadata.capture, CaptureKind::Issue { id: old } if old == id))
        .map(|entry| entry.index);
    let candidate = existing.or_else(|| {
        (0..ISSUE_SLOT_COUNT).filter(|index| !controller.reserved.contains(index))
            .min_by_key(|index| controller.issues.iter().find(|entry| entry.index == *index)
                .map_or(0, |entry| entry.metadata.sequence))
    }).ok_or("Issue checkpoint slots are busy")?;
    if controller.reserved.contains(&candidate) {
        return Err("Issue checkpoint slot is busy".into());
    }
    Ok(CheckpointSlot::Issue(IssueSlot::new(candidate).expect("bounded issue index")))
}

fn quick_slot(world: &World) -> CheckpointSlot {
    if world.get_resource::<crate::game::player_session::SessionPlayers>().is_some_and(|s| s.count() == 2) {
        CheckpointSlot::LocalQuick
    } else {
        CheckpointSlot::Quick
    }
}

fn submit_save(world: &mut World, kind: CaptureKind) -> Result<CaptureRequestId, String> {
    available(world)?;
    let controller = world.resource::<CheckpointController>();
    if controller.capture_inbox.len() + controller.prepared_payloads.len() >= CAPTURE_INBOX_CAPACITY {
        return Err("Checkpoint capture queue is full".into());
    }
    if let CaptureKind::Issue { id } = &kind {
        // A repeated report ID must not reserve a second slot before the first publishes.
        let same_issue = |candidate: &CaptureKind| matches!(candidate, CaptureKind::Issue { id: other } if id == other);
        if controller.capture_inbox.iter().any(|request| same_issue(&request.kind))
            || controller.prepared_payloads.iter().any(|payload| same_issue(&payload.metadata.capture))
            || controller.pending.values().any(|purpose| matches!(purpose, Purpose::Save(_, metadata) if same_issue(&metadata.capture)))
        {
            return Err("This issue checkpoint is already pending".into());
        }
    }
    let slot = match &kind {
        CaptureKind::Quick => quick_slot(world),
        CaptureKind::Issue { id } => slot_for_issue(controller, id)?,
    };
    let id = CaptureRequestId(controller.next_capture.checked_add(1).ok_or("Capture request IDs exhausted")?);
    let requested = capture_point(world);
    let mut controller = world.resource_mut::<CheckpointController>();
    controller.next_capture = id.0;
    if let CheckpointSlot::Issue(slot) = slot {
        controller.reserved.insert(slot.index());
    }
    controller.capture_receipts.insert(id, CaptureReceipt {
        capture_request_id: id,
        capture: kind.clone(),
        requested,
        captured: None,
        write_request_id: None,
        state: CaptureState::PendingCapture,
        error: None,
    });
    controller.capture_inbox.push_back(CaptureRequest { id, slot, kind });
    status(world, format!("CAPTURE REQUESTED — capture {}", id.0));
    event(world, "checkpoint_capture_requested", &format!("capture={}", id.0));
    advance_captures(world);
    Ok(id)
}

fn encode_capture(
    world: &World,
    request: &CaptureRequest,
    captured: &CapturePoint,
    sequence: u64,
) -> Result<CapturedPayload, String> {
    // The worker receives an immutable copy of the complete v1 disk envelope.
    let wire = GameSnapshotWire::capture(world)?;
    let metadata = Metadata {
        sequence,
        created_ms: captured.created_ms,
        tick: wire.run.ticks,
        epoch: captured.epoch,
        stage: captured.stage.clone().ok_or("Checkpoint has no stage")?,
        phase: wire.phase,
        effective_phase: wire.pending_phase.unwrap_or(wire.phase),
        snapshot_bytes: u64::try_from(serde_json::to_vec(&wire)
            .map_err(|_| "Checkpoint body serialization failed")?.len())
            .map_err(|_| "Checkpoint body size exceeds format")?,
        capture: request.kind.clone(),
    };
    let disk = DiskCheckpoint { version: 1, metadata: metadata.clone(), snapshot: wire };
    disk.validate(request.slot)?;
    let bytes = serde_json::to_vec(&disk).map_err(|_| "Checkpoint serialization failed")?;
    if bytes.len() > MAX_PAYLOAD_BYTES {
        return Err("Complete checkpoint exceeds the disk limit".into());
    }
    let context = CaptureContext { tick: metadata.tick, epoch: metadata.epoch };
    Ok(CapturedPayload { id: request.id, slot: request.slot, metadata, context, bytes: Arc::from(bytes) })
}

fn finish_capture(world: &mut World, id: CaptureRequestId, slot: CheckpointSlot, error: Option<String>) {
    let mut controller = world.resource_mut::<CheckpointController>();
    if let CheckpointSlot::Issue(slot) = slot {
        controller.reserved.remove(&slot.index());
    }
    let receipt = controller.capture_receipts.get_mut(&id).expect("accepted capture owns receipt");
    receipt.state = if error.is_some() { CaptureState::Failed } else { CaptureState::Persisted };
    receipt.error = error.as_deref().map(bounded_error);
    controller.terminal_receipts.push_back(id);
    if controller.terminal_receipts.len() > TERMINAL_RECEIPT_CAPACITY {
        let oldest = controller.terminal_receipts.pop_front().expect("history is nonempty");
        controller.capture_receipts.remove(&oldest);
    }
    if let Some(error) = error {
        let error = bounded_error(&error);
        status(world, format!("SAVE FAILED: {error}"));
        event(world, "checkpoint_capture_failed", &format!("capture={} error={error}", id.0));
    } else {
        event(world, "checkpoint_capture_persisted", &format!("capture={}", id.0));
    }
}

fn advance_captures(world: &mut World) {
    let closing = world.resource::<CheckpointController>().closing;
    if !world.resource::<CheckpointController>().capture_inbox.is_empty() {
        let readiness = capture_readiness(world);
        let failure = match readiness {
            CaptureReadiness::Deferred(_) if !closing => None,
            CaptureReadiness::Deferred(reason) => Some(format!("Quit before checkpoint capture: {reason}")),
            CaptureReadiness::Rejected(reason) => Some(reason),
            CaptureReadiness::Ready => {
                capture_ready_requests(world);
                None
            }
        };
        if let Some(error) = failure {
            let requests = std::mem::take(&mut world.resource_mut::<CheckpointController>().capture_inbox);
            for request in requests {
                finish_capture(world, request.id, request.slot, Some(error.clone()));
            }
        }
    }
    submit_captured_payloads(world);
    let controller = world.resource::<CheckpointController>();
    if closing && !controller.worker_closing && controller.prepared_payloads.is_empty()
        && controller.capture_inbox.is_empty()
    {
        world.resource_mut::<CheckpointIo>().begin_shutdown();
        world.resource_mut::<CheckpointController>().worker_closing = true;
    }
}

fn capture_ready_requests(world: &mut World) {
    loop {
        let request = world.resource_mut::<CheckpointController>().capture_inbox.pop_front();
        let Some(request) = request else { break };
        let captured = capture_point(world);
        let result = world.resource::<CheckpointController>().sequence.checked_add(1)
            .ok_or_else(|| "Checkpoint sequence exhausted".to_owned())
            .and_then(|sequence| encode_capture(world, &request, &captured, sequence));
        match result {
            Ok(payload) => {
                let tick = captured.tick;
                let mut controller = world.resource_mut::<CheckpointController>();
                controller.sequence = payload.metadata.sequence;
                let receipt = controller.capture_receipts.get_mut(&request.id)
                    .expect("accepted capture owns receipt");
                receipt.captured = Some(captured);
                receipt.state = CaptureState::Captured;
                controller.prepared_payloads.push_back(payload);
                status(world, format!("CAPTURED TICK {tick} — waiting for disk"));
                event(world, "checkpoint_capture_completed", &format!("capture={}", request.id.0));
            }
            Err(error) => finish_capture(world, request.id, request.slot, Some(error)),
        }
    }
}

fn submit_captured_payloads(world: &mut World) {
    loop {
        let payload = world.resource_mut::<CheckpointController>().prepared_payloads.pop_front();
        let Some(payload) = payload else { break };
        let result = world.resource_mut::<CheckpointIo>()
            .save(payload.slot, payload.context, Arc::clone(&payload.bytes));
        match result {
            Ok(RequestId(write_id)) => {
                let mut controller = world.resource_mut::<CheckpointController>();
                let receipt = controller.capture_receipts.get_mut(&payload.id)
                    .expect("accepted capture owns receipt");
                receipt.state = CaptureState::Queued;
                receipt.write_request_id = Some(write_id);
                controller.pending.insert(write_id, Purpose::Save(payload.id, payload.metadata));
                status(world, format!("SAVING TICK {} — request {write_id}", payload.context.tick));
                event(world, "checkpoint_save_queued", &format!(
                    "capture={} request={write_id} tick={} epoch={}", payload.id.0,
                    payload.context.tick, payload.context.epoch));
            }
            Err(SubmitError::Busy) => {
                world.resource_mut::<CheckpointController>().prepared_payloads.push_front(payload);
                break;
            }
            Err(error) => finish_capture(world, payload.id, payload.slot,
                Some(format!("Checkpoint queue rejected request: {error:?}"))),
        }
    }
}

pub(crate) fn request_quick_save(world: &mut World) -> Result<CaptureRequestId, String> {
    submit_save(world, CaptureKind::Quick)
}
pub(crate) fn request_issue_checkpoint(world: &mut World, id: &str) -> Result<CaptureRequestId, String> {
    submit_save(world, CaptureKind::Issue { id: id.to_owned() })
}
fn submit_load(world:&mut World,slot:CheckpointSlot,expected_issue:Option<String>)->Result<u64,String>{
    available(world)?;
    let c=world.resource::<CheckpointController>();if c.active_restore.is_some()||c.pending.values().any(|p|matches!(p,Purpose::Load{..})){return Err("A checkpoint load is already pending".into())}
    if !c.capture_inbox.is_empty() || !c.prepared_payloads.is_empty() {
        return Err("A checkpoint capture is still waiting to write; try loading again afterward".into());
    }
    let support=world.get_resource::<RestoreSupport>().copied().unwrap_or_default();if !support.ordinary&&!support.terminal&&!support.finale&&!support.campaign_scene{return Err("Loading is not enabled yet; the saved checkpoint is retained".into())}
    let ctx=context(world);let id=world.resource_mut::<CheckpointIo>().load(slot,ctx).map_err(|e|format!("Checkpoint queue rejected load: {e:?}"))?;
    world.resource_mut::<CheckpointController>().pending.insert(id.0,Purpose::Load{expected_issue});
    status(world,format!("READING CHECKPOINT — request {}",id.0));event(world,"checkpoint_load_queued",&format!("request={} epoch={}",id.0,ctx.epoch));Ok(id.0)
}
pub(crate) fn request_quick_load(world:&mut World)->Result<u64,String>{submit_load(world,quick_slot(world),None)}
pub(crate) fn request_issue_restore(world:&mut World,id:&str)->Result<u64,String>{
    validate_issue_id(id)?;available(world)?;
    let index=world.resource::<CheckpointController>().issues.iter().find(|e|matches!(&e.metadata.capture,CaptureKind::Issue{id:old}if old==id)).map(|e|e.index).ok_or("Issue checkpoint ID is not retained on disk")?;
    submit_load(world,CheckpointSlot::Issue(IssueSlot::new(index).expect("scanned bounded issue index")),Some(id.to_owned()))
}
pub(crate) fn take_ready_restore(world:&mut World)->Option<ReadyRestore>{world.get_resource_mut::<CheckpointController>()?.ready.take()}
pub(crate) fn finish_restore(world:&mut World,ticket:RestoreTicket,result:Result<CommittedRestore,RestoreRejection>)->Result<(),String>{
    let c=world.get_resource_mut::<CheckpointController>().ok_or("Checkpoint controller absent")?;
    if c.active_restore!=Some(ticket){return Err("Checkpoint acknowledgement has no matching active transaction".into())}
    world.resource_mut::<CheckpointController>().active_restore=None;
    match result{
        Ok(committed)=>{if let Some(mut telemetry)=world.get_resource_mut::<Telemetry>(){telemetry.begin_ordinary_decision_epoch(committed.tick,"disk_checkpoint_committed");}
            status(world,format!("LOADED TICK {}",committed.tick));world.resource_mut::<QuickSave>().smoke_loaded=true;
            event(world,"checkpoint_restore_committed",&format!("request={} restored_tick={}",ticket.request,committed.tick));},
        Err(reason)=>{status(world,format!("LOAD REJECTED: {reason:?}; saved checkpoint retained"));event(world,"checkpoint_restore_rejected",&format!("request={} reason={reason:?}",ticket.request));},
    }Ok(())
}
//The concrete root transaction is the sole restore implementation. Bytes ready
//are not success; deferred phase acknowledgement precedes the next fixed tick.
fn drive_restore(world:&mut World){
    let Some(ready)=take_ready_restore(world)else{return};
    if context(world).epoch!=ready.ticket.request_epoch{finish_restore(world,ready.ticket,Err(RestoreRejection::Cancelled)).expect("driver owns active restore ticket");return}
    let bytes=match serde_json::to_vec(&ready.wire){Ok(bytes)=>bytes,Err(_)=>{finish_restore(world,ready.ticket,Err(RestoreRejection::Incompatible)).expect("driver owns active restore ticket");return}};
    world.flush();
    match super::checkpoint_restore::PreparedCheckpointRestore::prepare(world,&bytes){
        Ok(prepared)=>{let receipt=prepared.publish(world);world.resource_mut::<CheckpointController>().phase_receipt=Some((ready.ticket,receipt));status(world,"RESTORING CHECKPOINT PHASE…".into());},
        Err(error)=>{event(world,"checkpoint_restore_admission_failed",&format!("request={} captured_tick={} error={}",ready.ticket.request,ready.captured_tick,bounded_error(&error)));finish_restore(world,ready.ticket,Err(RestoreRejection::AdmissionFailed)).expect("driver owns active restore ticket");},
    }
}
fn acknowledge_phase(world:&mut World){
    let receipt=world.get_resource::<CheckpointController>().and_then(|c|c.phase_receipt);
    if let Some((ticket,receipt))=receipt{if receipt.finished(world){world.resource_mut::<CheckpointController>().phase_receipt=None;let result=if context(world).epoch==ticket.request_epoch{Ok(CommittedRestore::after_commit(receipt.tick))}else{Err(RestoreRejection::Cancelled)};finish_restore(world,ticket,result).expect("phase receipt owns active restore ticket");}}
}
fn decode(bytes:&[u8],slot:CheckpointSlot)->Result<DiskCheckpoint,String>{
    if bytes.len()>MAX_PAYLOAD_BYTES{return Err("Checkpoint exceeds size limit".into())}
    let disk:DiskCheckpoint=serde_json::from_slice(bytes).map_err(|_|"Checkpoint format rejected")?;disk.validate(slot)?;Ok(disk)
}
fn completion(world:&mut World,completed:super::checkpoint_io_worker::Completion){
    let purpose=world.resource_mut::<CheckpointController>().pending.remove(&completed.request.id.0);
    //Only safe worker metadata is logged; never serialize wire/state to telemetry.
    event(world,"checkpoint_io_receipt",&completed.telemetry_detail());
    match purpose{
        Some(Purpose::Scan(index))=>{
            let mut found=None;
            if let Outcome::Loaded(Some(bytes))=&completed.outcome{if let Ok(disk)=decode(bytes,completed.request.slot){found=Some(disk.metadata);}}
            let mut c=world.resource_mut::<CheckpointController>();c.scan_inflight=false;
            if let Some(metadata)=found{
                c.sequence=c.sequence.max(metadata.sequence);
                //A copied/older duplicate cannot make an ID select an arbitrary
                //slot. Keep its newest metadata without deleting either file.
                let existing=c.issues.iter().find(|e|matches!((&e.metadata.capture,&metadata.capture),(CaptureKind::Issue{id:a},CaptureKind::Issue{id:b})if a==b));
                let keep=existing.is_none_or(|e|e.metadata.sequence<metadata.sequence);
                if keep{c.issues.retain(|e|e.index!=index&&!matches!((&e.metadata.capture,&metadata.capture),(CaptureKind::Issue{id:a},CaptureKind::Issue{id:b})if a==b));c.issues.push(IssueEntry{index,metadata});}
            }
        },
        Some(Purpose::Save(capture_id,metadata))=>{
            let index=match completed.request.slot{CheckpointSlot::Issue(slot)=>Some(slot.index()),_=>None};
            let failure = (!matches!(&completed.outcome, Outcome::Saved(_)))
                .then(|| completed.telemetry_detail());
            finish_capture(world, capture_id, completed.request.slot, failure);
            match completed.outcome{
                Outcome::Saved(_)=>{if let Some(index)=index{let mut c=world.resource_mut::<CheckpointController>();c.issues.retain(|e|e.index!=index);c.issues.push(IssueEntry{index,metadata:metadata.clone()});}
                    status(world,format!("SAVED STAGE {} TICK {}",metadata.stage,metadata.tick));},
                Outcome::PublishedButNotSynced{..}=>{
                    //Publication is known to have replaced the old ID even
                    //though durability is unconfirmed. Never advertise old ID.
                    if let Some(index)=index{let mut c=world.resource_mut::<CheckpointController>();c.issues.retain(|e|e.index!=index);c.issues.push(IssueEntry{index,metadata:metadata.clone()});}
                    status(world,"CHECKPOINT REPLACED; durability unconfirmed — do not rely on this save".into());},
                Outcome::WorkerPanicked=>{if let Some(index)=index{let mut c=world.resource_mut::<CheckpointController>();c.issues.retain(|e|e.index!=index);c.scan_next=0;}status(world,"SAVE WORKER FAILED; publication unknown — checking slot metadata".into());},
                _=>status(world,"SAVE FAILED; see checkpoint I/O receipt".into()),
            }
        },
        Some(Purpose::Load{expected_issue})=>{
            let Outcome::Loaded(bytes)=completed.outcome else{status(world,"LOAD FAILED; saved checkpoint retained".into());return};
            let Some(bytes)=bytes else{status(world,"NO CHECKPOINT IN THIS SLOT".into());return};
            let disk=match decode(&bytes,completed.request.slot){Ok(d)=>d,Err(error)=>{event(world,"checkpoint_decode_rejected",&format!("request={} error={}",completed.request.id.0,bounded_error(&error)));status(world,"LOAD REJECTED: incompatible checkpoint; file retained".into());return}};
            if expected_issue.as_ref().is_some_and(|expected|!matches!(&disk.metadata.capture,CaptureKind::Issue{id}if id==expected)){status(world,"LOAD CANCELLED: issue slot now contains a different report ID; file retained".into());return}
            if world.resource::<CheckpointController>().closing{status(world,"LOAD CANCELLED WHILE QUITTING; file retained".into());return}
            if context(world).epoch!=completed.request.context.epoch{status(world,"LOAD CANCELLED: game attempt changed while reading; file retained".into());return}
            if !world.resource::<RestoreSupport>().accepts(&disk.snapshot){status(world,"LOAD REJECTED: this saved phase is not supported yet; file retained".into());return}
            let ticket=RestoreTicket{request:completed.request.id.0,request_epoch:completed.request.context.epoch};
            let mut c=world.resource_mut::<CheckpointController>();c.active_restore=Some(ticket);c.ready=Some(ReadyRestore{ticket,captured_tick:disk.metadata.tick,wire:disk.snapshot});
            status(world,"CHECKPOINT READ; validating complete restore".into());
        },
        None=>{event(world,"checkpoint_untracked_receipt","no controller acknowledgement; no restore accepted");},
    }
}
fn poll(world:&mut World){
    if !world.contains_resource::<CheckpointController>()||!world.contains_resource::<CheckpointIo>(){return}
    world.resource_mut::<CheckpointIo>().poll();
    loop{let result=world.resource_mut::<CheckpointIo>().pop_completion();let Some(result)=result else{break};completion(world,result);}
    advance_captures(world);
    let scan={let c=world.resource::<CheckpointController>();if !c.closing&&!c.scan_inflight&&c.scan_next<ISSUE_SLOT_COUNT{Some(c.scan_next)}else{None}};
    if let Some(index)=scan{let ctx=context(world);if let Ok(id)=world.resource_mut::<CheckpointIo>().load(CheckpointSlot::Issue(IssueSlot::new(index).expect("bounded scan")),ctx){let mut c=world.resource_mut::<CheckpointController>();c.scan_inflight=true;c.scan_next+=1;c.pending.insert(id.0,Purpose::Scan(index));}}
    let quit={let c=world.resource::<CheckpointController>();c.closing&&!c.exit_sent&&c.active_restore.is_none()&&world.resource::<CheckpointIo>().shutdown_complete()};
    if quit{world.resource_mut::<CheckpointController>().exit_sent=true;if let Some(mut t)=world.get_resource_mut::<Telemetry>(){if t.flush().is_err(){warn!("telemetry flush failed while quitting after checkpoint drain");}}world.write_message(AppExit::Success);}
}
pub(crate) fn request_quit(world:&mut World){
    let Some(mut c)=world.get_resource_mut::<CheckpointController>()else{world.write_message(AppExit::Success);return};
    c.closing=true;if c.ready.take().is_some(){c.active_restore=None;}
    if world.contains_resource::<CheckpointIo>() {
        status(world,"FINISHING CHECKPOINT WRITES BEFORE QUIT…".into());
        advance_captures(world);
    }
    else{world.write_message(AppExit::Success);}
}
//All normal AppExit requests, including navigation/probe callbacks outside the
//menu, must not drop accepted writes. Fatal errors/forced OS termination remain
//separate failures; no pending save has received a durable success receipt.
fn drain_normal_exit_requests(world:&mut World){
    let Some(controller)=world.get_resource::<CheckpointController>()else{return};
    if controller.exit_sent{return}
    let pending=world.get_resource::<CheckpointIo>().is_some_and(|io|io.outstanding()!=0)|| controller.active_restore.is_some()
        || !controller.capture_inbox.is_empty() || !controller.prepared_payloads.is_empty();
    if !pending{return}
    let Some(messages)=world.get_resource::<Messages<AppExit>>()else{return};
    if messages.iter_current_update_messages().any(|exit|exit.is_error()){return}
    if !messages.iter_current_update_messages().any(|_|true){return}
    world.resource_mut::<Messages<AppExit>>().clear();request_quit(world);
}
fn window_quit(world:&mut World){
    let requested=world.get_resource_mut::<Messages<bevy::window::WindowCloseRequested>>().is_some_and(|mut messages|{let requested=!messages.is_empty();if requested{messages.clear();}requested});
    if requested{request_quit(world);}
}
pub(crate) fn diagnostic_context(world:&World)->serde_json::Value{
    let Some(c)=world.get_resource::<CheckpointController>()else{return serde_json::json!({"available":false})};
    serde_json::json!({"available":c.unavailable.is_none(),"capacity":ISSUE_SLOT_COUNT,"scanning":c.scan_next<ISSUE_SLOT_COUNT||c.scan_inflight,"queued":c.pending.len(),"pending_capture":c.capture_inbox.len(),"prepared_payloads":c.prepared_payloads.len(),"restore_pending":c.active_restore.is_some(),"shutting_down":c.closing,
        "retained_issues":c.issues.iter().map(|e|serde_json::json!({"id":match &e.metadata.capture{CaptureKind::Issue{id}=>id.as_str(),_=>""},"slot":e.index,"stage":e.metadata.stage,"tick":e.metadata.tick,"sequence":e.metadata.sequence})).collect::<Vec<_>>()})
}



