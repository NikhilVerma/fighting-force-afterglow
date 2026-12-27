//!Recreate derived stage services after canonical checkpoint owners/remapping.
//!The accepted schedule mode is saved; slot profiles/plans are NOT saved state.
use super::*;
pub(crate) fn rebuild(world:&mut World,static_pipeline_active:bool)->Result<(),String>{
    //Never retain an outgoing stage's execution plan if validation fails.
    world.remove_resource::<static_frame_pipeline::StaticFramePlan>();
    //Preserve the two existing restore constructors and their relative order.
    stage14_explosion_control::install(world)?;
    stage15_opening_control::install(world)?;
    stage13_hall_host::install(world)?;
    stage22_demolition_control::install(world)?;
    stage12_gate_cleanup::restore_bindings(world)?;
    //Standalone legacy controls also consume their own derived metadata.
    //Only accepted execution mode controls canonical static activation.
    if static_pipeline_active{static_frame_pipeline::install(world)}else{Ok(())}
}

///Entity-free results of validating a complete restored domain in a disposable World.
///No source cache, tick, graphics store, camera or UI resource is transferred.
pub(crate) struct PreparedRestoredStageServices {
    stage: crate::stage_catalog::StageId,
    stage14: Option<stage14_explosion_control::Stage14ControlPlan>,
    stage15: Option<stage15_opening_control::Stage15ControlPlan>,
    hall: Option<stage13_hall_host::HallSceneBindings>,
    demolition: Option<stage22_demolition_control::Stage22Demolition>,
    cleanup: Option<stage12_gate_cleanup::Stage12GateCleanup>,
    static_frame: Option<static_frame_pipeline::StaticFramePlan>,
}
impl PreparedRestoredStageServices {
    ///Only the disposable domain is modified. Its actor/Prop/scene links must
    ///already resolve inside that World, exactly as they will after commit.
    pub(crate) fn prepare(staged: &mut World, static_pipeline_active: bool) -> Result<Self, String> {
        fn require<T: Resource>(world: &World) -> Result<(), String> {
            if world.contains_resource::<T>() { Ok(()) }
            else { Err(format!("restore staging owner absent: {}", std::any::type_name::<T>())) }
        }
        require::<StageBlueprint>(staged)?;
        require::<WorldCollision>(staged)?;
        require::<StageRun>(staged)?;
        let stage = staged.resource::<StageBlueprint>().stage_id.clone();
        if static_pipeline_active || stage.campaign_index().is_some_and(|i|matches!(i,1|2|4|6)) {
            require::<scene_update_order::SceneUpdateOrder>(staged)?;
        }
        //Some legacy model readers use resource(), so admit their actual owner
        //resource before calling the existing validator on these saved bindings.
        if let Some(order) = staged.get_resource::<scene_update_order::SceneUpdateOrder>() {
            for binding in order.bindings() {
                match binding.owner {
                    Some(scene_update_order::SceneOwner::StaticRow { .. }) => require::<static_scene_rows::StaticSceneRows>(staged)?,
                    Some(scene_update_order::SceneOwner::EnvironmentControl { .. }) => require::<actor_environment_suffix::EnvironmentControls>(staged)?,
                    Some(scene_update_order::SceneOwner::ExtractedRail { .. }) => require::<rail_weapon::ExtractedRails>(staged)?,
                    _ => {},
                }
            }
        }
        rebuild(staged, static_pipeline_active)?;
        Ok(Self {
            stage,
            stage14: staged.remove_resource::<stage14_explosion_control::Stage14ControlPlan>(),
            stage15: staged.remove_resource::<stage15_opening_control::Stage15ControlPlan>(),
            hall: staged.remove_resource::<stage13_hall_host::HallSceneBindings>(),
            demolition: staged.remove_resource::<stage22_demolition_control::Stage22Demolition>(),
            cleanup: staged.remove_resource::<stage12_gate_cleanup::Stage12GateCleanup>(),
            static_frame: staged.remove_resource::<static_frame_pipeline::StaticFramePlan>(),
        })
    }
    ///Finale has separate Cine pools/services. Preserve presence of the saved
    ///ordinary execution mode without invoking any ordinary install callback.
    ///StaticFramePlan::validate is read-only and returns only stage/control data.
    pub(crate) fn prepare_finale(staged:&World,active:bool)->Result<Self,String>{
        let stage=staged.get_resource::<StageBlueprint>().ok_or("finale domain lacks stage owner")?.stage_id.clone();
        let static_frame=active.then(||static_frame_pipeline::validate(staged)).transpose()?;
        Ok(Self{stage,stage14:None,stage15:None,hall:None,demolition:None,cleanup:None,static_frame})
    }
    pub(crate) fn stage(&self) -> &crate::stage_catalog::StageId { &self.stage }
    ///Call only inside the accepted commit, after installing this same domain.
    ///All plans contain source slots/data, never staging-World Entity IDs.
    pub(crate) fn publish(self, world: &mut World) {
        fn optional<T: Resource>(world: &mut World, value: Option<T>) {
            if let Some(value) = value { world.insert_resource(value); }
            else { world.remove_resource::<T>(); }
        }
        optional(world, self.stage14);
        optional(world, self.stage15);
        optional(world, self.hall);
        optional(world, self.demolition);
        optional(world, self.cleanup);
        optional(world, self.static_frame);
    }
}

