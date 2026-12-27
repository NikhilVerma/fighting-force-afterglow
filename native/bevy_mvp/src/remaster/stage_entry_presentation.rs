//!One prepared owner graph shared by fresh entries and saved-baseline restore.
use super::{LoadedStageEntry, PreparedStageAssets, PreparedStageEntry};
use bevy::prelude::*;
struct CpuPresentation {
    art: crate::presentation::GameArt,
    hud: crate::source_hud::SourceHudArt,
    impacts: crate::impact_visual::ImpactArt,
    effects: crate::effect_visual::EffectVisualAssets,
    scenery11: Option<crate::stage_visual::StageVisualAssets>,
    scenery: Option<crate::stage_scene_visual::StageSceneAssets>,
    sky: Option<crate::sky_visual::SkyArt>,
}
pub(super) struct PreparedPresentation {
    cpu: CpuPresentation,
    audio: crate::game_audio::PreparedAudioBank,
    render: RenderCommit,
}
#[derive(Resource)]
pub(super) struct RenderCommit {
    terrain: crate::terrain_binding::PreparedTerrainRender,
    sky: crate::sky_visual::PreparedSkyRender,
    impacts: crate::impact_visual::PreparedImpactRender,
    scene: crate::stage_render_binding::PreparedStageRender,
    effects: crate::effect_visual::PreparedEffectRender,
}
fn validate_configuration(world: &World) -> Result<(), String> {
    if !world.contains_resource::<crate::cinematic_render_offsets::RenderOffsets>() {
        return Err("stage entry lacks retained render offsets initialized at app startup; current attempt retained".into());
    }
    if world.iter_entities().any(|entity| {
        entity.contains::<bevy::solari::prelude::SolariLighting>()
            || entity.contains::<bevy::solari::prelude::RaytracingMesh3d>()
    }) {
        return Err("in-process stage entry cannot yet rebuild optional ray-traced lighting/history; current attempt retained".into());
    }
    let graphics = world.contains_resource::<Assets<Mesh>>()
        || world.contains_resource::<Assets<Image>>()
        || world.contains_resource::<Assets<StandardMaterial>>()
        || world.contains_resource::<Assets<ColorMaterial>>();
    if graphics {
        let count = world
            .iter_entities()
            .filter(|entity| {
                entity.contains::<crate::presentation::FollowCamera>()
                    && entity.contains::<Camera>()
            })
            .count();
        if count != 1 {
            return Err(format!(
                "stage presentation needs one actual FollowCamera, found{count}"
            ));
        }
        if !world.contains_resource::<crate::stage72_motion::Stage72MotionHost>()
            || !world.contains_resource::<crate::sky_visual::SkyPresentationState>()
        {
            return Err("stage presentation requires existing shared sky/motion owners".into());
        }
    }
    Ok(())
}
impl PreparedPresentation {
    pub(super) fn prepare(
        world: &World,
        runtime: &PreparedStageEntry,
        loaded: &LoadedStageEntry,
        assets: PreparedStageAssets,
    ) -> Result<Self, String> {
        validate_configuration(world)?;
        //Mirror the baseline install's fallible identity/route admission before
        //any presentation owner can be committed. Factories already validate
        //the selected player; the recipe remains the authoritative input.
        runtime.entry.player()?;
        crate::campaign_route::CampaignRoute::from_source_byte(
            runtime
                .entry
                .campaign_state()
                .map_or(0, |state| state.route),
        )?;
        if runtime.stage.stage_id != *loaded.stage() || runtime.entry != loaded.recipe() {
            return Err("prepared stage baseline does not match its recipe".into());
        }
        Self::prepare_projection(
            world,
            loaded,
            &runtime.collision,
            runtime.subway.as_ref(),
            assets,
        )
    }
    pub(super) fn prepare_checkpoint(
        backend: &World,
        domain: &World,
        assets: PreparedStageAssets,
    ) -> Result<Self, String> {
        let loaded = domain
            .get_resource::<LoadedStageEntry>()
            .ok_or("final saved domain lacks loaded stage descriptor")?;
        if assets.accepted.as_ref() != Some(loaded) {
            return Err("cached stage assets do not match final saved stage descriptor".into());
        }
        loaded.recipe().player()?;
        crate::campaign_route::CampaignRoute::from_source_byte(
            loaded
                .recipe()
                .campaign_state()
                .map_or(0, |state| state.route),
        )?;
        backend
            .get_resource::<LoadedStageEntry>()
            .ok_or("checkpoint backend lacks accepted stage descriptor")?
            .validate_presentation_reuse(loaded)?;
        let collision = domain
            .get_resource::<crate::world_collision::WorldCollision>()
            .ok_or("final saved domain lacks collision owner")?;
        if collision.stage_id() != loaded.stage() {
            return Err("final saved collision belongs to a different stage".into());
        }
        let player = domain
            .get_resource::<crate::player_content::LoadedPlayerContent>()
            .ok_or("final saved domain lacks player content descriptor")?;
        // A separately accepted saved fighter may differ from the entry recipe.
        if player.stage() != loaded.stage() {
            return Err("final saved player content belongs to a different stage".into());
        }
        Self::prepare_projection(
            backend,
            loaded,
            collision,
            domain.get_resource::<crate::stage41_host::Stage41Host>(),
            assets,
        )
    }
    fn prepare_projection(
        world: &World,
        loaded: &LoadedStageEntry,
        collision: &crate::world_collision::WorldCollision,
        subway: Option<&crate::stage41_host::Stage41Host>,
        assets: PreparedStageAssets,
    ) -> Result<Self, String> {
        validate_configuration(world)?;
        if assets.accepted.as_ref() != Some(loaded) {
            return Err("cached stage assets do not match accepted stage descriptor".into());
        }
        let PreparedStageAssets {
            accepted: _,
            audio,
            art,
            hud,
            impacts,
            effects,
            scenery11,
            scenery,
            sky,
            post_game: _,
        } = assets;
        let terrain = crate::terrain_binding::PreparedTerrainRender::prepare(world, &art)?;
        let sky_plan = crate::sky_visual::PreparedSkyRender::prepare(world, sky.as_ref())?;
        let impacts_plan = crate::impact_visual::PreparedImpactRender::prepare(
            world,
            &impacts,
            collision.executable(),
        )?;
        let scene = crate::stage_render_binding::PreparedStageRender::prepare_for_entry(
            world,
            loaded.presentation_revision(),
            scenery11.as_ref(),
            scenery.as_ref(),
            collision,
            subway,
        )?;
        let effects_plan = crate::effect_visual::PreparedEffectRender::prepare(world, &effects)?;
        //No live bank exists only in genuine headless CPU consumers. A graphical
        //session must supply its actual enabled/silent policy, never probe flags.
        let policy = match world.get_resource::<crate::game_audio::GameAudio>() {
            Some(current) => current.playback_policy(),
            None if !world.contains_resource::<Assets<Mesh>>()
                && !world.contains_resource::<Assets<Image>>() =>
            {
                crate::game_audio::AudioPlaybackPolicy {
                    enabled: false,
                    silent_probe: false,
                }
            }
            None => return Err("stage presentation lacks its live audio policy owner".into()),
        };
        let audio = crate::game_audio::PreparedAudioBank::prepare(world, audio, policy)?;
        Ok(Self {
            cpu: CpuPresentation {
                art,
                hud,
                impacts,
                effects,
                scenery11,
                scenery,
                sky,
            },
            audio,
            render: RenderCommit {
                terrain,
                sky: sky_plan,
                impacts: impacts_plan,
                scene,
                effects: effects_plan,
            },
        })
    }
    ///CPU source owners enter only the disposable final domain. All its saved
    ///mutable owners must already be overlaid before this final render admission.
    pub(super) fn admit_checkpoint(
        self,
        backend: &World,
        domain: &mut World,
    ) -> Result<
        (
            crate::game_audio::PreparedAudioBank,
            AdmittedCheckpointRender,
        ),
        String,
    > {
        validate_configuration(backend)?;
        let Self { cpu, audio, render } = self;
        let offsets = domain
            .get_resource::<crate::cinematic_render_offsets::RenderOffsets>()
            .ok_or("final saved domain lacks retained render offsets")?;
        //Verify source offsets can coexist, but keep the complete saved table:
        //loading a checkpoint must not overwrite mutable cinematic offsets.
        let mut checked = offsets.clone();
        if let Some(art) = &cpu.scenery11 {
            checked.merge_loaded(art.loaded_render_offsets())?;
        }
        if let Some(art) = &cpu.scenery {
            checked.merge_loaded(art.loaded_render_offsets())?;
        }
        world_cpu(domain, cpu);
        let admitted = render.admit_checkpoint(backend, domain)?;
        Ok((audio, admitted))
    }
    ///Keep outgoing audio installed until this call; its bank stops its own
    ///voices before releasing sources. Saved mixer state is applied afterward.
    pub(super) fn install(self, world: &mut World) -> Result<RenderCommit, String> {
        let Self { cpu, audio, render } = self;
        let mut offsets = world
            .get_resource::<crate::cinematic_render_offsets::RenderOffsets>()
            .ok_or("stage install lacks retained render offsets initialized at app startup")?
            .clone();
        if let Some(art) = &cpu.scenery11 {
            offsets.merge_loaded(art.loaded_render_offsets())?;
        }
        if let Some(art) = &cpu.scenery {
            offsets.merge_loaded(art.loaded_render_offsets())?;
        }
        audio.apply(world)?;
        world.insert_resource(offsets);
        world.insert_resource(cpu.art);
        world.insert_resource(cpu.hud);
        world.insert_resource(cpu.impacts);
        world.insert_resource(cpu.effects);
        optional(world, cpu.scenery11);
        optional(world, cpu.scenery);
        optional(world, cpu.sky);
        //Frontend/PostGame art and score/session owners remain; matching common
        //source receipts were validated before this graph was accepted.
        Ok(render)
    }
}
fn world_cpu(world: &mut World, cpu: CpuPresentation) {
    world.insert_resource(cpu.art);
    world.insert_resource(cpu.hud);
    world.insert_resource(cpu.impacts);
    world.insert_resource(cpu.effects);
    optional(world, cpu.scenery11);
    optional(world, cpu.scenery);
    optional(world, cpu.sky);
}
fn optional<T: Resource>(world: &mut World, value: Option<T>) {
    if let Some(value) = value {
        world.insert_resource(value);
    } else {
        world.remove_resource::<T>();
    }
}
impl RenderCommit {
    pub(super) fn apply(self, world: &mut World) -> Result<(), String> {
        self.terrain.apply(world)?;
        self.scene.apply(world)?;
        self.sky.apply(world)?;
        self.impacts.apply(world)?;
        self.effects.apply(world)
    }
}

///Accepted ordinary gameplay renderer generation. CPU art lives in the staged
///domain; main Camera/window/UI and backend asset stores remain in the App.
///Publish only inside one exclusive commit after moving that exact domain.
pub(crate) struct AdmittedCheckpointRender {
    terrain: crate::terrain_binding::AdmittedTerrainRender,
    scene: crate::stage_render_binding::AdmittedStageRender,
    sky: crate::sky_visual::AdmittedSkyRender,
    impacts: crate::impact_visual::AdmittedImpactRender,
    effects: crate::effect_visual::AdmittedEffectRender,
}
impl RenderCommit {
    fn admit_checkpoint(
        self,
        backend: &World,
        domain: &World,
    ) -> Result<AdmittedCheckpointRender, String> {
        //Read every final domain/backend contract before touching old views.
        let terrain = self.terrain.admit(backend)?;
        let scene = self.scene.admit(backend, domain)?;
        if !scene.supports_effect_borrowing() {
            return Err("graphical checkpoint has no incoming stage/item generation".into());
        }
        let sky = self.sky.admit(backend, domain)?;
        let impacts = self.impacts.admit(backend)?;
        let effects = self.effects.admit(backend)?;
        Ok(AdmittedCheckpointRender {
            terrain,
            scene,
            sky,
            impacts,
            effects,
        })
    }
}
impl AdmittedCheckpointRender {
    pub(crate) fn publish(self, world: &mut World) {
        self.terrain.publish(world);
        let borrowed = self.scene.publish(world);
        self.sky.publish(world);
        self.impacts.publish(world);
        self.effects.publish(world, borrowed);
    }
}



///Finale validates incoming cached source independently, while the retained
///ordinary projection keeps its existing paired CPU recipes and GPU caches.
pub(super) fn validate_cached_checkpoint_cpu(backend:&World,domain:&World,assets:&PreparedStageAssets)->Result<(),String>{
    validate_configuration(backend)?;
    let loaded=domain.get_resource::<LoadedStageEntry>().ok_or("finale domain lacks loaded stage descriptor")?;
    if assets.accepted.as_ref()!=Some(loaded){return Err("finale cached CPU assets differ from final stage descriptor".into());}
    backend.get_resource::<LoadedStageEntry>().ok_or("finale backend lacks accepted stage descriptor")?.validate_presentation_reuse(loaded)?;
    let collision=domain.get_resource::<crate::world_collision::WorldCollision>().ok_or("finale domain lacks collision owner")?;
    if collision.stage_id()!=loaded.stage(){return Err("finale collision stage differs".into());}
    if domain.get_resource::<crate::player_content::LoadedPlayerContent>().ok_or("finale domain lacks player content descriptor")?.stage()!=loaded.stage(){return Err("finale player content stage differs".into());}
    let mut checked=domain.get_resource::<crate::cinematic_render_offsets::RenderOffsets>().ok_or("finale domain lacks saved render offsets")?.clone();
    if let Some(art)=&assets.scenery11{checked.merge_loaded(art.loaded_render_offsets())?;}
    if let Some(art)=&assets.scenery{checked.merge_loaded(art.loaded_render_offsets())?;}
    Ok(())
}
