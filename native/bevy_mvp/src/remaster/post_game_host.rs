//! Native terminal-life host for the source score/name-entry flow.
//! Marker maps the currently implemented god-mode flag; autosave at handoff
//! is a native persistence policy (the PC persisted on confirmed quit).
use crate::game::{PlayerIntents, PlayerSlot, InputAssignments, player_session::SessionPlayers};
use crate::post_game_flow::Scores;

fn terminal_scores(lives: &PlayerLives, session: Option<&SessionPlayers>) -> Scores {
    let first = lives.get(PlayerSlot::FIRST).score as u32;
    if session.is_some_and(|s| s.count() == 2) {
        Scores::Pair([first, lives.get(PlayerSlot::new(1).unwrap()).score as u32])
    } else {Scores::Solo(first)}
}
use bevy::{diagnostic::FrameCount,prelude::*};
use fighting_force_pc_core::{pc_asset_repository::AssetRepository,
    pc_frontend_text::FrontendTextCatalog,pc_high_scores::HighScores,
    pc_high_score_view::ScoreDrawCommand};
use crate::{game::{DevStart,GamePhase},player_life::PlayerLives,
    high_score_store::HighScoreStore,post_game_flow::{PostGameFlow,PostGamePhase,PostGameDisplay},
    game_audio::{GameAudio,SoundCueQueue,AudioSaveState}};

#[derive(Resource,Default)]
pub(crate) struct PostGameScreen{
    pub draw:Vec<ScoreDrawCommand>,
    pub showing:bool,
}
///A source score flow's final clear survived its publish frame, then the
///existing host acknowledged its menu handoff on a later frame.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct SuccessfulScorePresentation {pub published_frame:u32,pub acknowledged_frame:u32}
///Consume-once receipts for the finale owner. No second score or state clock.
#[derive(Resource,Default)]
pub(crate) struct SuccessfulScoreLifecycle {
    active:bool,awaiting_menu:bool,
    presented:Option<SuccessfulScorePresentation>,menu_entered:Option<u32>,
}
impl SuccessfulScoreLifecycle {
    fn arm(&mut self){*self=Self{active:true,..Default::default()};}
    fn score_handoff(&mut self,published_frame:u32,acknowledged_frame:u32){
        if self.active {self.active=false;self.awaiting_menu=true;
            self.presented=Some(SuccessfulScorePresentation{published_frame,acknowledged_frame});}
    }
    pub(crate) fn take_scores_presented(&mut self)->Option<SuccessfulScorePresentation>{self.presented.take()}
    pub(crate) fn take_menu_entered(&mut self)->Option<u32>{self.menu_entered.take()}
}
fn acknowledge_successful_title_entry(mut lifecycle:ResMut<SuccessfulScoreLifecycle>,frame:Res<FrameCount>){
    if lifecycle.awaiting_menu {lifecycle.awaiting_menu=false;lifecycle.menu_entered=Some(frame.0);}
}
///Mutable terminal session only. No GPUdrawcache, absoluteFrameCount or device state.
#[derive(Clone,Debug)]
pub(crate) struct PostGameSession {
    flow:PostGameFlow,cadence:Timer,display:PostGameDisplay,
    final_clear_pending:bool,scores_before:Option<HighScores>,
    source_input:u32,source_edges:u32,presented_frames:u64,
    submitted_score:u32,submitted_marker:u32,submitted_rank:Option<usize>,
}
///One phase handoff; lives through OnExit/OnEnter then is consumed beforeFixedMain.
#[derive(Resource)]
pub(crate) struct PendingCheckpointRestore {phase:GamePhase,session:Option<PostGameSession>,entry_teardown:bool,prepared:Option<phase_admission::PreparedCheckpointPhase>}
impl PendingCheckpointRestore {pub(crate) fn targets(&self,phase:GamePhase)->bool{self.phase==phase}}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]enum ScoreHandoff{LiveStored,LiveNoStore,DiagnosticReplaySkipped}
#[derive(Resource)]
pub(crate) struct PostGameHost{
    flow:PostGameFlow,
    display:PostGameDisplay,
    replay_baseline:Option<HighScores>,
    exe:Vec<u8>,
    language:FrontendTextCatalog,
    store:Option<HighScoreStore>,
    cadence:Timer,
    published_final_clear:Option<u32>,
    last_update:Option<u32>,
    scores_before:Option<HighScores>,
    latest_input:u32,
    source_input:u32,
    source_edges:u32,
    presented_frames:u64,
    submitted_score:u32,
    submitted_marker:u32,
    submitted_rank:Option<usize>,
}
impl PostGameHost{
    pub(crate) fn load(repository:&AssetRepository,exe:&[u8])->Result<Self,String>{
        Self::load_assets(repository,exe,Some(HighScoreStore::for_user()?))
    }
    ///A reproducible developer screen never reads or writes personal scores.
    pub(crate) fn preview(repository:&AssetRepository,exe:&[u8])->Result<Self,String>{
        Self::load_assets(repository,exe,None)
    }
    ///The personal table remains authoritative during provisional name entry
    ///and over any historical table carried by a diagnostic replay.
    pub(crate) fn standings(&self) -> &HighScores {
        self.replay_baseline.as_ref()
            .or(self.scores_before.as_ref())
            .unwrap_or(&self.flow.scores)
    }
    
    fn load_assets(repository:&AssetRepository,exe:&[u8],store:Option<HighScoreStore>)->Result<Self,String>{
        let(language,_)=repository.read_wad("ENGLISH.WAD")?;
        let language=FrontendTextCatalog::from_language_wad(&language)?;
        let defaults=HighScores::from_exe(exe)?;
        let scores=if let Some(store)=&store{store.load(defaults)?}else{defaults};
        Ok(Self::from_parts(exe.to_vec(),language,scores,store))
    }
    fn from_parts(exe:Vec<u8>,language:FrontendTextCatalog,scores:HighScores,store:Option<HighScoreStore>)->Self{
        Self{flow:PostGameFlow::new(scores),display:PostGameDisplay::Clear,replay_baseline:None,exe,language,store,
            cadence:Timer::new(std::time::Duration::from_secs_f64(1.0/30.0),TimerMode::Repeating),
            published_final_clear:None,last_update:None,scores_before:None,
            latest_input:0,source_input:0,source_edges:0,presented_frames:0,
            submitted_score:0,submitted_marker:0,submitted_rank:None}
    }
    fn begin(&mut self,screen:&mut PostGameScreen,scores:impl Into<Scores>,marker:u32,frame:u32)->Result<(),String>{
        let before=self.flow.scores.clone();
        let score = self.flow.begin(&self.exe,scores.into(),marker)?;
        self.scores_before=Some(before);
        self.latest_input=0;self.source_input=0;self.source_edges=0;self.presented_frames=0;
        self.submitted_score=score;self.submitted_marker=marker;
        self.submitted_rank=match &self.flow.phase{PostGamePhase::NameEntry{request,..}=>Some(request.rank),_=>None};
        self.cadence.reset();self.published_final_clear=None;self.last_update=Some(frame);
        screen.showing=true;
        //The source draws before reading its first input. Publish immediately,
        //so entering Lost never exposes the previous gameplay frame as the UI.
        self.publish(screen,0,frame)
    }
    ///Native quickload may leave Lost before name-entry completion. Cancel the
    ///overlay and provisional score insertion so another death can begin once.
    fn cancel(&mut self,screen:&mut PostGameScreen){
        if let Some(baseline)=self.replay_baseline.take(){self.flow.scores=baseline;}
        else if let Some(before)=self.scores_before.take(){self.flow.scores=before;}
        self.scores_before=None;self.display=PostGameDisplay::Clear;
        self.flow.phase=PostGamePhase::Inactive;self.flow.next_score=None;self.cadence.reset();
        self.published_final_clear=None;self.last_update=None;
        screen.showing=false;screen.draw.clear();
    }
    fn publish(&mut self,screen:&mut PostGameScreen,input:u32,frame:u32)->Result<(),String>{
        self.source_edges=(input^self.source_input)&input;self.source_input=input;
        let next=self.flow.present_tick(&self.exe,&self.language,input)?;
        self.presented_frames=self.presented_frames.wrapping_add(1);
        if let Some(request) = self.flow.request() {
            self.submitted_score = request.score;
            self.submitted_rank = Some(request.rank);
        }
        self.display=next.display;screen.draw=next.draw;
        if next.return_to_menu{self.published_final_clear=Some(frame);}
        Ok(())
    }
    fn initial_checkpoint_session(&self,scores:impl Into<Scores>,marker:u32)->Result<PostGameSession,String>{
        //A pending Lost transition has not called begin_lost yet. Reuse its
        //existing source flow, without inserting into this live host/table.
        let baseline=self.replay_baseline.as_ref().or(self.scores_before.as_ref()).unwrap_or(&self.flow.scores).clone();
        let mut flow=PostGameFlow::new(baseline.clone());let score=flow.begin(&self.exe,scores.into(),marker)?;
        let shown=flow.present_tick(&self.exe,&self.language,0)?;
        let rank=match &flow.phase{PostGamePhase::NameEntry{request,..}=>Some(request.rank),_=>None};
        let mut cadence=self.cadence.clone();cadence.reset();
        Ok(PostGameSession{flow,cadence,display:shown.display,final_clear_pending:shown.return_to_menu,
            scores_before:Some(baseline),source_input:0,source_edges:0,presented_frames:1,
            submitted_score:score,submitted_marker:marker,submitted_rank:rank})
    }
    pub(crate) fn save_session(&self)->Result<PostGameSession,String>{
        if self.flow.phase==PostGamePhase::Inactive{return Err("terminal checkpoint has no active session".into());}
        Ok(PostGameSession{flow:self.flow.clone(),cadence:self.cadence.clone(),display:self.display.clone(),
            final_clear_pending:self.published_final_clear.is_some(),scores_before:self.scores_before.clone(),
            source_input:self.source_input,source_edges:self.source_edges,presented_frames:self.presented_frames,
            submitted_score:self.submitted_score,submitted_marker:self.submitted_marker,submitted_rank:self.submitted_rank})
    }
    fn validate_session(&self,saved:&PostGameSession)->Result<(),String>{
        if saved.flow.phase==PostGamePhase::Inactive{return Err("saved terminal session is inactive".into());}
        saved.validate_checkpoint_source(&self.exe)?;
        saved.display.draw(&self.exe,&self.language).map(|_|())
    }
    fn restore_session(&mut self,screen:&mut PostGameScreen,saved:&PostGameSession,frame:u32)->Result<(),String>{
        self.validate_session(saved)?;
        let baseline=self.replay_baseline.as_ref().or(self.scores_before.as_ref()).unwrap_or(&self.flow.scores).clone();
        self.flow=saved.flow.clone();self.cadence=saved.cadence.clone();self.display=saved.display.clone();
        self.replay_baseline=Some(baseline);self.scores_before=saved.scores_before.clone();
        self.source_input=saved.source_input;self.source_edges=saved.source_edges;self.latest_input=saved.source_input;
        self.presented_frames=saved.presented_frames;self.submitted_score=saved.submitted_score;
        self.submitted_marker=saved.submitted_marker;self.submitted_rank=saved.submitted_rank;
        //Present the restored semanticframe once. Never rewind the realrender counter.
        self.last_update=Some(frame);self.published_final_clear=saved.final_clear_pending.then_some(frame);
        screen.showing=true;screen.draw=self.display.draw(&self.exe,&self.language)?;Ok(())
    }
    fn finish_score_handoff(&mut self)->Result<ScoreHandoff,String>{
        if let Some(baseline)=self.replay_baseline.take(){
            self.flow.scores=baseline;self.scores_before=None;return Ok(ScoreHandoff::DiagnosticReplaySkipped)
        }
        if let Some(store)=&self.store{store.save(&self.flow.scores)?;Ok(ScoreHandoff::LiveStored)}
        else{Ok(ScoreHandoff::LiveNoStore)}
    }
    pub(crate) fn diagnostic_state(&self,screen:Option<&PostGameScreen>)->serde_json::Value{
        use serde_json::json;
        let phase=match &self.flow.phase{
            PostGamePhase::Inactive=>json!({"kind":"inactive"}),
            PostGamePhase::NameEntry{request,editor}=>{
                let mut preview=editor.name;
                preview[editor.position]=fighting_force_pc_core::pc_score_name_entry::ALPHABET[editor.selector as usize];
                if editor.position<3{preview[editor.position+1]=0;}
                json!({"kind":"name_entry","pc_player":request.pc_player,"rank":request.rank,
                    "cursor":editor.position,"selector":editor.selector,"name_buffer":editor.name,
                    "next_preview":preview,"editor_previous_input":editor.previous_input,
                    "editor_pressed_input":editor.pressed_input,"finished":editor.finished})
            }
            PostGamePhase::NameHold{request,preview,name,remaining}=>json!({"kind":"name_hold",
                "pc_player":request.pc_player,"rank":request.rank,"preview":preview,"name_buffer":name,"remaining":remaining}),
            PostGamePhase::ClearHold{remaining}=>json!({"kind":"clear_hold","remaining":remaining}),
            PostGamePhase::ReturnToMenu=>json!({"kind":"return_to_menu"}),
        };
        json!({"showing":screen.is_some_and(|s|s.showing),"phase":phase,"persistent_scores":self.store.is_some(),
            "checkpoint_mode":if self.replay_baseline.is_some(){"non_persisting_diagnostic_replay"}else{"live"},
            "draw_command_count":screen.map(|s|s.draw.len()),
            "published_name_bytes":screen.and_then(|s|s.draw.iter().find_map(|draw|match draw{
                ScoreDrawCommand::Gradient{text,..}=>Some(text),_=>None})),
            "frame_count":self.last_update,
            "presented_source_frames":self.presented_frames,"latest_input_word":self.latest_input,
            "source_input_word":self.source_input,"source_pressed_edges":self.source_edges,
            "score":self.submitted_score,"marker":self.submitted_marker,"rank":self.submitted_rank,
            "final_clear_published_frame":self.published_final_clear,"provisional_score":self.scores_before.is_some(),
            "source_step_seconds":self.cadence.duration().as_secs_f64()})
    }
    ///Each tick is a presented source frame. Never collapse several score
    ///frames into one Update after a slow frame or cover the ninth clear frame.
    fn advance(&mut self,screen:&mut PostGameScreen,delta:std::time::Duration,input:u32,frame:u32)->Result<bool,String>{
        if !screen.showing||self.last_update==Some(frame){return Ok(false)}
        self.last_update=Some(frame);self.latest_input=input;
        if let Some(published)=self.published_final_clear{
            if frame==published{return Ok(false)}
            self.flow.acknowledge_menu_handoff()?;
            self.scores_before=None;
            screen.showing=false;return Ok(true)
        }
        self.cadence.tick(delta);
        if self.cadence.just_finished(){self.publish(screen,input,frame)?;}
        Ok(false)
    }
}

#[derive(SystemSet,Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub(crate) enum PostGameHostSet{Advance}
pub(crate) struct PostGameHostPlugin;
impl Plugin for PostGameHostPlugin{
    fn build(&self,app:&mut App){
        app.init_resource::<PostGameScreen>()
            .init_resource::<SuccessfulScoreLifecycle>()
            .add_systems(OnEnter(GamePhase::Title),acknowledge_successful_title_entry)
            .add_systems(OnEnter(GamePhase::Lost),(prepare_lost_entry,begin_lost).chain())
            .add_systems(OnExit(GamePhase::Lost),cancel_lost)
            .add_systems(OnExit(GamePhase::Cleared),cancel_lost.run_if(score_screen_showing))
            .add_systems(Update,advance_lost.in_set(PostGameHostSet::Advance).run_if(score_entry_active));
    }
}
fn score_screen_showing(screen:Res<PostGameScreen>)->bool{screen.showing}
fn score_entry_active(phase:Res<State<GamePhase>>,screen:Res<PostGameScreen>)->bool{
    screen.showing&&matches!(phase.get(),GamePhase::Lost|GamePhase::Cleared)
}
///Pure source score/name-entry validation, before an outgoing cinematic view
///is released. Uses a cloned semanticflow, never inserts live scores or paintsUI.
fn successful_score_inputs(world:&World)->Result<(Scores,u32,u32),String>{
    if world.get_resource::<State<GamePhase>>().is_none_or(|phase|*phase.get()!=GamePhase::Cleared){return Err("successful score entry requires the existing Cleared phase".into())}
    if world.contains_resource::<PendingCheckpointRestore>(){return Err("successful score entry cannot replace an accepted checkpoint restore".into())}
    let host=world.get_resource::<PostGameHost>().ok_or("successful score entry requires its existing score host")?;
    if host.flow.phase!=PostGamePhase::Inactive{return Err("score entry already active or awaiting menu acknowledgement".into())}
    if !world.contains_resource::<PostGameScreen>(){return Err("successful score entry requires its screen owner".into())}
    let score=terminal_scores(world.get_resource::<PlayerLives>().ok_or("successful score entry lacks live score")?,world.get_resource::<SessionPlayers>());
    let marker=world.get_resource::<DevStart>().map_or(0,|dev|u32::from(dev.god_mode));
    let frame=world.get_resource::<FrameCount>().ok_or("successful score entry lacks presentation frame")?.0;
    let mut flow=host.flow.clone();flow.begin(&host.exe,score,marker)?;flow.present_tick(&host.exe,&host.language,0)?;
    Ok((score,marker,frame))
}
pub(crate) fn preflight_successful_score_entry(world:&World)->Result<(),String>{successful_score_inputs(world).map(|_|())}
///441C60 invokes the same44D820 AFTER successful ending clips6/7. The
///cinematic owner calls this once at that boundary, never OnEnter(Cleared).
///It neither selects Lost nor owns/replays a second score flow.
pub(crate) fn begin_successful_score_entry(world:&mut World)->Result<(),String>{
    let(score,marker,frame)=successful_score_inputs(world)?;
    clear_terminal_entry(world);
    world.resource_scope(|world,mut host:Mut<PostGameHost>|{host.begin(&mut world.resource_mut::<PostGameScreen>(),score,marker,frame)})?;
    world.init_resource::<SuccessfulScoreLifecycle>();
    world.resource_mut::<SuccessfulScoreLifecycle>().arm();
    let detail=world.resource::<PostGameHost>().diagnostic_state(world.get_resource::<PostGameScreen>());
    let tick=world.get_resource::<crate::game::StageRun>().map_or(0,|run|run.ticks);
    if let Some(mut telemetry)=world.get_resource_mut::<crate::telemetry::Telemetry>(){telemetry.record_event(tick,"successful_score_entry",&detail.to_string());}
    Ok(())
}
fn clear_terminal_entry(world:&mut World){
    //440D40 tears down gameplay input/audio before the first44D820 screen.
    if let Some(mut cues)=world.get_resource_mut::<SoundCueQueue>(){cues.clear_pending();}
    if let Some(mut audio)=world.get_resource_mut::<GameAudio>(){audio.restore_state(&AudioSaveState::default());}
    if let Some(mut intents) = world.get_resource_mut::<PlayerIntents>() {
        *intents = PlayerIntents::default();
    }
    if let Some(mut memory)=world.get_resource_mut::<crate::modern_controls::PlayerModernInputMemories>(){*memory=Default::default();}
}
fn prepare_lost_entry(world:&mut World){
    if world.get_resource::<PendingCheckpointRestore>().is_some_and(|pending|pending.targets(GamePhase::Lost)){return;}
    clear_terminal_entry(world);
}
fn begin_lost(mut host:ResMut<PostGameHost>,mut screen:ResMut<PostGameScreen>,session:Option<Res<SessionPlayers>>,
    lives:Res<PlayerLives>,dev:Res<DevStart>,frame:Res<FrameCount>,pending:Option<Res<PendingCheckpointRestore>>,
    mut telemetry:Option<ResMut<crate::telemetry::Telemetry>>,run:Option<Res<crate::game::StageRun>>){
    if pending.is_some_and(|pending|pending.targets(GamePhase::Lost)){return;}
    match host.begin(&mut screen,terminal_scores(&lives,session.as_deref()),u32::from(dev.god_mode),frame.0){
        Ok(())=>if let Some(ref mut telemetry)=telemetry{
            telemetry.record_event(run.as_ref().map_or(0,|r|r.ticks),"post_game_entry",
                &host.diagnostic_state(Some(&screen)).to_string());
        },
        Err(error)=>error!("post-game entry: {error}"),
    }
}
fn cancel_lost(mut host:ResMut<PostGameHost>,mut screen:ResMut<PostGameScreen>,
    mut lifecycle:ResMut<SuccessfulScoreLifecycle>,
    mut telemetry:Option<ResMut<crate::telemetry::Telemetry>>,run:Option<Res<crate::game::StageRun>>){
    if screen.showing||host.flow.active(){
        if let Some(ref mut telemetry)=telemetry{telemetry.record_event(run.as_ref().map_or(0,|r|r.ticks),
            "post_game_cancel",&host.diagnostic_state(Some(&screen)).to_string());}
    }
    host.cancel(&mut screen);*lifecycle=SuccessfulScoreLifecycle::default();
}
fn input_word(keys:&ButtonInput<KeyCode>,pads:impl Iterator<Item=u32>)->u32{
    let mut word=0;
    if [KeyCode::ArrowLeft,KeyCode::ArrowUp,KeyCode::KeyA,KeyCode::KeyW].iter().any(|k|keys.pressed(*k)){word|=4;}
    if [KeyCode::ArrowRight,KeyCode::ArrowDown,KeyCode::KeyD,KeyCode::KeyS].iter().any(|k|keys.pressed(*k)){word|=8;}
    if keys.pressed(KeyCode::Enter)||keys.pressed(KeyCode::Space){word|=0x20;}
    pads.fold(word,|word,pad|word|pad)
}
fn advance_lost(mut host:ResMut<PostGameHost>,mut screen:ResMut<PostGameScreen>,
    virtual_time:Option<Res<Time<Virtual>>>,
    mut lifecycle:ResMut<SuccessfulScoreLifecycle>,
    time:Res<Time<Real>>,frame:Res<FrameCount>,keys:Res<ButtonInput<KeyCode>>,pads:Query<&Gamepad>,assignments:Option<Res<InputAssignments>>,
    mut menu:Option<ResMut<crate::modern_menu::MenuState>>,mut next:ResMut<NextState<GamePhase>>,
    mut telemetry:Option<ResMut<crate::telemetry::Telemetry>>,run:Option<Res<crate::game::StageRun>>){
    //F8 freezes the virtual game clock while screenshot/checkpoint capture
    //is pending. A real-time score cadence must respect that same pause.
    if virtual_time.is_some_and(|time|time.is_paused()){return;}
    // 44D200 reads only the editor owner. A physically missing controller
    // may use the keyboard until the title can offer replacement.
    let assigned = assignments.as_ref().and_then(|a| a.devices());
    let player = host.flow.request().map(|r| r.pc_player);
    let device = match (assigned, player) {
        (Some(devices), Some(seat @ 1..=2)) => Some(devices[usize::from(seat - 1)]),
        _ => None,
    };
    let pad_word = |pad: &Gamepad| {
        let mut word=0;
        if pad.pressed(GamepadButton::DPadLeft)||pad.pressed(GamepadButton::DPadUp){word|=4;}
        if pad.pressed(GamepadButton::DPadRight)||pad.pressed(GamepadButton::DPadDown){word|=8;}
        if pad.pressed(GamepadButton::South){word|=0x20;}word
    };
    let held = match device {
        Some(crate::local_coop::Device::Keyboard) => input_word(&keys,std::iter::empty()),
        Some(crate::local_coop::Device::Pad(id)) => pads.get(id).map(pad_word).unwrap_or_else(|_| input_word(&keys,std::iter::empty())),
        None => input_word(&keys,pads.iter().map(pad_word)),
    };
    if host.latest_input!=held{
        host.latest_input=held;
        if let Some(ref mut telemetry)=telemetry{
            let mut detail=host.diagnostic_state(Some(&screen));
            detail["observed_frame_count"]=serde_json::json!(frame.0);
            detail["real_elapsed_seconds"]=serde_json::json!(time.elapsed_secs_f64());
            telemetry.record_event(run.as_ref().map_or(0,|r|r.ticks),"post_game_input",&detail.to_string());
        }
    }
    match host.advance(&mut screen,time.delta(),held,frame.0){
        Ok(true)=>{
            //The existing host observed final clear across a later render frame.
            //Defeat never arms this resource, and repeated advances cannot emit twice.
            if let Some(published)=host.published_final_clear {lifecycle.score_handoff(published,frame.0);}
            if let Some(ref mut telemetry)=telemetry{
                telemetry.record_event(run.as_ref().map_or(0,|r|r.ticks),"post_game_handoff",
                    &host.diagnostic_state(Some(&screen)).to_string());
            }
            match host.finish_score_handoff(){
                Ok(policy)=>if let Some(ref mut telemetry)=telemetry {telemetry.record_event(run.as_ref().map_or(0,|r|r.ticks),"post_game_persistence",&format!("{policy:?}"));},
                Err(error)=>error!("post-game score save: {error}"),
            }
            if let Some(ref mut menu)=menu{menu.return_home();}
            next.set(GamePhase::Title);
        }
        Ok(false)=>{},
        Err(error)=>error!("post-game tick: {error}"),
    }
}



pub(crate) fn capture_checkpoint_session(world:&World,phase:GamePhase)->Result<Option<PostGameSession>,String>{
    if phase!=GamePhase::Lost{
        if phase==GamePhase::Cleared && world.get_resource::<PostGameScreen>().is_some_and(|s|s.showing){
            return world.get_resource::<PostGameHost>().ok_or("successful checkpoint lacks its score host")?.save_session().map(Some);
        }
        return Ok(None)
    }
    let host=world.get_resource::<PostGameHost>().ok_or("terminal checkpoint requires its actual post-game host")?;
    if host.flow.phase!=PostGamePhase::Inactive{return host.save_session().map(Some)}
    let lives=world.get_resource::<PlayerLives>().ok_or("pending terminal checkpoint lacks life state")?;
    let marker=world.get_resource::<DevStart>().map_or(0,|dev|u32::from(dev.god_mode));
    host.initial_checkpoint_session(terminal_scores(lives,world.get_resource::<SessionPlayers>()),marker).map(Some)
}
pub(crate) fn validate_checkpoint_session(world:&World,phase:GamePhase,session:Option<&PostGameSession>)->Result<(),String>{
    if session.is_some()&&!matches!(phase,GamePhase::Lost|GamePhase::Cleared){return Err("score session requires a terminal checkpoint phase".into())}
    if phase==GamePhase::Lost||session.is_some() {
        let saved=session.ok_or("terminal checkpoint lacks its session")?;
        world.get_resource::<PostGameHost>().ok_or("terminal restore requires its actual post-game host")?.validate_session(saved)?;
    }
    Ok(())
}
pub(crate) fn request_checkpoint_restore(world:&mut World,phase:GamePhase,session:Option<PostGameSession>){
    request_checkpoint_restore_from_phase(world,phase,phase,session);
}
pub(crate) fn request_checkpoint_restore_from_phase(world:&mut World,captured:GamePhase,phase:GamePhase,session:Option<PostGameSession>){
    crate::modern_menu::cancel_pending_entry(world);
    if let Some(mut lifecycle)=world.get_resource_mut::<SuccessfulScoreLifecycle>(){*lifecycle=Default::default();}
    world.insert_resource(PendingCheckpointRestore{phase,session,entry_teardown:captured!=GamePhase::Lost&&phase==GamePhase::Lost,prepared:None});
    if world.contains_resource::<State<GamePhase>>(){world.resource_mut::<NextState<GamePhase>>().set_if_different(phase);}
    else{world.resource_mut::<NextState<GamePhase>>().set(phase);}
}
pub(crate) fn finish_checkpoint_restore(world:&mut World){
    let Some(pending)=world.get_resource::<PendingCheckpointRestore>()else{return};
    if world.get_resource::<State<GamePhase>>().is_none_or(|phase|*phase.get()!=pending.phase){return;}
    let pending=world.remove_resource::<PendingCheckpointRestore>().unwrap();
    if let Some(prepared)=pending.prepared {
        prepared.finish(world);
        return;
    }
    if pending.entry_teardown{clear_terminal_entry(world);}
    let diagnostic_replay=pending.session.is_some();
    if let Some(saved)=pending.session {
        let frame=world.get_resource::<FrameCount>().map_or(0,|frame|frame.0);
        let result=world.resource_scope(|world,mut host:Mut<PostGameHost>|{
            let mut screen=world.resource_mut::<PostGameScreen>();host.restore_session(&mut screen,&saved,frame)
        });
        if let Err(error)=result{error!("validated terminal restore: {error}");return;}
        if pending.phase==GamePhase::Cleared {
            world.init_resource::<SuccessfulScoreLifecycle>();
            world.resource_mut::<SuccessfulScoreLifecycle>().arm();
        }
    }else if world.get_resource::<PostGameHost>().is_some_and(|h|h.flow.phase!=PostGamePhase::Inactive){
        //Same-phase Cleared F9 may restore an earlier cinematic/ordinary clear
        //with NO score session. Its absence must cancel a newer provisional
        //score flow even when no OnExit schedule runs.
        world.resource_scope(|world,mut host:Mut<PostGameHost>|{
            if let Some(mut screen)=world.get_resource_mut::<PostGameScreen>(){host.cancel(&mut screen);}
        });
    }
    if let Some(mut menu)=world.get_resource_mut::<crate::modern_menu::MenuState>(){menu.restore_checkpoint_phase(pending.phase);}
    let tick=world.get_resource::<crate::game::StageRun>().map_or(0,|run|run.ticks);
    if let Some(mut telemetry)=world.get_resource_mut::<crate::telemetry::Telemetry>(){
        telemetry.record_event(tick,"checkpoint_phase_restore",&format!("phase={:?} terminal_policy={}",pending.phase,
            if diagnostic_replay{"non_persisting_diagnostic_replay"}else{"resume_saved_phase"}));
    }
}





impl SuccessfulScoreLifecycle{
 pub(crate) fn has_scores_presented(&self)->bool{self.presented.is_some()}
 ///Restore a previously acknowledged score->menu intent, not a second score
 ///submission. Actual OnEnter(Title) supplies its fresh menu receipt.
 pub(crate) fn restore_menu_intent(&mut self){*self=Self{active:false,awaiting_menu:true,presented:None,menu_entered:None};}
}

#[path="post_game_checkpoint.rs"]
mod checkpoint;

#[path="post_game_phase_admission.rs"]
mod phase_admission;
pub(crate) use phase_admission::{PreparedCheckpointPhase, prepare_checkpoint_phase};
///All Playing OnEnter resets are for a new attempt, never a restored domain.
pub(crate) fn fresh_playing_entry(pending:Option<Res<PendingCheckpointRestore>>)->bool {
    !pending.is_some_and(|pending|pending.targets(GamePhase::Playing))
}

///Single ordering contract for core phase publication, finale projection host
///ownership, then the controller's durable restore acknowledgement.
#[derive(SystemSet,Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub(crate) enum CheckpointFinalizeSet{CorePhase,FinaleProjection,CampaignProjection,Receipt}
