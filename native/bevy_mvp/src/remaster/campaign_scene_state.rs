//!Canonical campaign scene semantics; clock/pools/RNG belong to shared host.
use crate::{
    campaign_scene_assets::{CampaignScene, CampaignSceneResources},
    cinematic_island_world::CinematicShake,
    cinematic_scene_world::{CanonicalInterstageWorld, CanonicalSceneWorld},
    cinematic_track::CameraSample,
    enemy_combat::CombatDirector,
    game::{world_effects::WorldEffects, world_items::WorldItems},
    game_audio::SoundCueQueue,
    interstage_timeline::{self, InterstageScene},
    intro_c1_actor_assets::IntroActorAssets,
    intro_c1_actors::{IntroActorRenderSnapshot, IntroActorSeed, IntroActors},
};
use fighting_force_pc_core::{
    pc_item_update_registry,
    pc_ordered_map_assets::initialize_bound_map_for_stage,
    pc_scene_static_initializer::SourceSceneObject,
    pc_stage_object_updates::{GateUpdate, tick_gate},
    pc_vehicle_shell_motion::{
        self, ShellMotionRuntime, ShellMotionState, ShellMotionWorld, UpdateKind,
    },
};
#[derive(Clone)]
pub(crate) struct CampaignSceneState {
    pub scene: CampaignScene,
    pub rows: Vec<SourceSceneObject>,
    pub count: usize,
    pub shake: CinematicShake,
    pub event_cooldown: i32,
    pub intro_actors: Option<IntroActors>,
}
pub(crate) struct PreparedCampaignSceneState {
    pub state: CampaignSceneState,
    pub post_load_rng: u32,
}
fn capacity(scene: CampaignScene) -> usize {
    match scene {
        CampaignScene::Introduction => 66,
        CampaignScene::Transition(s) => match s {
            InterstageScene::CityChase => 33,
            InterstageScene::NavalEscape => 4,
            InterstageScene::WingDeparture => 17,
            InterstageScene::IslandArrival => 6,
            InterstageScene::WingCrash => 4,
        },
    }
}
fn initial_count(scene: CampaignScene) -> usize {
    match scene {
        CampaignScene::Introduction => 66,
        CampaignScene::Transition(s) => match s {
            InterstageScene::CityChase => 26,
            InterstageScene::NavalEscape => 0,
            InterstageScene::WingDeparture => 17,
            InterstageScene::IslandArrival => 1,
            InterstageScene::WingCrash => 1,
        },
    }
}
impl CampaignSceneState {
    ///Detached source431BA0 initialization. No source camera heading/RNG reseed.
    ///The caller commits post_load_rng to the existing campaign stream once.
    pub(crate) fn prepare(
        exe: &[u8],
        assets: &CampaignSceneResources,
        incoming_rng: u32,
        incoming_heading: i16,
        event_cooldown: i32,
        shake: CinematicShake,
        intro: Option<(Vec<IntroActorSeed>, &IntroActorAssets)>,
    ) -> Result<PreparedCampaignSceneState, String> {
        let initialized = initialize_bound_map_for_stage(
            exe,
            &assets.resources.map,
            incoming_rng,
            incoming_heading,
            Some(assets.source_stage_index as usize),
        )?;
        if !initialized.items.is_empty() {
            return Err("campaign cinematic map has unadmitted initial ground items".into());
        }
        if initialized.objects.len() != initial_count(assets.scene) {
            return Err(
                "campaign cinematic ordered initialized row count differs from source".into(),
            );
        }
        let actors = match (assets.scene, intro) {
            (CampaignScene::Introduction, Some((seeds, actor_assets))) => {
                Some(IntroActors::prepare(seeds, actor_assets)?)
            }
            (CampaignScene::Transition(_), None) => None,
            _ => return Err("campaign intro actor ownership differs from scene".into()),
        };
        let mut rows = initialized.objects;
        let count = rows.len();
        rows.resize(capacity(assets.scene), SourceSceneObject::default());
        let state = Self {
            scene: assets.scene,
            rows,
            count,
            shake,
            event_cooldown,
            intro_actors: actors,
        };
        state.validate(assets)?;
        Ok(PreparedCampaignSceneState {
            state,
            post_load_rng: initialized.post_load_rng_state,
        })
    }
    pub(crate) fn validate(&self, assets: &CampaignSceneResources) -> Result<(), String> {
        if self.scene != assets.scene
            || self.rows.len() != capacity(self.scene)
            || self.count > self.rows.len()
        {
            return Err("campaign scene/assets/row bounds mismatch".into());
        }
        match (self.scene, self.intro_actors.as_ref()) {
            (CampaignScene::Introduction, Some(a))
                if (1..=2).contains(&a.players.len()) && a.players.iter().all(|p| p.kind <= 3) => {}
            (CampaignScene::Transition(_), None) => {}
            _ => return Err("campaign cinematic actor state is incomplete".into()),
        }
        for row in &self.rows {
            if !(0..0x399).contains(&row.model_id) {
                return Err("campaign cinematic row model outside source table".into());
            }
        }
        Ok(())
    }
    ///4045A0 precedes source timeline; no tick increment here. Caller uses the
    ///same external timeline tick for publication and the shared source clock.
    pub(crate) fn advance_timeline(
        &mut self,
        exe: &[u8],
        assets: &CampaignSceneResources,
        tick: usize,
        items: &mut WorldItems,
        effects: &mut WorldEffects,
        combat: &mut CombatDirector,
        sounds: &mut SoundCueQueue,
    ) -> Result<CameraSample, String> {
        self.validate(assets)?;
        if tick >= assets.duration {
            return Err("campaign timeline past endpoint".into());
        }
        let camera_name = match self.scene {
            CampaignScene::Introduction => crate::intro_c1_descriptor::CAMERA_TRACK,
            CampaignScene::Transition(kind) => {
                crate::interstage_descriptors::INTERSTAGE
                    .iter()
                    .find(|d| d.scene == kind)
                    .ok_or("campaign descriptor absent")?
                    .tracks[0]
            }
        };
        let mut camera = assets
            .resources
            .tracks
            .get(camera_name)
            .ok_or("campaign camera track absent")?
            .camera(tick, assets.camera_limit)?;
        match self.scene {
            CampaignScene::Introduction => {
                let track = assets
                    .resources
                    .tracks
                    .get(crate::intro_c1_descriptor::HELICOPTER_TRACK)
                    .ok_or("C1 helicopter track absent")?;
                if track.len() != 550 {
                    return Err("C1 helicopter track requires550 rows".into());
                }
                let pose = track.object(tick)?;
                camera.pitch = camera.pitch.wrapping_sub(0x400);
                self.count = 65;
                let row = &mut self.rows[64];
                row.model_id = 0x76;
                row.position.x = pose.position[0];
                row.position.y = pose.position[1];
                row.position.z = pose.position[2];
                row.orientation.yaw = pose.yaw as u16;
                row.orientation.pitch = pose.pitch as u16;
                row.orientation.roll = pose.roll as u16;
            }
            CampaignScene::Transition(scene) => {
                let common = CanonicalSceneWorld {
                    exe,
                    tracks: &assets.resources.tracks,
                    rows: &mut self.rows,
                    scene_count: &mut self.count,
                    items,
                    effects,
                    combat,
                    sounds,
                    shake: &mut self.shake,
                    camera_yaw: camera.yaw,
                };
                let mut world = CanonicalInterstageWorld::new(common, &mut camera);
                world.preflight(scene)?;
                interstage_timeline::advance(scene, tick, &mut world)?;
            }
        }
        Ok(camera)
    }
    ///43B770 event cooldown and43B000 static row callbacks. Actor decoding is
    ///kept in advance_intro_actors, invoked at original actor service boundary.
    ///Effect/item pool advancement remains the existing shared host's pass.
    pub(crate) fn advance_world(&mut self, sounds: &mut SoundCueQueue) -> Result<(), String> {
        if self.count > self.rows.len() {
            return Err("campaign active row count exceeds canonical rows".into());
        }
        //Admit every callback before any counter/pose mutation. The five interstage
        //scenes have null callbacks;C1 also has real ordinary body/gate and RET.
        for row in &self.rows[..self.count] {
            if row.model_id == 0x2d0 {
                return Err(
                    "cinematic model2D0 requires canonical following-row heading service".into(),
                );
            }
            match pc_item_update_registry::callback_address(row.model_id)? {
                None | Some(0x44e1b0 | 0x40bff0 | 0x40b820) => {}
                Some(c) => {
                    return Err(format!(
                        "campaign static callback{c:08x} requires a typed service"
                    ));
                }
            }
        }
        if self.event_cooldown > 0 {
            self.event_cooldown -= 1;
        }
        self.shake.advance_world();
        for row in &mut self.rows[..self.count] {
            match pc_item_update_registry::callback_address(row.model_id)? {
                Some(0x40b820) => {
                    let mut gate = GateUpdate {
                        x: row.position.x,
                        z: row.position.z,
                        timer: row.initializer.at_16,
                        base_x: row.initializer.at_1c,
                        base_z: row.initializer.at_1a,
                    };
                    tick_gate(&mut gate);
                    row.position.x = gate.x;
                    row.position.z = gate.z;
                    row.initializer.at_16 = gate.timer;
                    row.initializer.at_1c = gate.base_x;
                    row.initializer.at_1a = gate.base_z;
                }
                Some(0x40bff0) => body(row, sounds)?,
                _ => {}
            }
        }
        Ok(())
    }
    ///Caller passes tick+1 AFTER normal world service and before hero44C950
    ///publication. Only this one IntroActors owner advances selected hero state.
    pub(crate) fn advance_intro_actors(
        &mut self,
        assets: &IntroActorAssets,
        exe: &[u8],
        draw_frame: i32,
        camera: CameraSample,
    ) -> Result<Vec<IntroActorRenderSnapshot>, String> {
        self.intro_actors
            .as_mut()
            .ok_or("scene has no C1 selected actors")?
            .step(assets, exe, draw_frame, camera)
    }
    ///Exhaustive semantic capture; source descriptors/resources live outside this
    ///owner and shared host separately captures its clock/pools/RNG/input edges.
    pub(crate) fn checkpoint_fields(
        &self,
    ) -> (
        CampaignScene,
        &[SourceSceneObject],
        usize,
        CinematicShake,
        i32,
        Option<&IntroActors>,
    ) {
        let Self {
            scene,
            rows,
            count,
            shake,
            event_cooldown,
            intro_actors,
        } = self;
        (
            *scene,
            rows,
            *count,
            *shake,
            *event_cooldown,
            intro_actors.as_ref(),
        )
    }
    pub(crate) fn restore_semantic(
        assets: &CampaignSceneResources,
        rows: Vec<SourceSceneObject>,
        count: usize,
        shake: CinematicShake,
        event_cooldown: i32,
        intro_actors: Option<IntroActors>,
    ) -> Result<Self, String> {
        let state = Self {
            scene: assets.scene,
            rows,
            count,
            shake,
            event_cooldown,
            intro_actors,
        };
        state.validate(assets)?;
        Ok(state)
    }
}
struct BodyAudio<'a>(&'a mut SoundCueQueue);
impl ShellMotionRuntime for BodyAudio<'_> {
    type Error = String;
    fn stop_channel(&mut self, h: i32) -> Result<(), String> {
        self.0.stop(h);
        Ok(())
    }
    fn set_frequency(&mut self, _: i32, _: u32) -> Result<(), String> {
        Err("ordinary cinematic car must not set frequency".into())
    }
    fn phase_two_debris(&mut self, _: [i32; 3], _: i16) -> Result<(), String> {
        Err("ordinary cinematic car must not spawn phase debris".into())
    }
}
fn body(row: &mut SourceSceneObject, sounds: &mut SoundCueQueue) -> Result<(), String> {
    let mut state = ShellMotionState {
        model: row.model_id,
        position: [row.position.x, row.position.y, row.position.z],
        heading: row.orientation.yaw as i16,
        roll_angle: row.orientation.pitch as i16,
        pitch_angle: row.orientation.roll as i16,
        pitch_target: row.initializer.at_16,
        roll_target: row.initializer.at_1a,
        phase: row.initializer.at_1c,
        channel_plus_one: row.initializer.at_1e,
        sound_timer: row.initializer.at_20 as i16,
        following_heading: 0,
    };
    pc_vehicle_shell_motion::tick(
        &mut state,
        UpdateKind::Ordinary,
        &mut ShellMotionWorld { effect_flag: 0 },
        &mut BodyAudio(sounds),
    )?;
    row.orientation.pitch = state.roll_angle as u16;
    row.orientation.roll = state.pitch_angle as u16;
    row.initializer.at_16 = state.pitch_target;
    row.initializer.at_1a = state.roll_target;
    row.initializer.at_1e = state.channel_plus_one;
    row.initializer.at_20 = (row.initializer.at_20 & !0xffff) | i32::from(state.sound_timer as u16);
    Ok(())
}


