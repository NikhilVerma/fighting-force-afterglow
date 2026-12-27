//! Original PC sound IDs and WAD PCM at an idiomatic Bevy playback boundary.
//! Gameplay emits requests; this subsystem owns audio assets and voices.

use std::{collections::{HashMap,VecDeque}, sync::{Arc, atomic::{AtomicI32,AtomicU64, Ordering}}, time::Duration};

use bevy::{
    audio::{AddAudioSource, AudioPlayer, AudioSink, AudioSinkPlayback, ChannelCount, Decodable, PlaybackSettings, SampleRate, Source, Volume},
    prelude::*,
};
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository,
    pc_audio::{PcSoundBank, PcmWave, SoundRequest, pc_direct_sound_volume},
    pc_campaign_audio_bank,
    pc_mixer_state::pc_update_sound_volume,
};

use crate::stage_catalog::StageId;

#[derive(Resource,Clone,Copy)]
pub struct MasterAudioGain(pub f32);
impl Default for MasterAudioGain {fn default()->Self{Self(1.0)}}

const PC_MASTER_SOUND_WORD: u32 = 0xffff_0001;

///Runtime diagnostics only; relaxed snapshots do not assert output-device delivery.
#[derive(Default)]
struct DecoderPulls { instances:AtomicU64,frames:AtomicU64,nonzero_pcm_frames:AtomicU64 }
#[derive(Default)]
struct AudioDeliveryDiagnostics { drained_plays:u64,outcomes:HashMap<&'static str,u64>,recent:VecDeque<serde_json::Value> }
impl AudioDeliveryDiagnostics {
    fn record(&mut self,id:u32,outcome:&'static str,gain:Option<f32>){
        self.drained_plays=self.drained_plays.saturating_add(1);
        let count=self.outcomes.entry(outcome).or_default();*count=count.saturating_add(1);
        if self.recent.len()==32{self.recent.pop_front();}
        self.recent.push_back(serde_json::json!({"sequence":self.drained_plays,"id":id,"outcome":outcome,"effective_linear_gain":gain}));
    }
}

struct SoundClip {
    pulls:Arc<DecoderPulls>,
    name: String,
    samples: Arc<[i16]>,
    pan: Arc<AtomicI32>,
    looped: bool,
    sample_rate: u32,
}

#[derive(Clone, Copy)]
struct PlayingVoice {
    entity: Entity,
    settings: PlaybackSettings,
    sink_ready: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ChannelControls {
    #[serde(deserialize_with = "checkpoint::required_option ")]
    volume_db: Option<i32>,
    #[serde(deserialize_with = "checkpoint::required_option ")]
    frequency_hz: Option<u32>,
    #[serde(deserialize_with = "checkpoint::required_option ")]
    pan_db: Option<i32>,
}

/// Logical mixer state only: no device, sink or Bevy Entity handles.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(into = "checkpoint::AudioCheckpoint", try_from = "checkpoint::AudioCheckpoint")]
pub struct AudioSaveState {
    controls: HashMap<u32,ChannelControls>,
    loops: std::collections::BTreeSet<u32>,
    pending: Vec<SoundCommand>,
}

#[derive(Resource)]
pub struct GameAudio {
    delivery:AudioDeliveryDiagnostics,
    clips: HashMap<u32, SoundClip>,
    handles: HashMap<u32, Handle<PannedSound>>,
    playing: HashMap<u32, PlayingVoice>,
    controls: HashMap<u32, ChannelControls>,
    looping: std::collections::BTreeSet<u32>,
    pending_restore: Option<AudioSaveState>,
    menu_suspended: bool,
    resumable_loops: std::collections::BTreeSet<u32>,
    enabled: bool,
    silent_probe: bool,
}

#[derive(Component)]
struct SoundVoice {
    id: u32,
}

///Live output intent; decoded preparation/probe flags must not choose policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioPlaybackPolicy {pub enabled:bool,pub silent_probe:bool}
impl GameAudio {
    pub fn playback_policy(&self)->AudioPlaybackPolicy {
        AudioPlaybackPolicy{enabled:self.enabled,silent_probe:self.silent_probe}
    }

    pub fn save_state(&self)->AudioSaveState {
        self.pending_restore.clone().unwrap_or_else(||AudioSaveState {
            controls:self.controls.clone(),loops:self.looping.clone(),pending:Vec::new(),
        })
    }
    pub fn save_state_with_pending(&self,commands:&[SoundCommand])->AudioSaveState {
        let mut state=self.save_state();state.pending.extend_from_slice(commands);state
    }
    pub fn restore_state(&mut self,state:&AudioSaveState) {self.pending_restore=Some(state.clone());}

    /// Delivery state for F8/capture reports; sink readiness is not proof of
    /// speaker output. Silent developer captures remain explicit.
    pub fn diagnostic_state(&self) -> serde_json::Value {
        let mut voices: Vec<_> = self.playing.iter().map(|(&id, voice)| {
            serde_json::json!({"id":id,"name":self.clips.get(&id).map(|clip|clip.name.as_str()),
                "sink_ready":voice.sink_ready})
        }).collect();
        voices.sort_by_key(|voice|voice["id"].as_u64());
        let mut channels:Vec<_>=self.controls.iter().map(|(&id,control)|serde_json::json!({
            "id":id,"volume_db":control.volume_db,"frequency_hz":control.frequency_hz,"pan_db":control.pan_db,
        })).collect();
        channels.sort_by_key(|channel|channel["id"].as_u64());
        let mut decoder_pulls:Vec<_>=self.clips.iter().filter_map(|(&id,clip)|{
            let instances=clip.pulls.instances.load(Ordering::Relaxed);
            (instances>0).then(||serde_json::json!({"id":id,"decoder_instances":instances,
                "pulled_frames":clip.pulls.frames.load(Ordering::Relaxed),
                "nonzero_raw_pcm_frames":clip.pulls.nonzero_pcm_frames.load(Ordering::Relaxed)}))
        }).collect();decoder_pulls.sort_by_key(|row|row["id"].as_u64());
        serde_json::json!({"delivery":{"drained_plays":self.delivery.drained_plays,"outcomes":self.delivery.outcomes,"recent":self.delivery.recent},
            "decoder_pulls":decoder_pulls,"device_output_measured":false,"selected_output_device":serde_json::Value::Null,"output_scope":"Decoder pulls are before sink gain/mix; actual CPAL callbacks and speaker output are not measured.","enabled":self.enabled,"silent_probe":self.silent_probe,
            "loaded_clips":self.clips.len(),"registered_assets":self.handles.len(),
            "voices":voices,"looping_ids":self.looping,"channels":channels,
            "restore_pending":self.pending_restore.is_some(),
            "menu_suspended":self.menu_suspended,"resumable_loops":self.resumable_loops})
    }

    pub fn empty(enabled: bool) -> Self {
        Self {
            delivery:Default::default(),
            clips: HashMap::new(),
            handles: HashMap::new(),
            playing: HashMap::new(),
            controls: HashMap::new(),
            looping: Default::default(),
            pending_restore: None,
            menu_suspended: false,
            resumable_loops: Default::default(),
            enabled,
            silent_probe: false,
        }
    }

    /// The stage's original sound bank is loaded before its Bevy world starts.
    /// Whole-WAD replacement remains available through AssetRepository.
    pub fn from_stage(
        repository: &AssetRepository,
        exe: &[u8],
        stage: &StageId,
        enabled: bool,
        silent_probe: bool,
    ) -> Result<Self, String> {
        let wad_name = pc_campaign_audio_bank::archive_for_stage(stage.as_str())?;
        Self::from_sample_archive(repository, exe, wad_name, enabled, silent_probe)
    }

    pub(crate) fn from_cinematic(
        repository: &AssetRepository,
        exe: &[u8],
        cinematic: crate::cinematic_assets::Cinematic,
        enabled: bool,
        silent_probe: bool,
    ) -> Result<Self, String> {
        Self::from_scene_index(repository,exe,cinematic.index(),enabled,silent_probe)
    }

    ///418F00 assigns C74FAC[27..34] at C75018..C75034 to SAMPS11.
    ///Scene identities remain explicit; this does not alias a gameplay stage.
    pub(crate) fn from_scene_index(repository:&AssetRepository,exe:&[u8],index:i32,enabled:bool,silent_probe:bool)->Result<Self,String>{
        if !(27..=34).contains(&index){return Err("unsupported original campaign scene audio identity".into())}
        Self::from_sample_archive(repository,exe,"SAMPS11.WAD",enabled,silent_probe)
    }

    fn from_sample_archive(
        repository: &AssetRepository,
        exe: &[u8],
        archive: &str,
        enabled: bool,
        silent_probe: bool,
    ) -> Result<Self, String> {
        let (wad, _) = repository.read_wad(archive)?;
        let bank = PcSoundBank::load(exe, &wad, &[])?;
        let mut clips = HashMap::new();
        for info in bank
            .channel_info()
            .into_iter()
            .flatten()
            .filter(|row| row.loaded)
        {
            let Some(pcm) = bank.pcm_for_id(info.id) else {
                continue;
            };
            clips.insert(
                info.id,
                SoundClip {
                    pulls:Default::default(),
                    name: info.name,
                    samples: pcm_samples(pcm)?.into(),
                    pan: Arc::new(AtomicI32::new(0)),
                    looped: info.looped,
                    sample_rate: pcm.sample_rate,
                },
            );
        }
        Ok(Self {
            delivery:Default::default(),
            clips,
            handles: HashMap::new(),
            playing: HashMap::new(),
            controls: HashMap::new(),
            looping: Default::default(),
            pending_restore: None,
            menu_suspended: false,
            resumable_loops: Default::default(),
            enabled,
            silent_probe,
        })
    }

    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }
}

/// A short lived command buffer. Order within one fixed gameplay tick is
/// preserved, and the Bevy sound system drains it after gameplay systems.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SoundCommand {
    Play(SoundRequest),
    RestoreLoop { id: u32 },
    Stop { handle: i32 },
    SetVolume { handle: i32, level: i32 },
    SetFrequency { handle: i32, hertz: i32 },
    SetPan { handle: i32, hundredths_db: i32 },
}

#[derive(Resource, Default, Clone)]
pub struct SoundCueQueue(Vec<SoundCommand>);

impl SoundCueQueue {
    pub fn clear_pending(&mut self) {self.0.clear();}

    /// Read-only diagnostics for the current fixed tick before audio drains it.
    pub fn pending(&self) -> &[SoundCommand] { &self.0 }

    ///00442600 returns its requested sound ID synchronously after delivery.
    ///Sink creation stays deferred; the original return is not sink status.
    pub(crate) fn play(&mut self,id:i32,volume:i32,pitch:i32)->i32 {
        self.push(id,volume,pitch);id
    }

    pub fn push(&mut self, id: i32, volume: i32, pitch: i32) {
        let (Ok(id), Ok(volume), Ok(pitch)) = (
            u32::try_from(id),
            u32::try_from(volume),
            u32::try_from(pitch),
        ) else {
            warn!("invalid PC sound request: id={id} volume={volume} pitch={pitch}");
            return;
        };
        self.push_request(SoundRequest { id, volume, pitch });
    }

    pub fn push_request(&mut self, request: SoundRequest) {
        self.0.push(SoundCommand::Play(request));
    }

    /// Read-only projection for request-level probes and diagnostics.
    pub fn requests(&self) -> impl Iterator<Item = &SoundRequest> {
        self.0.iter().filter_map(|command| match command {
            SoundCommand::Play(request) => Some(request),
            _ => None,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// PC `00442670`: the handle is the original sound ID.
    pub fn stop(&mut self, handle: i32) {
        self.0.push(SoundCommand::Stop { handle });
    }

    /// PC `004426f0`: source level is converted through the master sound word.
    pub fn set_volume(&mut self, handle: i32, level: i32) {
        self.0.push(SoundCommand::SetVolume { handle, level });
    }

    /// PC `004425e0`/`004284f0`: frequency is an absolute sample rate in Hz.
    pub fn set_frequency(&mut self, handle: i32, hertz: i32) {
        self.0.push(SoundCommand::SetFrequency { handle, hertz });
    }

    /// Original 004281c0/00428490 channel pan, in hundredths of a decibel.
    pub fn set_pan(&mut self, handle: i32, hundredths_db: i32) {
        self.0.push(SoundCommand::SetPan { handle, hundredths_db });
    }

    /// Shared vehicle/sequence audio boundary. Preserve 00442740's pan-before-
    /// volume order rather than discarding the spatial pan word.
    pub fn push_vehicle_command(&mut self, command: fighting_force_pc_core::pc_vehicle_audio::VehicleAudioCommand) {
        use fighting_force_pc_core::pc_vehicle_audio::VehicleAudioCommand::*;
        match command {
            Request(request) => self.push_request(request),
            StopChannel { handle } => self.stop(handle),
            SetChannelFrequency { handle, frequency } => self.set_frequency(handle, frequency as i32),
            UpdateChannel { handle, volume, pan } => {
                self.set_pan(handle, (128i32.wrapping_sub(pan as i32)).wrapping_mul(78));
                self.set_volume(handle, volume as i32);
            }
        }
    }

    /// 0040e290 submits these two requests before testing the projectile ray.
    pub fn projectile_fire(&mut self, held_model: i32) {
        if held_model == 0x1f8 {
            self.push(0x1c, 0xff, 0x1500);
        } else {
            self.push(0x19, 0xff, 0x1800);
        }
        self.push(0x13, 0x80, 0x2000);
    }
}

#[derive(Resource,Default)]
pub(crate) struct NativeAudioSupport;
pub struct GameAudioPlugin;

impl Plugin for GameAudioPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<NativeAudioSupport>();
        if app.is_plugin_added::<bevy::audio::AudioPlugin>() {
            app.add_audio_source::<PannedSound>();
        } else {
            // Offscreen jobs still register the same banks and record cues.
            // No output device or Bevy playback systems are installed.
            app.init_asset::<PannedSound>();
        }
        app.init_resource::<SoundCueQueue>()
            .init_resource::<MasterAudioGain>()
            .add_systems(Startup, register_sound_assets)
            .add_systems(PostUpdate, (play_sound_cues, apply_master_gain).chain())
            .add_systems(Update, apply_started_audio);
    }
}

fn pcm_samples(pcm: PcmWave<'_>) -> Result<Vec<i16>, String> {
    if pcm.channels != 1 || pcm.bits_per_sample != 16 || pcm.samples.len() % 2 != 0 || pcm.sample_rate == 0 {
        return Err("PC sound is not valid mono 16-bit PCM".into());
    }
    Ok(pcm.samples.chunks_exact(2).map(|b| i16::from_le_bytes([b[0],b[1]])).collect())
}

/// Bevy's normal AudioSink owns lifetime, volume and sample-rate control. A
/// registered stereo PCM source supplies the channel balance AudioSink lacks.
#[derive(Asset, TypePath, Clone)]
struct PannedSound {
    pulls:Arc<DecoderPulls>,
    samples: Arc<[i16]>,
    sample_rate: u32,
    looped: bool,
    pan: Arc<AtomicI32>,
}
struct PannedDecoder {
    sound: PannedSound,
    cursor: usize,
    last_pan: i32,
    gains: [f32; 2],
}
impl Decodable for PannedSound {
    type Decoder = PannedDecoder;
    fn decoder(&self) -> Self::Decoder {
        self.pulls.instances.fetch_add(1,Ordering::Relaxed);
        PannedDecoder { sound:self.clone(),cursor:0,last_pan:i32::MIN,gains:[1.0;2] }
    }
}
impl Iterator for PannedDecoder {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.sound.samples.is_empty() { return None; }
        if self.cursor == self.sound.samples.len()*2 {
            if !self.sound.looped { return None; }
            self.cursor=0;
        }
        let channel=self.cursor & 1;
        if channel == 0 {
            self.sound.pulls.frames.fetch_add(1,Ordering::Relaxed);
            if self.sound.samples[self.cursor/2]!=0{self.sound.pulls.nonzero_pcm_frames.fetch_add(1,Ordering::Relaxed);}
            let pan=self.sound.pan.load(Ordering::Relaxed);
            if pan != self.last_pan {
                self.gains=direct_sound_pan_gains(pan);
                self.last_pan=pan;
            }
        }
        let sample=f32::from(self.sound.samples[self.cursor/2]) / 32768.0;
        self.cursor+=1;
        Some(sample*self.gains[channel])
    }
}
impl Source for PannedDecoder {
    fn current_span_len(&self) -> Option<usize> {
        if self.sound.looped { None } else { Some(self.sound.samples.len()*2-self.cursor) }
    }
    fn channels(&self) -> ChannelCount { ChannelCount::new(2).unwrap() }
    fn sample_rate(&self) -> SampleRate { SampleRate::new(self.sound.sample_rate).unwrap() }
    fn total_duration(&self) -> Option<Duration> {
        (!self.sound.looped).then(||Duration::from_secs_f64(self.sound.samples.len() as f64 / f64::from(self.sound.sample_rate)))
    }
}
/// DirectSound attenuates one channel while leaving the other at full volume.
/// Center is unity on both channels, not an equal-power -3 dB crossfade.
fn direct_sound_pan_gains(pan: i32) -> [f32; 2] {
    let pan=pan.clamp(-10_000,10_000);
    let attenuation=if pan.abs()==10_000 {0.0} else {10.0f32.powf(-(pan.abs() as f32)/2000.0)};
    if pan<0 {[1.0,attenuation]} else {[attenuation,1.0]}
}

///Prepared decoded bank registration, not a stage/controller activation switch.
///The caller supplies live output policy explicitly; prepared asset bundles may
///have been decoded under probe policy and must not silently replace it.
pub struct PreparedAudioBank {
    incoming:GameAudio,
    sources:Option<Vec<(u32,PannedSound)>>,
    outgoing_policy:Option<AudioPlaybackPolicy>,
}
///A final admission token for the SAME exclusively owned World. Do not run a
///schedule, change resources/entities, or yield between admit and publish.
///No sample cursor is captured: this hands off logical commands and decoded PCM.
pub struct AdmittedAudioBank {
    incoming:GameAudio,
    sources:Option<Vec<(u32,PannedSound)>>,
    outgoing_voices:Vec<Entity>,
    outgoing_handles:Vec<Handle<PannedSound>>,
    world:bevy::ecs::world::WorldId,
}
fn prepared_sources(audio:&GameAudio)->Result<Vec<(u32,PannedSound)>,String>{
    let mut ids=audio.clips.keys().copied().collect::<Vec<_>>();ids.sort_unstable();
    ids.into_iter().map(|id|{
        let clip=&audio.clips[&id];
        if clip.sample_rate==0{return Err(format!("PC sound{id} has zero sample rate"))}
        Ok((id,PannedSound{pulls:clip.pulls.clone(),samples:clip.samples.clone(),sample_rate:clip.sample_rate,
            looped:clip.looped,pan:clip.pan.clone()}))
    }).collect()
}
fn register_prepared_sources(audio:&mut GameAudio,sources:&mut Assets<PannedSound>,prepared:Vec<(u32,PannedSound)>){
    audio.handles=prepared.into_iter().map(|(id,sound)|(id,sources.add(sound))).collect();
}
fn audio_assets_available(world:&World)->Result<bool,String>{
    let available=world.contains_resource::<Assets<PannedSound>>();
    let has_voice=world.iter_entities().any(|entity|entity.contains::<SoundVoice>());
    if !available && (has_voice || world.get_resource::<GameAudio>().is_some_and(|audio|!audio.handles.is_empty()||!audio.playing.is_empty())) {
        return Err("audio asset store missing while outgoing bank still owns voices/assets".into())
    }
    if has_voice && !world.contains_resource::<GameAudio>() {
        return Err("outgoing sound voices have no owning GameAudio bank".into())
    }
    Ok(available)
}
impl PreparedAudioBank {
    pub fn prepare(world:&World,mut incoming:GameAudio,policy:AudioPlaybackPolicy)->Result<Self,String>{
        if !incoming.handles.is_empty()||!incoming.playing.is_empty(){return Err("incoming audio bank must be decoded CPU content, not a live asset/voice owner".into())}
        incoming.enabled=policy.enabled;incoming.silent_probe=policy.silent_probe;
        let prepared=prepared_sources(&incoming)?;
        let sources=audio_assets_available(world)?.then_some(prepared);
        Ok(Self{incoming,sources,outgoing_policy:world.get_resource::<GameAudio>().map(GameAudio::playback_policy)})
    }
    ///Final read-only ownership validation, immediately before the enclosing
    ///exclusive commit. Any failure leaves cues, assets, bank and voices intact.
    pub fn admit(self,world:&World)->Result<AdmittedAudioBank,String>{
        if audio_assets_available(world)?!=self.sources.is_some(){return Err("audio backend availability changed after preparation".into())}
        if world.get_resource::<GameAudio>().map(GameAudio::playback_policy)!=self.outgoing_policy {
            return Err("live audio policy/owner changed after preparation".into());
        }
        let mut voices=std::collections::HashSet::new();
        let mut handles=Vec::new();
        if let Some(old)=world.get_resource::<GameAudio>() {
            let assets=world.get_resource::<Assets<PannedSound>>();
            let mut unique_handles=std::collections::HashSet::new();
            for (&id,handle) in &old.handles {
                let clip=old.clips.get(&id).ok_or("outgoing audio handle has no decoded clip owner")?;
                let sound=assets.and_then(|assets|assets.get(handle)).ok_or("outgoing audio handle has no live source asset")?;
                if !unique_handles.insert(handle.id()) {return Err("outgoing audio channels alias an owned asset".into());}
                if !Arc::ptr_eq(&clip.samples,&sound.samples)||!Arc::ptr_eq(&clip.pan,&sound.pan)
                    ||clip.sample_rate!=sound.sample_rate||clip.looped!=sound.looped {
                    return Err("outgoing audio source differs from its decoded bank owner".into());
                }
                handles.push(handle.clone());
            }
            for entity in world.iter_entities().filter(|e|e.contains::<SoundVoice>()) {
                let marker=entity.get::<SoundVoice>().expect("filtered voice");
                if !old.clips.contains_key(&marker.id) {return Err("outgoing sound voice has no decoded channel owner".into());}
                if let Some(player)=entity.get::<AudioPlayer<PannedSound>>() {
                    if old.handles.get(&marker.id)!=Some(&player.0) {return Err("outgoing sound voice uses a foreign source handle".into());}
                }
                voices.insert(entity.id());
            }
            for (&id,voice) in &old.playing {
                //A completed DESPAWN voice can disappear before the map's next
                //maintenance. A still-live map entry must be owned correctly.
                if let Ok(entity)=world.get_entity(voice.entity) {
                    if entity.get::<SoundVoice>().map(|v|v.id)!=Some(id) {return Err("outgoing playing map references a foreign live entity".into());}
                    if entity.get::<AudioPlayer<PannedSound>>().is_some_and(|player|old.handles.get(&id)!=Some(&player.0)) {return Err("outgoing playing map references a foreign asset".into());}
                    voices.insert(voice.entity);
                }
            }
        }
        Ok(AdmittedAudioBank{incoming:self.incoming,sources:self.sources,
            outgoing_voices:voices.into_iter().collect(),outgoing_handles:handles,world:world.id()})
    }
    pub fn apply(self,world:&mut World)->Result<(),String>{
        self.admit(world)?.publish(world);Ok(())
    }
}
impl AdmittedAudioBank {
    ///Infallible publication inside the SAME uninterrupted exclusive commit.
    ///Only cached PCM is registered. No decoding, file IO, validation or cue
    ///draining occurs here. The caller must honor the admit/publish barrier.
    pub fn publish(mut self,world:&mut World){
        debug_assert_eq!(self.world,world.id(),"admitted audio token used with another World");
        if let Some(prepared)=self.sources.take(){
            register_prepared_sources(&mut self.incoming,&mut world.resource_mut::<Assets<PannedSound>>(),prepared);
        }
        for entity in self.outgoing_voices {
            if let Some(sink)=world.get::<AudioSink>(entity){sink.stop();}
            world.despawn(entity);
        }
        world.remove_resource::<GameAudio>();
        if let Some(mut sources)=world.get_resource_mut::<Assets<PannedSound>>(){
            for handle in self.outgoing_handles{sources.remove(handle.id());}
        }
        let count=self.incoming.handles.len();let policy=self.incoming.playback_policy();
        world.insert_resource(self.incoming);
        info!("registered {count} original PC PCM sounds for Bevy playback (enabled={}, silent_probe={})",policy.enabled,policy.silent_probe);
        //Master gain, queue order, and incoming pending_restore remain untouched.
    }
}

fn register_sound_assets(mut audio:ResMut<GameAudio>,mut sources:ResMut<Assets<PannedSound>>){
    //An entry committed before Startup may already have registered this bank.
    if !audio.handles.is_empty(){return}
    match prepared_sources(&audio){
        Ok(prepared)=>register_prepared_sources(&mut audio,&mut sources,prepared),
        Err(error)=>error!("PC sound registration: {error}"),
    }
}

fn play_sound_cues(
    mut commands: Commands,
    master: Res<MasterAudioGain>,
    mut cues: ResMut<SoundCueQueue>,
    mut audio: ResMut<GameAudio>,
    mut sinks: Query<&mut AudioSink>,
    voices: Query<&SoundVoice>,
    phase: Option<Res<State<crate::game::GamePhase>>>,
) {
    let paused=phase.as_ref().is_some_and(|phase|*phase.get()==crate::game::GamePhase::Paused);
    let was_paused=audio.menu_suspended;
    if paused&&!was_paused {
        //44AA50→4280E0: stop every channel; only active L_* loops resume.
        //A submitted voice awaiting its Bevy sink is accepted asynchronous
        //intent, whereas a vanished entity or finished sink is not active.
        audio.resumable_loops=audio.playing.iter().filter_map(|(&id,voice)|{
            if !audio.clips.get(&id).is_some_and(|clip|clip.looped)
                || voices.get(voice.entity).is_err(){return None}
            let active=match sinks.get(voice.entity){
                Ok(sink)=>!sink.empty()&&!sink.is_paused(),
                Err(_)=>!voice.sink_ready,
            };
            active.then_some(id)
        }).collect();
        //An inactive output channel must not survive through a later save/load.
        //Disabled-output probes deliberately retain logical intent: they have
        //no device voices from which to infer source GetStatus.
        if audio.enabled{audio.looping=audio.resumable_loops.clone();}
        for (_,voice) in audio.playing.drain(){
            if let Ok(sink)=sinks.get_mut(voice.entity){sink.stop();}
            commands.entity(voice.entity).try_despawn();
        }
    }
    let resume=was_paused&&!paused&&phase.as_ref().is_none_or(|phase|*phase.get()==crate::game::GamePhase::Playing);
    if was_paused&&!paused&&!resume {
        let abandoned=std::mem::take(&mut audio.resumable_loops);
        for id in abandoned{audio.looping.remove(&id);}
    }
    audio.menu_suspended=paused;
    let mut commands_in_order = Vec::new();
    if let Some(saved)=audio.pending_restore.take() {
        for (_,voice) in audio.playing.drain() {
            if let Ok(sink)=sinks.get_mut(voice.entity) {sink.stop();}
            commands.entity(voice.entity).try_despawn();
        }
        audio.controls=saved.controls;
        audio.looping=saved.loops;
        for (&id,clip) in &audio.clips {
            clip.pan.store(audio.controls.get(&id).and_then(|c|c.pan_db).unwrap_or(0),Ordering::Relaxed);
        }
        if paused {audio.resumable_loops=audio.looping.clone();}
        else {commands_in_order.extend(audio.looping.iter().copied().map(|id|SoundCommand::RestoreLoop{id}));}
        commands_in_order.extend(saved.pending);
    } else if resume {
        commands_in_order.extend(audio.resumable_loops.iter().copied().map(|id|SoundCommand::RestoreLoop{id}));
    }
    if !paused {audio.resumable_loops.clear();}
    commands_in_order.append(&mut cues.0);
    for command in commands_in_order {
        let (command,restoring)=match command {
            SoundCommand::RestoreLoop{id}=>(SoundCommand::Play(SoundRequest{id,volume:255,pitch:6144}),true),
            command=>(command,false),
        };
        match command {
            SoundCommand::Play(cue) => {
                let Some(clip) = audio.clips.get(&cue.id) else {
                    audio.delivery.record(cue.id,"missing_sample",None);
                    warn!("PC sound ID {} has no loaded stage sample", cue.id);
                    continue;
                };
                if !restoring {info!(
                    "PC sound {} ({}) volume={} pitch={}",
                    cue.id, clip.name, cue.volume, cue.pitch
                );}
                let looped = clip.looped;
                let sample_rate = clip.sample_rate;
                // A play request rewinds this fixed-ID buffer and sets its
                // volume. It leaves any earlier explicit frequency intact.
                let hundredths_db = if restoring {
                    audio.controls.get(&cue.id).and_then(|c|c.volume_db).unwrap_or(0)
                } else {pc_direct_sound_volume(PC_MASTER_SOUND_WORD,cue.volume).clamp(-10_000,0)};
                let control = audio.controls.entry(cue.id).or_default();
                control.volume_db = Some(hundredths_db);
                let frequency = control.frequency_hz.unwrap_or(sample_rate);
                if restoring {info!("restored native loop{} volume_db={hundredths_db} frequency={frequency}",cue.id);}
                if looped {
                    audio.looping.insert(cue.id);
                    if paused{audio.resumable_loops.insert(cue.id);}
                }
                //Controls and explicit stop requests still apply while paused;
                //one-shots are consumed, never replayed when the menu closes.
                if paused || !audio.enabled {
                    let outcome=if paused{"paused"}else{"disabled"};audio.delivery.record(cue.id,outcome,None);continue;
                }
                let Some(handle) = audio.handles.get(&cue.id).cloned() else {
                    audio.delivery.record(cue.id,"missing_registered_source",None);
                    warn!("PC sound ID {} has no registered Bevy audio source", cue.id);
                    continue;
                };
                if let Some(previous) = audio.playing.remove(&cue.id) {
                    if let Ok(sink) = sinks.get_mut(previous.entity) { sink.stop(); }
                    commands.entity(previous.entity).try_despawn();
                }
                // 00442600 does not derive frequency from request.pitch.
                let volume = mastered_volume(audio.silent_probe, hundredths_db, master.0);
                let settings = (if looped {
                    // Loop inside the decoder: rodio repeat_infinite buffers
                    // samples and would bake the first pan into later loops.
                    PlaybackSettings::ONCE
                } else {
                    PlaybackSettings::DESPAWN
                })
                .with_volume(volume)
                .with_speed(frequency as f32 / sample_rate as f32);
                let entity = commands
                    .spawn((AudioPlayer::<PannedSound>(handle), settings, SoundVoice { id: cue.id }))
                    .id();
                audio.playing.insert(cue.id, PlayingVoice { entity, settings, sink_ready: false });
                let outcome=if audio.silent_probe{"submitted_silent_probe"}else if volume.to_linear()==0.0{"submitted_zero_gain"}else{"submitted"};
                audio.delivery.record(cue.id,outcome,Some(volume.to_linear()));
            }
            SoundCommand::RestoreLoop {..} => unreachable!("restore command normalized before dispatch"),
            SoundCommand::Stop { handle } => {
                let Ok(id) = u32::try_from(handle) else { continue; };
                if !audio.clips.contains_key(&id) { continue; }
                info!("PC sound {id} stop");
                audio.looping.remove(&id);
                audio.resumable_loops.remove(&id);
                if let Some(voice) = audio.playing.remove(&id) {
                    if let Ok(sink) = sinks.get_mut(voice.entity) { sink.stop(); }
                    commands.entity(voice.entity).try_despawn();
                }
            }
            SoundCommand::SetVolume { handle, level } => {
                let Ok(id) = u32::try_from(handle) else { continue; };
                if !audio.clips.contains_key(&id) { continue; }
                let hundredths_db =
                    pc_update_sound_volume(PC_MASTER_SOUND_WORD, level as u32).clamp(-10_000, 0);
                info!("PC sound {id} volume level={level} direct_sound={hundredths_db}");
                audio.controls.entry(id).or_default().volume_db = Some(hundredths_db);
                let volume = mastered_volume(audio.silent_probe, hundredths_db, master.0);
                if let Some(voice) = audio.playing.get_mut(&id) {
                    voice.settings.volume = volume;
                    if let Ok(mut sink) = sinks.get_mut(voice.entity) {
                        sink.set_volume(volume);
                        voice.sink_ready = true;
                    } else if !voice.sink_ready {
                        commands.entity(voice.entity).try_insert(voice.settings);
                    }
                }
            }
            SoundCommand::SetPan { handle, hundredths_db } => {
                let Ok(id)=u32::try_from(handle) else {continue;};
                let Some(clip)=audio.clips.get(&id) else {continue;};
                let pan=hundredths_db.clamp(-10_000,10_000);
                clip.pan.store(pan,Ordering::Relaxed);
                audio.controls.entry(id).or_default().pan_db=Some(pan);
                info!("PC sound {id} pan direct_sound={pan}");
            }
            SoundCommand::SetFrequency { handle, hertz } => {
                let Ok(id) = u32::try_from(handle) else { continue; };
                let Some(sample_rate) = audio.clips.get(&id).map(|clip| clip.sample_rate) else {
                    continue;
                };
                let hertz = hertz.clamp(100, 100_000) as u32;
                info!("PC sound {id} frequency={hertz}");
                audio.controls.entry(id).or_default().frequency_hz = Some(hertz);
                if let Some(voice) = audio.playing.get_mut(&id) {
                    let speed = hertz as f32 / sample_rate as f32;
                    voice.settings.speed = speed;
                    if let Ok(sink) = sinks.get_mut(voice.entity) {
                        sink.set_speed(speed);
                        voice.sink_ready = true;
                    } else if !voice.sink_ready {
                        commands.entity(voice.entity).try_insert(voice.settings);
                    }
                }
            }
        }
    }
}

fn mastered_volume(silent:bool,db:i32,gain:f32)->Volume {
    Volume::Linear(output_volume(silent,db).to_linear()*gain.clamp(0.0,1.0))
}
fn apply_master_gain(
    master:Res<MasterAudioGain>, mut audio:ResMut<GameAudio>, mut commands:Commands,
    mut sinks:Query<&mut AudioSink>,
) {
    if !master.is_changed(){return;}
    let levels:Vec<_>=audio.controls.iter().filter_map(|(&id,c)|c.volume_db.map(|db|(id,db))).collect();
    let silent=audio.silent_probe;
    for (id,db) in levels {
        if let Some(voice)=audio.playing.get_mut(&id){
            let volume=mastered_volume(silent,db,master.0);voice.settings.volume=volume;
            if let Ok(mut sink)=sinks.get_mut(voice.entity){sink.set_volume(volume);}
            else if !voice.sink_ready {commands.entity(voice.entity).try_insert(voice.settings);}
        }
    }
}

fn output_volume(silent_probe: bool, hundredths_db: i32) -> Volume {
    if silent_probe { Volume::Linear(0.0) }
    else { Volume::Decibels(hundredths_db as f32 / 100.0) }
}

fn apply_started_audio(
    mut audio: ResMut<GameAudio>,
    mut started: Query<(Entity, &SoundVoice, &mut AudioSink), Added<AudioSink>>,
) {
    for (entity, voice, mut sink) in &mut started {
        let Some(playing) = audio.playing.get_mut(&voice.id) else { continue; };
        if playing.entity != entity { continue; }
        playing.sink_ready = true;
        sink.set_volume(playing.settings.volume);
        sink.set_speed(playing.settings.speed);
        info!("Bevy audio sink started for PC sound {}", voice.id);
    }
}

/// Device-independent probe of the registered decoder and ordered command
/// bridge. Listening/device capture remains a separate verification boundary.
pub fn verify_vehicle_audio_boundary() -> Result<(), String> {
    use fighting_force_pc_core::pc_vehicle_audio::VehicleAudioCommand;
    let mut queue=SoundCueQueue::default();
    queue.push_vehicle_command(VehicleAudioCommand::UpdateChannel {handle:244,volume:201,pan:64});
    if queue.0 != [SoundCommand::SetPan {handle:244,hundredths_db:4992},SoundCommand::SetVolume {handle:244,level:201}] {
        return Err("vehicle channel bridge lost original pan/volume order".into());
    }
    let pan=Arc::new(AtomicI32::new(0));
    let source=PannedSound {pulls:Default::default(),samples:Arc::from([16384i16]),sample_rate:22050,looped:true,pan:pan.clone()};
    let mut decoder=source.decoder();
    if [decoder.next(),decoder.next()] != [Some(0.5),Some(0.5)] {return Err("center pan changed mono amplitude".into());}
    pan.store(10_000,Ordering::Relaxed);
    if [decoder.next(),decoder.next()] != [Some(0.0),Some(0.5)] {return Err("live right pan did not survive loop boundary".into());}
    pan.store(-10_000,Ordering::Relaxed);
    if [decoder.next(),decoder.next()] != [Some(0.5),Some(0.0)] {return Err("live left pan did not survive loop boundary".into());}
    let gains=direct_sound_pan_gains(2000);
    if (gains[0]-0.1).abs()>0.000001 || gains[1]!=1.0 {return Err("DirectSound channel attenuation differs".into());}
    let one_shot=PannedSound {looped:false,..source};
    let mut decoder=one_shot.decoder();
    if decoder.channels().get()!=2 || decoder.sample_rate().get()!=22050 || decoder.by_ref().count()!=2 || decoder.next().is_some() {
        return Err("stereo decoder changed sample count or metadata".into());
    }
    Ok(())
}

/// Stage ambience is a stage lifetime, not every pause/resume transition.
pub fn start_stage_ambient(
    stage:Res<crate::content::StageBlueprint>,mut run:ResMut<crate::stage_flow::StageRun>,
    mut cues:ResMut<SoundCueQueue>,
    mut shared:ResMut<crate::game::vulkan_bootstrap::SharedStageAudio>,
) {
    if !run.started || run.ambient_started {return;}
    let Some(index)=stage.stage_id.campaign_index() else {return;};
    shared.reset();
    shared.start(index,&mut cues);
    run.ambient_started=true;
}










///SoundCueQueue may be temporarily borrowed out through resource_scope while
///canonical runtime runs. Plugin marker proves the ordinary audio schedule;
///do not manually consume/flush the queue from cinematic code.
pub(crate) fn preflight_native_audio(world:&World,policy:AudioPlaybackPolicy)->Result<(),String>{
    if !world.contains_resource::<NativeAudioSupport>()||!world.contains_resource::<MasterAudioGain>(){return Err("native cinematic audio needs installed GameAudioPlugin".into())}
    if policy.enabled&&!policy.silent_probe&&!world.contains_resource::<Assets<PannedSound>>(){return Err("live cinematic sound output has no native source store".into())}
    audio_assets_available(world)?;Ok(())
}






#[path = "game_audio_checkpoint.rs"]
mod checkpoint;

///CPU scratch execution of cached cinematic activation: no audio delivery runs.
pub(crate) fn install_checkpoint_scratch_audio(live:&World,scratch:&mut World)->Result<(),String>{
    let policy=live.get_resource::<GameAudio>().ok_or("cinematic checkpoint requires live audio policy owner")?.playback_policy();
    preflight_native_audio(live,policy)?;
    scratch.insert_resource(NativeAudioSupport);
    scratch.insert_resource(MasterAudioGain(live.resource::<MasterAudioGain>().0));
    scratch.init_resource::<SoundCueQueue>();
    let mut audio=GameAudio::empty(policy.enabled);audio.silent_probe=policy.silent_probe;scratch.insert_resource(audio);
    if live.contains_resource::<Assets<PannedSound>>(){scratch.init_resource::<Assets<PannedSound>>();}
    Ok(())
}
pub(crate) fn take_checkpoint_scratch_audio(scratch:&mut World)->Result<GameAudio,String>{
    let mut audio=scratch.remove_resource::<GameAudio>().ok_or("scratch cinematic bank absent")?;
    if !audio.playing.is_empty()||scratch.iter_entities().any(|e|e.contains::<SoundVoice>()){return Err("scratch cinematic preparation unexpectedly delivered audio".into());}
    audio.handles.clear();Ok(audio)
}


