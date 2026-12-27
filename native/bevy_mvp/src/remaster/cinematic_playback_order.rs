//! One authored-scene clock and the441720 service order.
use crate::{cinematic_assets::Cinematic, finale_flow::SceneOutcome};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlaybackStatus { Running, Finished(SceneOutcome), Failed }
///Source identity supplies an immutable authored endpoint, never another clock.
pub(crate) trait AuthoredScene:Copy {
    fn authored_duration(self)->Result<usize,String>;
}
impl AuthoredScene for Cinematic {
    fn authored_duration(self)->Result<usize,String>{Ok(self.duration())}
}
impl AuthoredScene for crate::campaign_scene_assets::CampaignScene {
    fn authored_duration(self)->Result<usize,String>{
        match self {
            Self::Introduction=>Ok(crate::intro_c1_descriptor::DURATION),
            Self::Transition(kind)=>{
                let mut matches=crate::interstage_descriptors::INTERSTAGE.iter().filter(|d|d.scene==kind);
                let descriptor=matches.next().ok_or("campaign scene has no authored descriptor")?;
                if matches.next().is_some(){return Err("campaign scene has duplicate authored descriptors".into())}
                if descriptor.camera_limit==0||descriptor.camera_limit>descriptor.duration{
                    return Err("campaign scene camera limit exceeds authored endpoint".into())
                }
                Ok(descriptor.duration)
            }
        }
    }
}
fn duration<K:AuthoredScene>(scene:K)->Result<usize,String>{
    let duration=scene.authored_duration()?;
    if duration==0{return Err("authored scene duration must be positive".into())}
    Ok(duration)
}
///One shared implementation for endings and campaign scenes. Duration is
///immutable descriptor data; next_tick remains the sole simulation clock.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AuthoredPlayback<K:AuthoredScene> {
    cinematic: K,
    duration:usize,
    next_tick: usize,
    status: PlaybackStatus,
}
///All services operate synchronously on their canonical owners. Preflight must
///validate actual scene/terrain/sky/effect/item/audio resources before teardown.
///The renderer publishes a snapshot before the two pool updates, as441720 does.
pub(crate) trait PlaybackServices<K:AuthoredScene=Cinematic> {
    fn prepare(&mut self, cinematic: K) -> Result<(), String>;
    fn sample_camera(&mut self, cinematic: K, tick: usize) -> Result<(), String>;
    fn timeline(&mut self, cinematic: K, tick: usize) -> Result<(), String>;
    fn advance_world(&mut self, draw_frame: usize) -> Result<(), String>;
    fn publish_scene(&mut self, draw_frame: usize) -> Result<(), String>;
    fn advance_effects(&mut self) -> Result<(), String>;
    fn advance_items(&mut self) -> Result<(), String>;
    fn skip_requested(&mut self) -> Result<bool, String>;
    ///Stop source audio and perform the scene's source exit cleanup. The finale
    ///owner also cleans/replaces the Island when scene7's prior-skip guard wins.
    fn finish(&mut self, cinematic: K, outcome: SceneOutcome) -> Result<(), String>;
}
impl<K:AuthoredScene> AuthoredPlayback<K> {
    pub(crate) fn begin(cinematic: K, services: &mut impl PlaybackServices<K>) -> Result<Self, String> {
        let duration=duration(cinematic)?;
        services.prepare(cinematic)?;
        //432680, called by441720 before resources/timeline setup, resetsC5B560.
        Ok(Self { cinematic, duration, next_tick: 0, status: PlaybackStatus::Running })
    }
    pub(crate) fn next_tick(&self) -> usize { self.next_tick }
    pub(crate) fn status(&self) -> PlaybackStatus { self.status }
    pub(crate) fn advance(&mut self, services: &mut impl PlaybackServices<K>) -> Result<PlaybackStatus, String> {
        match self.status {
            PlaybackStatus::Finished(_) => return Ok(self.status),
            PlaybackStatus::Failed => return Err("cinematic has a failed partial frame and requires entry reconstruction".into()),
            PlaybackStatus::Running => {}
        }
        match self.advance_frame(services) {
            Ok(status) => { self.status = status; Ok(status) }
            Err(error) => { self.status = PlaybackStatus::Failed; Err(error) }
        }
    }
    fn advance_frame(&mut self, services: &mut impl PlaybackServices<K>) -> Result<PlaybackStatus, String> {
        let draw_frame=self.next_tick.checked_add(1).ok_or("authored scene frame overflow")?;
        if draw_frame>self.duration{return Err("cinematic exceeded its authored endpoint".into())}
        services.sample_camera(self.cinematic, self.next_tick)?;
        services.timeline(self.cinematic, self.next_tick)?;
        self.next_tick = draw_frame;
        //442170 is platform message dispatch. Bevy InputPlugin has already
        //captured this update; consume its snapshot only at skip_requested.
        services.advance_world(self.next_tick)?;
        services.publish_scene(self.next_tick)?;
        services.advance_effects()?;
        services.advance_items()?;
        let remaining = self.duration.checked_sub(self.next_tick)
            .ok_or("cinematic exceeded its authored endpoint")?;
        // The apparent source fade target44E1B0 is RET in this executable.
        //Source polls all skip inputs BEFORE testing the natural endpoint.
        let outcome = if services.skip_requested()? { Some(SceneOutcome::Skipped) }
            else if remaining == 0 { Some(SceneOutcome::TimedOut) } else { None };
        if let Some(outcome) = outcome {
            services.finish(self.cinematic, outcome)?;
            return Ok(PlaybackStatus::Finished(outcome));
        }
        Ok(PlaybackStatus::Running)
    }
}

impl<K:AuthoredScene> AuthoredPlayback<K> {
    pub(crate) fn cinematic(&self)->K{self.cinematic}
    ///Validated semantic clock restore only; no input/timeline/service replay.
    pub(crate) fn restore_semantic(cinematic:K,next_tick:usize,status:PlaybackStatus)->Result<Self,String>{
        let end=duration(cinematic)?;
        let valid=match status{PlaybackStatus::Running=>next_tick<end,PlaybackStatus::Finished(SceneOutcome::Skipped)=>(1..=end).contains(&next_tick),PlaybackStatus::Finished(SceneOutcome::TimedOut)=>next_tick==end,PlaybackStatus::Failed=>false};
        if !valid{return Err("invalid/partial cinematic clock checkpoint".into());}
        Ok(Self{cinematic,duration:end,next_tick,status})
    }
}

impl<K:AuthoredScene> AuthoredPlayback<K> {
    pub(crate) fn checkpoint_fields(&self)->(K,usize,PlaybackStatus){let Self{cinematic,duration:_,next_tick,status}=self;(*cinematic,*next_tick,*status)}
}

///Keep all ending callers/checkpoint signatures source-compatible. The ending
///Cinematic enum and its existing wire tags are deliberately unchanged.
pub(crate) type CinematicPlayback=AuthoredPlayback<Cinematic>;
pub(crate) type CampaignPlayback=AuthoredPlayback<crate::campaign_scene_assets::CampaignScene>;

