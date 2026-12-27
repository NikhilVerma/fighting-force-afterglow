//!Child of campaign_scene_host. Full stable-session capture and accepted restore.
use super::*;
use serde::{Serialize,Deserialize};
use crate::{campaign_session_snapshot::SessionSnapshot,content_receipts::{ContentReceipts,SavedSource},
    cinematic_playback_order::PlaybackStatus,cinematic_runtime::CanonicalPools,enemy_combat::CombatSaveState};
#[derive(Clone,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
struct View {size:[i32;2],projection32:[u32;4],projection64:[u64;2],center:u32,fog:bool,capability:bool,shade:u32,shift:u32}
impl View {
 fn capture(s:&ViewSettings)->Result<Self,String>{let c=s.constants;let v=Self{size:[s.output.width,s.output.height],projection32:[c.near.to_bits(),c.depth_scale.to_bits(),c.reciprocal_scale.to_bits(),c.focal_scale.to_bits()],projection64:[c.width_factor.to_bits(),c.height_factor.to_bits()],center:s.center_shift.to_bits(),fog:s.fog.enabled,capability:s.fog.capability,shade:s.prior_shade.start.to_bits(),shift:s.prior_shade.shift};v.prepare()?;Ok(v)}
 fn prepare(&self)->Result<ViewSettings,String>{let s=ViewSettings{output:crate::cinematic_viewport::OutputSize{width:self.size[0],height:self.size[1]},constants:crate::cinematic_viewport::ProjectionConstants{near:f32::from_bits(self.projection32[0]),depth_scale:f32::from_bits(self.projection32[1]),reciprocal_scale:f32::from_bits(self.projection32[2]),focal_scale:f32::from_bits(self.projection32[3]),width_factor:f64::from_bits(self.projection64[0]),height_factor:f64::from_bits(self.projection64[1])},center_shift:f32::from_bits(self.center),fog:crate::cinematic_render_policy::Inputs{enabled:self.fog,capability:self.capability},prior_shade:crate::cinematic_render_policy::Shade{start:f32::from_bits(self.shade),shift:self.shift}};
 if !s.prior_shade.start.is_finite(){return Err("saved campaign shade is nonfinite".into())}cinematic_frame_assembler::prepare_projection(27,100,&s)?;Ok(s)}
}
#[derive(Clone,Copy,Serialize,Deserialize)]#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]enum SavedPurpose{NewCampaign,CampaignClear{source_index:u8}}
#[derive(Clone,Serialize,Deserialize)]#[serde(deny_unknown_fields)]struct Context{stage_progress:i32,matrix_mode:i32,player0_xz:[i32;2]}
impl Context{fn capture(c:RenderContext)->Self{let RenderContext{stage_progress,matrix_mode,player0_xz}=c;Self{stage_progress,matrix_mode,player0_xz}}fn prepare(&self)->RenderContext{RenderContext{stage_progress:self.stage_progress,matrix_mode:self.matrix_mode,player0_xz:self.player0_xz}}}
#[derive(Clone,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
pub(crate) struct Snapshot {version:u32,purpose:SavedPurpose,target:String,carry:crate::stage_entry::SavedCampaignState,previous:crate::stage_entry::SavedStageEntry,
 session:SessionSnapshot,view:View,context:Context,last_held:u32,wait_for_release:bool,exe_digest:[u8;32],offsets_digest:[u8;32],sources:Vec<SavedSource>}
fn offset_digest(offsets:&RenderOffsets)->[u8;32]{let mut h=blake3::Hasher::new();for n in offsets.snapshot(){h.update(&n.to_le_bytes());}*h.finalize().as_bytes()}
#[derive(Resource,Default)]pub(crate) struct CampaignCheckpointFinalizerInstalled;
#[derive(Resource)]struct PendingRestore{host:CampaignSceneHost,view:NativeViewState}
pub(crate) fn checkpoint_capture_ready(world:&World)->Result<(),String>{
 if world.contains_resource::<PendingRestore>(){return Err("campaign checkpoint publication is pending".into())}
 if let Some(h)=world.get_resource::<CampaignSceneHost>(){if h.error.is_some(){return Err("failed campaign scene has no accepted semantic checkpoint".into())}if h.phase!=HostPhase::Playing{return Err("campaign accepted stage/scene transition is still publishing; retry capture at stable boundary".into())}}
 Ok(())
}
pub(crate) fn capture_checkpoint(world:&World)->Result<Option<Snapshot>,String>{
 checkpoint_capture_ready(world)?;let Some(h)=world.get_resource::<CampaignSceneHost>()else{return Ok(None)};
 if world.get_resource::<State<GamePhase>>().is_none_or(|p|*p.get()!=GamePhase::Cinematic){return Err("active campaign scene lacks Cinematic phase".into())}
 let CampaignSceneHost{purpose,target,carry,previous,phase:_,assets,actor_assets,session,view:_,prepared:_,settings,context,exe,repository:_,receipts,last_held,wait_for_release,error:_,publication:_,handoff_release:_}=h;
 let session=session.as_ref().ok_or("stable campaign scene lacks its source session")?;
 let kinds=session.scene.intro_actors.as_ref().map(|a|a.players.iter().map(|p|p.kind).collect::<Vec<_>>()).unwrap_or_default();
 let snapshot=Snapshot{version:1,purpose:match purpose{Purpose::NewCampaign=>SavedPurpose::NewCampaign,Purpose::CampaignClear{source_index}=>SavedPurpose::CampaignClear{source_index:u8::try_from(*source_index).map_err(|_|"campaign source index exceedsbyte")?}},target:target.as_str().into(),carry:crate::stage_entry::SavedCampaignState::from_runtime(*carry)?,previous:previous.checkpoint_descriptor()?,
 session:SessionSnapshot::capture(session,exe,assets,actor_assets.as_ref(),&kinds,world.resource::<WorldItems>(),world.resource::<WorldEffects>(),world.resource::<CombatDirector>().rng_state())?,view:View::capture(settings)?,context:Context::capture(*context),last_held:*last_held,wait_for_release:*wait_for_release,exe_digest:*blake3::hash(exe).as_bytes(),offsets_digest:offset_digest(world.resource::<RenderOffsets>()),sources:receipts.saved_sources()?};
 snapshot.validate(previous)?;Ok(Some(snapshot))
}
impl Snapshot {
 pub(crate) fn upgrade_menu_background(
     &mut self, saved: &crate::stage_entry::SavedStageEntry, current: &LoadedStageEntry,
 ) -> Result<(), String> {
     if self.previous != *saved {
         return Err("campaign continuation previous recipe differs from saved background domain".into());
     }
     self.previous = current.checkpoint_descriptor()?;
     Ok(())
 }
 fn validate(&self,previous:&LoadedStageEntry)->Result<(CampaignScene,StageId,CampaignState,Purpose),String>{
 if self.version!=1||self.sources.is_empty(){return Err("unsupported/incomplete campaign host snapshot".into())}
 if previous.checkpoint_descriptor()!=Ok(self.previous.clone()){return Err("campaign continuation previous recipe differs from saved background domain".into())}
 let(scene,players)=self.session.source_context()?;let target=StageId::parse(&self.target)?;let carry=self.carry.to_runtime()?;
 if players!=scene_players(carry)?{return Err("saved scene and destination fighters differ".into())}
 let purpose=match self.purpose{SavedPurpose::NewCampaign=>{if scene!=CampaignScene::Introduction||target.as_str()!="11"{return Err("fresh campaign continuation is not C1→Stage11".into())}Purpose::NewCampaign},SavedPurpose::CampaignClear{source_index}=>{
 let from=usize::from(source_index);if previous.stage().campaign_index()!=Some(from)||scene_after_clear(from,target.campaign_index().ok_or("campaign target catalog identity absent")?)?!=Some(scene){return Err("saved campaign continuation differs from source441C60 route".into())}Purpose::CampaignClear{source_index:from}}};
 if self.wait_for_release&&self.last_held==0{return Err("campaign release guard has no held entry input".into())}
 self.view.prepare()?;Ok((scene,target,carry,purpose))
 }
}
type CampaignPublication = (
    cinematic_frame_assembler::PreparedCinematicFrame,
    crate::cinematic_pool_draws::PreparedPoolDraws,
    crate::cinematic_actor_composition::ResolvedIntroActors,
);

/// Build the retained publication in scratch and validate its live destination.
pub(crate) fn admit_retained_projection(
    world: &World,
    assets: &CampaignSceneResources,
    session: &CampaignSession,
    graphics: PreparedNativeBackend,
    actors: Option<PreparedCinematicActors>,
    publication: Option<CampaignPublication>,
    offsets: &RenderOffsets,
) -> Result<
    (
        crate::cinematic_native_backend::AdmittedNativeProjection,
        crate::game_audio::GameAudio,
    ),
    String,
> {
    use crate::campaign_scene_runtime::CampaignBackend;
    let mut scratch = World::new();
    scratch.init_resource::<Assets<Mesh>>();
    scratch.init_resource::<Assets<Image>>();
    scratch.init_resource::<Assets<crate::cinematic_projection::CinematicMaterial>>();
    scratch.init_resource::<Assets<ColorMaterial>>();
    scratch.insert_resource(State::new(GamePhase::Cinematic));
    scratch.insert_resource(FrameCount(world.resource::<FrameCount>().0));
    scratch.insert_resource(offsets.clone());
    crate::game_audio::install_checkpoint_scratch_audio(world, &mut scratch)?;
    if world.contains_resource::<crate::impact_visual::encoded_billboards::EncodedBillboardSupport>() {
        scratch.init_resource::<crate::impact_visual::encoded_billboards::EncodedBillboardSupport>();
    }
    let borrowed = crate::cinematic_view_isolation::mirror_after_release(world, &mut scratch)?;
    let mut view = NativeViewState::default();
    {
        let mut backend = CampaignBevyBackend {
            base: BevyBackend { world: &mut scratch, view: &mut view, prepared: Some(graphics) },
            prepared_actors: actors,
        };
        backend.preflight_scene(assets, &session.scene, offsets)?;
        backend.activate_scene(assets)?;
        if let Some((frame, pools, actors)) = publication {
            backend.publish_frame(&frame, &pools, &actors)?;
        }
        if let PlaybackStatus::Finished(outcome) = session.playback.status() {
            backend.request_finish(assets.scene, outcome)?;
        }
    }
    let incoming = crate::game_audio::take_checkpoint_scratch_audio(&mut scratch)?;
    let projection =
        crate::cinematic_native_backend::CachedNativeProjection::take(&mut scratch, view, borrowed, world)?
            .admit(world)?;
    Ok((projection, incoming))
}

pub(crate) struct PreparedRestore {host:CampaignSceneHost,graphics:PreparedNativeBackend,actors:Option<PreparedCinematicActors>,publication:Option<CampaignPublication>,offsets:RenderOffsets}
pub(crate) fn prepare_restore(world:&World,saved:&Snapshot,items:&WorldItems,effects:&WorldEffects,combat:CombatSaveState,offsets:&RenderOffsets,previous:&LoadedStageEntry)->Result<PreparedRestore,String>{
 let(scene,target,carry,purpose)=saved.validate(previous)?;if saved.offsets_digest!=offset_digest(offsets){return Err("saved campaign render offsets differ".into())}
 let exe:Arc<[u8]>=Arc::from(world.resource::<crate::character_visual::CharacterAssets>().executable());if saved.exe_digest!=*blake3::hash(&exe).as_bytes(){return Err("saved campaign executable changed".into())}
 let receipts=ContentReceipts::default();let repository=world.resource::<StageEntrySource>().repository().with_read_observer(receipts.observer());crate::content_receipts::verify_saved_sources(&repository,&saved.sources)?;
 let(_,players)=saved.session.source_context()?;let assets=CampaignSceneResources::load(&repository,&exe,scene,players)?;
 let kinds=if scene==CampaignScene::Introduction{players.slots().into_iter().filter(|k|*k>=0).map(|k|u8::try_from(k).map_err(|_|"saved C1 kind exceedsbyte")).collect::<Result<Vec<_>,_>>()?}else{Vec::new()};
 let actor_assets=if scene==CampaignScene::Introduction{Some(IntroActorAssets::prepare(&repository,&exe,&kinds)?)}else{None};let settings=saved.view.prepare()?;
 let prepared=saved.session.prepare_with_view(&exe,&assets,actor_assets.as_ref(),&kinds,items,effects,combat.rng_state(),offsets,&settings)?;
 let context=saved.context.prepare();if context.stage_progress!=2||context.matrix_mode!=0{return Err("saved campaign render context differs from current host source recipe".into())}//The host retains entry player0XZ; C1 draw preparation deliberately substitutes
 //the current intro actor XZ in each published receipt. Never equate those clocks.
 if let Some(p)=&prepared.session.last_published{if p.context.stage_progress!=context.stage_progress||p.context.matrix_mode!=context.matrix_mode||(scene!=CampaignScene::Introduction&&p.context.player0_xz!=context.player0_xz){return Err("saved host/published campaign context differs".into())}}
 let initial=if let Some((frame,_,_))=&prepared.publication{None}else{Some(initial_frame(&assets,&settings)?)};
 let frame=prepared.publication.as_ref().map(|p|&p.0).or(initial.as_ref()).ok_or("prepared campaign view absent")?;
 let graphics=PreparedNativeBackend::prepare_campaign_for_entry(world,&repository,&exe,&assets,frame,bevy::camera::visibility::RenderLayers::layer(63),world.resource::<crate::game_audio::GameAudio>().playback_policy(),GamePhase::Cinematic)?;
 let actors=actor_assets.as_ref().map(|a|PreparedCinematicActors::prepare(&assets,a)).transpose()?;
 let host=CampaignSceneHost{purpose,target,carry,previous:previous.clone(),phase:HostPhase::Playing,assets,actor_assets,session:Some(prepared.session),view:NativeViewState::default(),prepared:None,settings,context,exe,repository,receipts,last_held:saved.last_held,wait_for_release:saved.wait_for_release,error:None,publication:None,handoff_release:None};
 Ok(PreparedRestore{host,graphics,actors,publication:prepared.publication,offsets:offsets.clone()})
}
pub(crate) struct AdmittedRestore {host:CampaignSceneHost,projection:crate::cinematic_native_backend::AdmittedNativeProjection,
 outgoing_campaign:AdmittedCampaignCancellation,outgoing_finale:crate::finale_host::AdmittedFinaleCancellation,
 audio:crate::game_audio::AdmittedAudioBank,saved_audio:crate::game_audio::AudioSaveState,offsets:RenderOffsets,phase:crate::post_game_host::PreparedCheckpointPhase,world:bevy::ecs::world::WorldId}
impl PreparedRestore {
 pub(crate) fn admit(self,world:&World,captured:GamePhase,saved_audio:crate::game_audio::AudioSaveState)->Result<AdmittedRestore,String>{
 let Self{host,graphics,actors,publication,offsets}=self;
 let session=host.session.as_ref().ok_or("prepared campaign session missing")?;
 let (projection,incoming)=admit_retained_projection(world,&host.assets,session,graphics,actors,publication,&offsets)?;
 let phase=crate::post_game_host::prepare_checkpoint_phase(world,captured,GamePhase::Cinematic,None)?;
 let outgoing_campaign=admit_cancel_projections_for_checkpoint(world)?;let outgoing_finale=crate::finale_host::admit_cancel_projections_for_checkpoint(world)?;
 let audio=crate::game_audio::PreparedAudioBank::prepare(world,incoming,world.resource::<crate::game_audio::GameAudio>().playback_policy())?.admit(world)?;
 Ok(AdmittedRestore{host,projection,outgoing_campaign,outgoing_finale,audio,saved_audio,offsets,phase,world:world.id()})
 }
}
impl AdmittedRestore {pub(crate) fn publish(self,world:&mut World){debug_assert_eq!(self.world,world.id());self.outgoing_finale.publish(world);self.outgoing_campaign.publish(world);self.audio.publish(world);world.resource_mut::<crate::game_audio::GameAudio>().restore_state(&self.saved_audio);let view=self.projection.publish(world);world.insert_resource(self.offsets);self.phase.publish(world);world.insert_resource(PendingRestore{host:self.host,view});}}
pub(crate) fn finish_restore(world:&mut World){if world.get_resource::<State<GamePhase>>().is_none_or(|s|*s.get()!=GamePhase::Cinematic){return}let Some(mut pending)=world.remove_resource::<PendingRestore>()else{return};if let Some(finish)=&mut pending.view.finish{finish.requested_frame=world.resource::<FrameCount>().0;}pending.host.view=pending.view;world.insert_resource(pending.host);event(world,"campaign_checkpoint_restored","accepted source session and retained publication; no replay/RNG");}
