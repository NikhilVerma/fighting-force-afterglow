//!One admitted ordinary checkpoint transaction; the App and backend stay live.
use crate::game::{PlayerIntents, PlayerSlot};
use super::checkpoint_domain::StagedCheckpointDomain;
use super::checkpoint_domain_publication::PreparedDomainPublication;
use super::checkpoint_wire::GameSnapshotWire;
use super::*;

pub(super) enum PreparedCheckpointRestore {
    Ordinary {
        canonical: PreparedDomainPublication,
        services: crate::game::restored_stage_services::PreparedRestoredStageServices,
        render: crate::stage_entry::AdmittedCheckpointRender,
        audio: crate::game_audio::AdmittedAudioBank,
        saved_audio: crate::game_audio::AudioSaveState,
        outgoing: crate::finale_host::AdmittedFinaleCancellation,
        outgoing_campaign:crate::campaign_scene_host::AdmittedCampaignCancellation,
        phase: crate::post_game_host::PreparedCheckpointPhase,
        receipt: RestoreReceipt,
    },
    Finale {
        canonical: PreparedDomainPublication,
        services: crate::game::restored_stage_services::PreparedRestoredStageServices,
        incoming: Box<crate::finale_host::AdmittedFinaleRestore>,
        outgoing_campaign:crate::campaign_scene_host::AdmittedCampaignCancellation,
        receipt: RestoreReceipt,
    },
    Campaign {canonical:PreparedDomainPublication,services:crate::game::restored_stage_services::PreparedRestoredStageServices,incoming:Box<crate::campaign_scene_host::AdmittedRestore>,receipt:RestoreReceipt},
}
#[derive(Clone, Copy, Debug)]
pub(super) struct RestoreReceipt {
    pub(super) phase: GamePhase,
    pub(super) tick: u64,
}
impl RestoreReceipt {
    ///The accepted commit still owes the real StateTransition finalizer.
    pub(super) fn finished(&self, world: &World) -> bool {
        !world.contains_resource::<crate::post_game_host::PendingCheckpointRestore>()
            && crate::finale_host::checkpoint_capture_ready(world).is_ok()
            && crate::campaign_scene_host::checkpoint_capture_ready(world).is_ok()
            && world
                .get_resource::<State<GamePhase>>()
                .is_some_and(|p| *p.get() == self.phase)
    }
}
impl PreparedCheckpointRestore {
    ///Caller flushes deferred work BEFORE this read-only live admission, then
    ///publishes immediately under the same exclusive borrow, without schedules.
    pub(super) fn prepare(world: &World, bytes: &[u8]) -> Result<Self, String> {
        if bytes.is_empty() || bytes.len() > checkpoint_file_store::MAX_PAYLOAD_BYTES {
            return Err("checkpoint payload exceeds the bounded complete-state format".into());
        }
        if !world.contains_resource::<DevStart>() {
            return Err("checkpoint restore lacks retained developer settings".into());
        }
        crate::stage_entry::checkpoint_capture_ready(world)?;
        crate::campaign_scene_host::checkpoint_capture_ready(world)?;
        validate_retained_projection_owners(world)?;
        let wire: GameSnapshotWire =
            serde_json::from_slice(bytes).map_err(|e| format!("decode checkpoint: {e}"))?;
        let StagedCheckpointDomain {
            world: mut staged,
            snapshot,
            assets,
            services,
            audio_without_device,
            finale,
            campaign_scene,
        } = wire.stage_domain(world)?;
        //Normal native sessions own a decoded sound bank even with sound muted.
        //A backendless diagnostic snapshot needs a separate output adaptation;
        //do not invent an owner or discard its pending commands here.
        if audio_without_device.is_some() || snapshot.audio.is_none() {
            return Err("backendless checkpoint needs an admitted output adaptation; original save retained".into());
        }
        let saved_audio = snapshot.audio.clone().expect("audio presence admitted");
        let target = snapshot.pending_phase.unwrap_or(snapshot.phase);
        let receipt = RestoreReceipt {
            phase: target,
            tick: snapshot.run.ticks,
        };
        if let Some(prepared_campaign)=campaign_scene {
            if !world.contains_resource::<crate::campaign_scene_host::CampaignCheckpointFinalizerInstalled>(){return Err("campaign checkpoint finalizer not installed".into())}
            crate::stage_entry::validate_cached_checkpoint_cpu(world,&staged,&assets)?;
            let incoming=Box::new(prepared_campaign.admit(world,snapshot.phase,saved_audio)?);
            let canonical=PreparedDomainPublication::prepare_retaining_projection(&mut staged,snapshot)?;
            return Ok(Self::Campaign{canonical,services,incoming,receipt});
        }
        if let Some(prepared_finale) = finale {
            if !world.contains_resource::<crate::finale_host::FinaleCheckpointFinalizerInstalled>()
            {
                return Err("full finale disk restore lacks installed projection finalizer".into());
            }
            //Source pools/RNG/offsets were already admitted by the decoder.
            //Validate incoming source but retain paired ordinary CPU/GPU owners;
            //native incoming owns ONE cancellation,
            //audio handoff and phase token. Never stack ordinary projections.
            crate::stage_entry::validate_cached_checkpoint_cpu(world, &staged, &assets)?;
            let incoming = Box::new(prepared_finale.admit_checkpoint(
                world,
                snapshot.phase,
                snapshot.terminal_session.clone(),
                Some(saved_audio),
            )?);
            let canonical =
                PreparedDomainPublication::prepare_retaining_projection(&mut staged, snapshot)?;
            let outgoing_campaign=crate::campaign_scene_host::admit_cancel_projections_for_checkpoint(world)?;
            return Ok(Self::Finale {
                canonical,
                services,
                incoming,
                outgoing_campaign,
                receipt,
            });
        }
        let phase = crate::post_game_host::prepare_checkpoint_phase(
            world,
            snapshot.phase,
            target,
            snapshot.terminal_session.clone(),
        )?;
        let (audio, render) =
            crate::stage_entry::admit_cached_checkpoint_projection(world, &mut staged, assets)?;
        let audio = audio.admit(world)?;
        //This cancellation retires projections ONLY. The admitted incoming bank
        //owns the single audio handoff, so two tokens cannot retire one bank.
        let outgoing = crate::finale_host::admit_cancel_projections_for_checkpoint(world)?;
        let outgoing_campaign=crate::campaign_scene_host::admit_cancel_projections_for_checkpoint(world)?;
        let canonical = PreparedDomainPublication::prepare(&mut staged, snapshot)?;
        Ok(Self::Ordinary {
            canonical,
            services,
            render,
            audio,
            saved_audio,
            outgoing,
            outgoing_campaign,
            phase,
            receipt,
        })
    }
    ///No source reads, new validation or fallible checkpoint operations remain.
    ///Completion is acknowledged only after receipt.finished observes finalization.
    pub(super) fn publish(self, world: &mut World) -> RestoreReceipt {
        match self {
            Self::Campaign{canonical,services,incoming,receipt}=>{canonical.publish(world);services.publish(world);world.insert_resource(crate::game_audio::SoundCueQueue::default());incoming.publish(world);receipt}
            Self::Ordinary {
                canonical,
                services,
                render,
                audio,
                saved_audio,
                outgoing,
                outgoing_campaign,
                phase,
                receipt,
            } => {
                outgoing.publish(world);
                outgoing_campaign.publish(world);
                canonical.publish(world);
                services.publish(world);
                audio.publish(world);
                world
                    .resource_mut::<crate::game_audio::GameAudio>()
                    .restore_state(&saved_audio);
                world.insert_resource(crate::game_audio::SoundCueQueue::default());
                render.publish(world);
                phase.publish(world);
                receipt
            }
            Self::Finale {
                canonical,
                services,
                incoming,
                outgoing_campaign,
                receipt,
            } => {
                outgoing_campaign.publish(world);
                //Incoming isolation borrows only retained cameras/HUD roots,
                //never the actors/Props replaced by canonical publication.
                canonical.publish(world);
                services.publish(world);
                //Saved pending commands are in the one incoming mixer snapshot.
                //Never also deliver outgoing live queue or duplicate saved cues.
                world.insert_resource(crate::game_audio::SoundCueQueue::default());
                incoming.publish(world);
                receipt
            }
        }
    }
}

///Native isolation leases cameras and HUD roots, never simulation objects.
///Canonical publication retains these exact IDs; reject a mixed owner rather
///than admit a lease over an entity the canonical discard set will destroy.
fn validate_retained_projection_owners(world: &World) -> Result<(), String> {
    for entity in world.iter_entities() {
        let borrowed = entity.contains::<crate::presentation::FollowCamera>()
            || entity.contains::<crate::sky_visual::ScreenSpaceSkyCamera>()
            || entity.contains::<crate::cinematic_view_isolation::GameplayHudRoot>();
        let canonical = entity.contains::<Fighter>()
            || entity.contains::<BikeActor>()
            || entity.contains::<Prop>()
            || entity.contains::<WorldObjectVisual>()
            || entity.contains::<GroundItemVisual>()
            || entity.contains::<MissileVisual>()
            || entity.contains::<ModelFragmentVisual>();
        if borrowed && canonical {
            return Err(
                "retained cinematic camera/HUD owner aliases a discarded canonical object".into(),
            );
        }
    }
    Ok(())
}


