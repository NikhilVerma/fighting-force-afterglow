//!43B480 observable control. Scene0/item/FX/audio/RNG are existing real owners.
use super::*;
use fighting_force_pc_core::pc_stage15_opening as core;
fn row0(world: &World) -> Result<(), String> {
    let order = world
        .get_resource::<scene_update_order::SceneUpdateOrder>()
        .ok_or("Stage15 source scene order absent")?;
    let rows = world
        .get_resource::<static_scene_rows::StaticSceneRows>()
        .ok_or("Stage15 canonical sparse scene rows absent")?;
    let Some(scene_update_order::SceneOwner::StaticRow { row }) = order.binding(0)?.owner else {
        return Err("Stage15 opening scene0 has another owner".into());
    };
    if row.index() != 0 || rows.row(0).is_none() {
        return Err("Stage15 opening scene0 identity differs".into());
    }
    if rows.origin(0) != Some(order.initialized_origin(order.slot(0)?)?) {
        return Err("Stage15 first scene provenance differs".into());
    }
    Ok(())
}
pub(crate) fn validate(world: &World) -> Result<(), String> {
    if world
        .get_resource::<StageBlueprint>()
        .and_then(|s| s.stage_id.campaign_index())
        != Some(4)
    {
        return Err("Stage15 source control stage differs".into());
    }
    row0(world)?;
    if !world.contains_resource::<StageRun>()
        || !world.contains_resource::<WorldItems>()
        || !world.contains_resource::<WorldEffects>()
        || !world.contains_resource::<CombatDirector>()
        || !world.contains_resource::<SoundCueQueue>()
        || !world.contains_resource::<CameraHeading>()
    {
        return Err(
            "Stage15 control actual scene/item/effect/RNG/audio/camera owner absent".into(),
        );
    }
    Ok(())
}
struct Host<'a>(&'a mut World);
impl core::World for Host<'_> {
    fn tick(&self) -> i32 {
        self.0.resource::<StageRun>().ticks.wrapping_add(1) as i32
    }
    fn play(&mut self, id: i32, v: i32, p: i32) -> Result<(), String> {
        self.0.resource_mut::<SoundCueQueue>().play(id, v, p);
        Ok(())
    }
    fn impact(&mut self, f: i32, s: i32) {
        let mut run = self.0.resource_mut::<StageRun>();
        run.prop_effect_frames = f;
        run.prop_shake = s;
    }
    fn open_scene(&mut self) -> Result<(), String> {
        let mut rows = self.0.resource_mut::<static_scene_rows::StaticSceneRows>();
        let row = rows.row_mut(0).ok_or("Stage15 opening row disappeared")?;
        row.model_id = row.model_id.wrapping_add(1);
        Ok(())
    }
    fn random_word(&mut self) -> u32 {
        self.0.resource_mut::<CombatDirector>().shared_random_word()
    }
    fn item(&mut self, m: i32, p: [i32; 3], h: Option<i16>) -> Result<(), String> {
        let heading = h.unwrap_or_else(|| self.0.resource::<CameraHeading>().pose().yaw);
        self.0
            .resource_mut::<WorldItems>()
            .spawn_scene_debris(m, p, heading)?;
        Ok(())
    }
    fn dust(&mut self, p: [i32; 3], h: i16) -> Result<(), String> {
        self.0
            .resource_scope(|world, mut combat: Mut<CombatDirector>| {
                world
                    .resource_mut::<WorldEffects>()
                    .opening_dust(p, h, &mut combat);
            });
        Ok(())
    }
}
pub(crate) fn advance(world: &mut World) -> Result<(), String> {
    validate(world)?;
    core::advance(&mut Host(world))
}
#[derive(Resource, Clone, Debug)]
pub(crate) struct Stage15ControlPlan {
    stage: crate::stage_catalog::StageId,
}
impl Stage15ControlPlan {
    pub(crate) fn applies_to(&self, stage: &crate::stage_catalog::StageId) -> bool {
        &self.stage == stage && stage.campaign_index() == Some(4)
    }
}
pub(crate) fn install(world: &mut World) -> Result<(), String> {
    let stage = world
        .get_resource::<StageBlueprint>()
        .ok_or("Stage15 control content absent")?
        .stage_id
        .clone();
    if stage.campaign_index() != Some(4) {
        world.remove_resource::<Stage15ControlPlan>();
        return Ok(());
    }
    validate(world)?;
    scene_clock::owner(world)?;
    world.insert_resource(Stage15ControlPlan { stage });
    Ok(())
}
pub(crate) fn installed(stage: Res<StageBlueprint>, plan: Option<Res<Stage15ControlPlan>>) -> bool {
    plan.is_some_and(|p| p.applies_to(&stage.stage_id))
}
pub(crate) fn legacy_active(
    stage: Res<StageBlueprint>,
    plan: Option<Res<Stage15ControlPlan>>,
    full: Option<Res<static_frame_pipeline::StaticFramePlan>>,
) -> bool {
    full.is_none() && plan.is_some_and(|p| p.applies_to(&stage.stage_id))
}
pub(crate) fn try_legacy_frame(world: &mut World) -> Result<(), String> {
    let plan = world
        .get_resource::<Stage15ControlPlan>()
        .ok_or("Stage15 control not installed")?;
    if !plan.applies_to(&world.resource::<StageBlueprint>().stage_id)
        || world.contains_resource::<static_frame_pipeline::StaticFramePlan>()
    {
        return Err("Stage15 control has another stage/full-clock owner".into());
    }
    validate(world)?;
    scene_clock::advance_non_subway(world)?;
    advance(world)
}
pub(crate) fn control_frame(world: &mut World) {
    if let Err(e) = try_legacy_frame(world) {
        error!("Stage15 source control: {e}");
        world.write_message(bevy::app::AppExit::error());
    }
}
pub(crate) fn queue_install(commands: &mut Commands) {
    commands.queue(|world: &mut World| {
        if let Err(e) = install(world) {
            error!("Stage15 source control installation: {e}");
            world.write_message(bevy::app::AppExit::error());
        }
    });
}
///407CD0's tick150 cue belongs AFTER items, not at43B770. SameC5B560 owner.
pub(crate) fn camera_audio(tick: u64, combat: &mut CombatDirector, sounds: &mut SoundCueQueue) {
    if let Some([id, volume, pitch]) = core::camera_cue(tick, || combat.shared_random_word()) {
        sounds.play(id, volume, pitch);
    }
}
