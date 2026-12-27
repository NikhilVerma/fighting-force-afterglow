//!Observable43B770 index3 control, using existing phase/lock/audio/effect owners.
use super::*;
use fighting_force_pc_core::{pc_stage_control::PlayerGate, pc_stage14_explosion as core};
pub(crate) fn validate(world: &World) -> Result<(), String> {
    if !world.contains_resource::<StageRun>()
        || !world.contains_resource::<SoundCueQueue>()
        || !world.contains_resource::<WorldEffects>()
        || !world.contains_resource::<CombatDirector>()
        || !world.contains_resource::<WorldCollision>()
    {
        return Err("Stage14 explosion actual phase/audio/effect/RNG/asset owner absent".into());
    }
    players(world)?;
    Ok(())
}
fn players(world: &World) -> Result<PlayerGate, String> {
    let mut out = PlayerGate {
        player_count: 0,
        positions: [(0, 0); 2],
        health: [0; 2],
    };
    let mut seen = [false; 2];
    for e in world.iter_entities().filter(|e| e.contains::<Player>()) {
        let slot = usize::from(
            e.get::<ActorSlot>()
                .ok_or("Stage14 actual player slot absent")?
                .0,
        );
        if slot >= 2 || seen[slot] {
            return Err("Stage14 actual player identity invalid".into());
        }
        seen[slot] = true;
        let body = e
            .get::<Body>()
            .ok_or("Stage14 actual player position absent")?;
        let fighter = e
            .get::<Fighter>()
            .ok_or("Stage14 actual player health absent")?;
        out.positions[slot] = (body.source_position.x, body.source_position.z);
        out.health[slot] =
            i16::try_from(fighter.health).map_err(|_| "Stage14 source HP exceeds short")?;
        out.player_count += 1;
    }
    if !seen[0] || out.player_count == 2 && !seen[1] {
        return Err("Stage14 actual player0/1 storage absent".into());
    }
    Ok(out)
}
struct Host<'a> {
    world: &'a mut World,
    executable: std::sync::Arc<[u8]>,
}
impl core::World for Host<'_> {
    fn phase(&self) -> i32 {
        self.world
            .resource::<StageRun>()
            .scripted_sequence
            .state
            .stage_phase
    }
    fn crossed(&mut self, z: i32) -> Result<bool, String> {
        Ok(players(self.world)?.crossed_z(z))
    }
    fn play(&mut self, s: i32, v: i32, p: i32) -> Result<(), String> {
        self.world.resource_mut::<SoundCueQueue>().play(s, v, p);
        Ok(())
    }
    fn set_phase(&mut self, p: i32) {
        self.world
            .resource_mut::<StageRun>()
            .scripted_sequence
            .state
            .stage_phase = p;
    }
    fn blast(&mut self, m: i32, p: [i32; 3]) -> Result<(), String> {
        self.world
            .resource_mut::<WorldEffects>()
            .prop_break_effect(m, p);
        Ok(())
    }
    fn impact(&mut self, frames: i32, shake: i32) {
        let mut run = self.world.resource_mut::<StageRun>();
        run.prop_effect_frames = frames;
        run.prop_shake = shake;
    }
    fn random_word(&mut self) -> u32 {
        self.world
            .resource_mut::<CombatDirector>()
            .shared_random_word()
    }
    fn fragment(&mut self, m: i32, p: [i32; 3], h: i16) -> Result<(), String> {
        //Immutable executable bytes only; live RNG/pool stay borrowed actual owners.
        let exe = &self.executable;
        self.world
            .resource_scope(|world, mut combat: Mut<CombatDirector>| {
                world
                    .resource_mut::<WorldEffects>()
                    .fixture_directed_fragment(exe, m, p, h, &mut combat)
            })
    }
    fn unlock_script(&mut self) {
        self.world
            .resource_mut::<StageRun>()
            .scripted_sequence
            .state
            .script_locked = false;
    }
}
pub(crate) fn advance(world: &mut World) -> Result<(), String> {
    validate(world)?;
    let executable = world.resource::<WorldCollision>().executable_handle();
    core::advance(&mut Host { world, executable })
}

///Derived control-only capability. Static14 decoration/door services remain
///on their existing path; this never claims a full43B000 transaction.
#[derive(Resource, Clone, Debug)]
pub(crate) struct Stage14ControlPlan {
    stage: crate::stage_catalog::StageId,
}
impl Stage14ControlPlan {
    pub(crate) fn applies_to(&self, stage: &crate::stage_catalog::StageId) -> bool {
        &self.stage == stage && stage.campaign_index() == Some(3)
    }
}
pub(crate) fn install(world: &mut World) -> Result<(), String> {
    let stage = world
        .get_resource::<StageBlueprint>()
        .ok_or("Stage14 control content absent")?
        .stage_id
        .clone();
    if stage.campaign_index() != Some(3) {
        world.remove_resource::<Stage14ControlPlan>();
        return Ok(());
    }
    validate(world)?;
    scene_clock::owner(world)?;
    world.insert_resource(Stage14ControlPlan { stage });
    Ok(())
}
pub(crate) fn legacy_active(
    stage: Res<StageBlueprint>,
    plan: Option<Res<Stage14ControlPlan>>,
    full: Option<Res<static_frame_pipeline::StaticFramePlan>>,
) -> bool {
    full.is_none() && plan.is_some_and(|p| p.applies_to(&stage.stage_id))
}
///Observer predicate for the later42CCE0 scheduler. It must not re-test the
///player position after actor-late has moved across the threshold.
pub(crate) fn observes_control(stage: &StageBlueprint, plan: Option<&Stage14ControlPlan>) -> bool {
    plan.is_some_and(|p| p.applies_to(&stage.stage_id))
}
pub(crate) fn try_legacy_frame(world: &mut World) -> Result<(), String> {
    let plan = world
        .get_resource::<Stage14ControlPlan>()
        .ok_or("Stage14 control is not installed")?;
    if !plan.applies_to(&world.resource::<StageBlueprint>().stage_id) {
        return Err("Stage14 control stage identity differs".into());
    }
    if world.contains_resource::<static_frame_pipeline::StaticFramePlan>() {
        return Err("Stage14 control clock already belongs to the full static transaction".into());
    }
    validate(world)?;
    scene_clock::advance_non_subway(world)?;
    advance(world)
}
pub(crate) fn control_frame(world: &mut World) {
    if let Err(error) = try_legacy_frame(world) {
        error!("Stage14 source control: {error}");
        world.write_message(bevy::app::AppExit::error());
    }
}
pub(crate) fn queue_install(commands: &mut Commands) {
    commands.queue(|world: &mut World| {
        if let Err(error) = install(world) {
            error!("Stage14 source control installation: {error}");
            world.write_message(bevy::app::AppExit::error());
        }
    });
}
///Used to suppress ONLY the old carried-clock decrement. The static batch
///itself stays on its existing path when a whole-frame plan is unavailable.
pub(crate) fn installed(stage: Res<StageBlueprint>, plan: Option<Res<Stage14ControlPlan>>) -> bool {
    observes_control(&stage, plan.as_deref())
}
