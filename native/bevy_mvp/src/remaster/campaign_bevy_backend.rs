//!Campaign adapter borrows the same native view; no alternate cameras or pools.
use crate::{
    campaign_scene_assets::{CampaignScene, CampaignSceneResources},
    campaign_scene_runtime::CampaignBackend,
    campaign_scene_state::CampaignSceneState,
    cinematic_actor_composition::ResolvedIntroActors,
    cinematic_actor_visual::{self, PreparedCinematicActors},
    cinematic_frame_assembler::PreparedCinematicFrame,
    cinematic_native_backend::{BevyBackend, NativeSceneId},
    cinematic_pool_draws::PreparedPoolDraws,
    cinematic_render_offsets::RenderOffsets,
    finale_flow::SceneOutcome,
};
pub(crate) struct CampaignBevyBackend<'a> {
    pub base: BevyBackend<'a>,
    pub prepared_actors: Option<PreparedCinematicActors>,
}
impl CampaignBackend for CampaignBevyBackend<'_> {
    fn preflight_scene(
        &mut self,
        assets: &CampaignSceneResources,
        state: &CampaignSceneState,
        offsets: &RenderOffsets,
    ) -> Result<(), String> {
        state.validate(assets)?;
        self.base.preflight_campaign(assets, offsets)?;
        if assets.scene == CampaignScene::Introduction {
            if let Some(plan) = &self.prepared_actors {
                plan.preflight_install(self.base.world)?;
            } else if !cinematic_actor_visual::installed(self.base.world) {
                return Err(
                    "opening scene has no prepared or installed selected actor projection".into(),
                );
            }
        } else if self.prepared_actors.is_some()
            || cinematic_actor_visual::installed(self.base.world)
        {
            return Err("transition cannot borrow opening actor projection".into());
        }
        Ok(())
    }
    fn activate_scene(&mut self, assets: &CampaignSceneResources) -> Result<(), String> {
        self.base.activate_native_scene_with_actors(
            NativeSceneId::Campaign(assets.scene),
            self.prepared_actors.take(),
        )?;
        if !self.base.actors_disabled_for_scene() {
            return Err("campaign isolation did not suspend ordinary gameplay views".into());
        }
        Ok(())
    }
    fn publish_frame(
        &mut self,
        frame: &PreparedCinematicFrame,
        pools: &PreparedPoolDraws,
        actors: &ResolvedIntroActors,
    ) -> Result<(), String> {
        let camera = self
            .base
            .view
            .camera
            .ok_or("campaign scene lacks shared native camera")?;
        let publication = if cinematic_actor_visual::installed(self.base.world) {
            Some(cinematic_actor_visual::prepare_publication(
                self.base.world,
                camera,
                actors,
                frame.environment.hardware_fog_color,
            )?)
        } else {
            if !actors.players.is_empty() {
                return Err("selected actor draw has no installed native projection".into());
            }
            None
        };
        let shadows = actors
            .players
            .iter()
            .filter_map(|p| p.shadow.as_ref())
            .collect::<Vec<_>>();
        self.base
            .publish_native_frame_with_models(frame, pools, &shadows)?;
        if let Some(publication) = publication {
            publication.publish(self.base.world)
        }
        Ok(())
    }
    fn request_finish(
        &mut self,
        scene: CampaignScene,
        outcome: SceneOutcome,
    ) -> Result<(), String> {
        self.base
            .request_native_finish(NativeSceneId::Campaign(scene), outcome)
    }
}
