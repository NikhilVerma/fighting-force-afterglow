//! Native owner for the subway callback, ordered train updates and script locks.
//! PC state layouts stay in the source adapter; ECS actors and collision share
//! this one controller. Rendering and camera only read its post-frame result.
use crate::game::{PlayerIntents, PlayerSlot};
use bevy::prelude::*;
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository,
    pc_campaign_texture_pages::CampaignTexturePages,
    pc_level_data,
    pc_ordered_stage_map::OrderedMapInit,
    pc_script_command20::ScriptCommandState,
    pc_script_gate_host::MapControlBindings,
    pc_script_lock::ScriptLock,
    pc_stage41_gate_object::{GateObject, GateObjectRuntime, GateObjectWorld},
    pc_stage41_runtime::{Stage41Runtime, SurfaceSettings},
    pc_stage41_surface_binding::{SubwaySurfaceBinding, SUBWAY_SURFACE_GROUP},
    pc_stage_control::PlayerGate,
};
use super::{game::{Body, Fighter, Player}, game_audio::SoundCueQueue,
    stage_flow::StageRun, telemetry::Telemetry, world_collision::WorldCollision};

/// Retained source inputs. A stage reset does not reset these globals.
#[derive(Resource, Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubwayCarry {
    pub countdown: i32,
    pub acceleration: [i16; 2],
    pub selected_side: i8,
    /// Retained 00c6f988 identity in the reused collision-record array.
    #[serde(with="checkpoint::optional_index")]
    pub map_slot_two: Option<usize>,
}
impl SubwayCarry {
    /// Cold-process input only: countdown is zero-filled BSS, acceleration
    /// comes from the supplied image. Campaign handoff must pass live values.
    pub fn fresh_process(exe: &[u8], selected_side: i8) -> Result<Self, String> {
        Ok(Self { countdown:0, selected_side, map_slot_two:None,
            acceleration:fighting_force_pc_core::pc_ordered_map_assets::subway_initial_acceleration(exe)? })
    }
}

#[derive(Resource, Clone, Debug)]
pub struct Stage41Host {
    pub runtime: Stage41Runtime,
    /// MPD origins parallel to ordered source train objects, for visual identity.
    pub train_origins: Vec<usize>,
    ///Exact expanded431BA0 identity, independent of filtered visuals.
    train_scene_slots:Vec<usize>,
    train_scene_origins:Vec<fighting_force_pc_core::pc_ordered_stage_map::ObjectOrigin>,
    initial: Stage41Runtime,
    bindings: MapControlBindings,
}
impl Stage41Host {
    pub fn from_initialized(repository: &AssetRepository, exe: &[u8],
        initialized: &OrderedMapInit, carry: SubwayCarry, collision_count: usize,
    ) -> Result<Self,String> {
        Self::from_initialized_stage(repository, exe, &crate::stage_catalog::StageId::parse("41")?,
            initialized, carry, collision_count)
    }
    pub fn from_initialized_stage(repository: &AssetRepository, exe: &[u8],
        stage: &crate::stage_catalog::StageId, initialized: &OrderedMapInit,
        carry: SubwayCarry, collision_count: usize,
    ) -> Result<Self,String> {
        if !matches!(stage.as_str(),"41"|"42") { return Err("unverified subway stage".into()); }
        let record = repository.read_record(&stage.stage_wad(), &stage.terrain_record("MPD"))?;
        let table = stage.model_table_va()
            .ok_or("subway source model table missing")?;
        let map = pc_level_data::stage_map_with_model_table(exe,
            &record.region[..record.declared_len], table)?;
        let gate = fighting_force_pc_core::pc_stage41_map_binding::slot_two_after_load(
            carry.map_slot_two, map.collision_records.iter().map(|row| row.type_code))?;
        let exits=fighting_force_pc_core::pc_stage41_map_binding::exit_slot_records(
            map.collision_records.iter().map(|row|row.type_code))?;
        let mut slots:Vec<_> = exits.into_iter().enumerate()
            .filter_map(|(slot,row)|row.map(|row|(slot,row))).collect();
        slots.extend(gate.map(|row|(2,row)));
        let bindings = MapControlBindings::from_slot_records(&map, &slots)?;
        if initialized.objects.len() != initialized.origins.len() {
            return Err("subway object origins do not match source pool".into());
        }
        let mut objects = Vec::new();
        let mut train_origins = Vec::new();let mut train_scene_slots=Vec::new();let mut train_scene_origins=Vec::new();
        for (slot,(object,origin)) in initialized.objects.iter().zip(&initialized.origins).enumerate() {
            if object.model_id != 302 { continue; }
            objects.push(GateObject { x:object.position.x,z:object.position.z,
                wait_timer:object.initializer.at_16,speed:object.initializer.at_18,
                phase:object.initializer.at_1c,channel_plus_one:object.initializer.at_1e });
            train_origins.push(origin.mpd_offset);train_scene_slots.push(slot);train_scene_origins.push(*origin);
        }
        if objects.is_empty() { return Err("subway source map has no registered train objects".into()); }
        let textures = CampaignTexturePages::load(repository,stage.as_str())?;
        let group = textures.group(SUBWAY_SURFACE_GROUP).ok_or("subway surface group missing")?;
        let binding = SubwaySurfaceBinding::new(group.descriptor_base)?;
        let surface = SurfaceSettings { alternate_resolution:false,
            descriptor_group_base:i16::try_from(group.descriptor_base).map_err(|_|"subway descriptor base exceeds source short")?,
            offsets:binding.packed_offsets(&textures.pages.descriptors)? };
        let world = GateObjectWorld { campaign_index:stage.campaign_index().ok_or("subway campaign index missing")? as i32,stage_state:0,script_locked:false,
            surface_counter:0,respawn_count:0,final_wave:false,
            acceleration:carry.acceleration,selected_side:carry.selected_side,
            collision_count:i32::try_from(collision_count).map_err(|_|"collision count exceeds source dword")?,player_z:[0;2] };
        let runtime = Stage41Runtime::new(world,objects,carry.countdown,gate.is_some(),surface)?;
        Ok(Self { initial:runtime.clone(),runtime,train_origins,train_scene_slots,train_scene_origins,bindings })
    }
    ///407430 never writes the source model; this typed callback owner has an
    ///immutable302 model contract and mutable exact GateObject fields only.
    pub(crate) fn object_model(&self,index:usize)->Result<i32,String>{
        self.runtime.objects.get(index).ok_or("subway callback object index absent")?;Ok(302)
    }
    pub(crate) fn object_for_scene_slot(&self,slot:usize)->Option<usize>{self.train_scene_slots.iter().position(|&actual|actual==slot)}
    pub(crate) fn bind_scene_update_owners(&self,order:&mut crate::game::scene_update_order::SceneUpdateOrder)->Result<(),String>{
        use crate::game::scene_update_order::SceneOwner;
        if order.stage().campaign_index().map(|index|index as i32)!=Some(self.runtime.world.campaign_index){return Err("subway scene index belongs to another stage".into())}
        let mut bindings=Vec::new();
        for(index,(&slot,origin))in self.train_scene_slots.iter().zip(&self.train_scene_origins).enumerate(){
            let slot=order.slot(slot)?;if order.initialized_origin(slot)?!=*origin{return Err("subway source slot provenance differs".into())}
            bindings.push((slot,SceneOwner::Stage41Object{object:index}));
        }order.bind_batch(bindings)
    }
    pub fn install_lock(&mut self, command: ScriptLock) -> Result<(),String> {
        if !matches!(command,ScriptLock::Callback | ScriptLock::AdvanceStageState | ScriptLock::FinalWave) {
            return Err(format!("subway has no callback for {command:?}"));
        }
        let mut state = ScriptCommandState { stage_state:self.runtime.world.stage_state,
            script_locked:self.runtime.world.script_locked };
        command.install(&mut state);
        self.runtime.world.stage_state=state.stage_state;
        self.runtime.world.script_locked=state.script_locked;
        self.runtime.world.final_wave=command.final_wave_after(self.runtime.world.final_wave);
        Ok(())
    }
    pub fn carry(&self, selected_side:i8) -> SubwayCarry {
        SubwayCarry { countdown:self.runtime.countdown,
            acceleration:self.runtime.world.acceleration,selected_side,
            map_slot_two:self.bindings.record(2) }
    }
    fn reset(&mut self) {
        let carry = SubwayCarry { countdown:self.runtime.countdown,
            acceleration:self.runtime.world.acceleration,selected_side:self.runtime.world.selected_side,
            map_slot_two:self.bindings.record(2) };
        self.runtime.clone_from(&self.initial);
        self.runtime.countdown=carry.countdown;
        self.runtime.world.acceleration=carry.acceleration;
        self.runtime.world.selected_side=carry.selected_side;
    }
}

pub fn reset(host:Option<ResMut<Stage41Host>>,run:Res<StageRun>) {
    if !run.started && let Some(mut host)=host { host.reset(); }
}

/// 0044e970 neutralizes input while boarding, but still advances the actor.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct BoardingParams<'w> {
    host: Option<Res<'w, Stage41Host>>,
    intents: ResMut<'w, PlayerIntents>,
}
pub(crate) fn suppress_boarding_input(params:BoardingParams<'_>) {
    boarding_for(crate::game::PlayerSlot::FIRST,params);
}

pub(crate) fn boarding_for(owner:crate::game::PlayerSlot,params:BoardingParams<'_>) {
    let BoardingParams { host, mut intents } = params;
    if host.is_some_and(|host|host.runtime.world.respawn_count > 0) {
        *intents.get_mut(owner) = super::game::PlayerIntent::default();
    }

}


#[derive(Component)]
pub(crate) struct PlayerVisibilityOverride(Visibility);

/// The terminal blink, permanent removal and subway boarding hide the same body.
pub fn sync_player_visibility(
    mut commands: Commands,
    host: Option<Res<Stage41Host>>,
    lives: Res<crate::player_life::PlayerLives>,
    mut players: Query<(Entity, &crate::game::ActorSlot, &mut Visibility, Option<&mut PlayerVisibilityOverride>), With<Player>>,
) {
    for (entity, slot, mut visibility, saved) in &mut players {
        let Ok(owner)=PlayerSlot::new(slot.0) else {
            error!("player visibility actor slot outside0..1"); continue;
        };
        //427BC0 checks each actual row's type and death-age bit2. Subway
        //boarding remains the shared source world override.
        let hidden=lives.get(owner).actor_removed() || lives.get(owner).source_death_age() & 2 != 0
            || host.as_ref().is_some_and(|host|host.runtime.world.respawn_count==2);
        if hidden {
            if *visibility == Visibility::Hidden {
                continue;
            }
            if let Some(mut saved) = saved {
                saved.0 = *visibility;
            } else {
                commands.entity(entity).insert(PlayerVisibilityOverride(*visibility));
            }
            *visibility = Visibility::Hidden;
        } else if let Some(saved) = saved {
            if *visibility == Visibility::Hidden {
                *visibility = saved.0;
            }
            commands.entity(entity).remove::<PlayerVisibilityOverride>();
        }
    }
}

/// Source 00440d40 order: actor pass, 0043b770 callback, ordered 0043b000
/// train updates, camera, interpreter. This runs once in that fixed chain.
///Real actor identities and positions at this callback boundary. No synthetic
///second player Entity is introduced for the core's fixed two-player inputs.
fn players(world:&World)->Result<(PlayerGate,Vec<(usize,Entity)>),String>{
    let mut positions=[(0,0);2];let mut health=[0;2];let mut identities=Vec::new();
    for actor in world.iter_entities().filter(|actor|actor.contains::<Player>()){
        let slot=usize::from(actor.get::<crate::game::ActorSlot>().ok_or("subway player slot absent")?.0);
        if slot>=2||identities.iter().any(|&(existing,_)|existing==slot){return Err("subway source player slots must be distinct0/1".into())}
        let body=actor.get::<Body>().ok_or("subway player Body absent")?;let fighter=actor.get::<Fighter>().ok_or("subway player vitality absent")?;
        positions[slot]=(body.source_position.x,body.source_position.z);health[slot]=i16::try_from(fighter.health).map_err(|_|"subway player health outside source short")?;
        identities.push((slot,actor.id()));
    }
    identities.sort_unstable_by_key(|&(slot,_)|slot);
    if identities.is_empty()||identities.iter().enumerate().any(|(index,&(slot,_))|index!=slot){return Err("subway source requires contiguous actual players from0".into())}
    Ok((PlayerGate{player_count:identities.len()as i32,positions,health},identities))
}
struct Services<'a>{collision:&'a mut WorldCollision,sounds:&'a mut SoundCueQueue,bindings:&'a MapControlBindings}
impl GateObjectRuntime for Services<'_>{
 type Error=String;
 fn sound(&mut self,id:i32,volume:i32,pitch:i32)->Result<i32,String>{Ok(self.sounds.play(id,volume,pitch))}
 fn volume(&mut self,handle:i32,volume:i32)->Result<(),String>{self.sounds.set_volume(handle,volume);Ok(())}
 fn set_map_control(&mut self,slot:usize,value:i16)->Result<(),String>{let record=self.bindings.record(slot).ok_or_else(||format!("unbound subway map slot{slot}"))?;self.collision.set_map_control(record,value)}
}
///43B770 stage/surface controller ONLY, before43B000 actor/static phases.
pub(crate) fn begin_control_frame(world:&mut World)->Result<(),String>{
 let(gate,_)=players(world)?;
 world.resource_scope(|world,mut host:Mut<Stage41Host>|{
  let requests=host.runtime.advance_stage_callback(&gate);
  world.resource_scope(|world,mut collision:Mut<WorldCollision>|{
   let mut sounds=world.resource_mut::<SoundCueQueue>();let mut services=Services{collision:&mut collision,sounds:&mut sounds,bindings:&host.bindings};
   for request in requests{match request{
    fighting_force_pc_core::pc_script_gate_host::GateRequest::SetObjectControl{slot,value}=>services.set_map_control(slot,value)?,
    fighting_force_pc_core::pc_script_gate_host::GateRequest::PlaySound{id,volume,pitch}=>{services.sound(id,volume,pitch)?;},
   }}Ok(())
  })
 })
}
///One actual407430 call. Refresh live actor/collider globals at entry and
///publish writes before the next source slot, not at the end of a train batch.
pub(crate) fn advance_object(world:&mut World,index:usize)->Result<(),String>{
 let(gate,identities)=players(world)?;
 world.resource_scope(|world,mut host:Mut<Stage41Host>|{
  host.object_model(index)?;
  let count=world.resource::<WorldCollision>().source_collision_count();
  host.runtime.world.collision_count=i32::try_from(count).map_err(|_|"subway collision count exceeds source dword")?;
  //Inactive source player storage can retain a prior407430 write. Refresh
  //only actual actor owners; do not manufacture/reset an absent second actor.
  for &(slot,_)in &identities{host.runtime.world.player_z[slot]=gate.positions[slot].1;}
  let before=host.runtime.world.collision_count;
  let result=world.resource_scope(|world,mut collision:Mut<WorldCollision>|{
   let mut sounds=world.resource_mut::<SoundCueQueue>();let Stage41Host{runtime,bindings,..}=&mut *host;
   let object=runtime.objects.get_mut(index).ok_or("subway callback index absent")?;
   fighting_force_pc_core::pc_stage41_gate_object::tick(object,&mut runtime.world,&mut Services{collision:&mut collision,sounds:&mut sounds,bindings})
  });
  //Preserve same-stack direct writes even if an actual nested service errors.
  if host.runtime.world.collision_count!=before{
   let count=usize::try_from(host.runtime.world.collision_count).map_err(|_|"negative subway collision count")?;
   world.resource_mut::<WorldCollision>().set_source_collision_count(count)?;
  }
  for(slot,entity)in identities{
   let z=host.runtime.world.player_z[slot];if z!=gate.positions[slot].1{
    let mut body=world.get_mut::<Body>(entity).ok_or("subway player vanished during callback")?;body.source_position.z=z;body.position=body.source_position.world();
   }
  }
  result
 })
}
pub(crate) fn advance_world_slot(world:&mut World,scene_slot:usize)->Result<(),String>{
 let index=world.get_resource::<Stage41Host>().ok_or("subway callback host absent")?.object_for_scene_slot(scene_slot).ok_or("source slot is not a registered subway object")?;
 advance_object(world,index)
}
///Retained batch schedule; global static traversal remains unactivated.
pub fn advance(world:&mut World){
 if !world.contains_resource::<Stage41Host>()||!world.resource::<StageRun>().started{return}
 let result=(||{
  begin_control_frame(world)?;
  let count=world.resource::<Stage41Host>().runtime.objects.len();
  for index in 0..count{advance_object(world,index)?;}
  let tick=world.resource::<StageRun>().ticks+1;
  let detail=format!("{:?}",world.resource::<Stage41Host>().runtime);
  if let Some(mut telemetry)=world.get_resource_mut::<Telemetry>(){telemetry.record_event(tick,"subway_control",&detail);}
  Ok::<(),String>(())
 })();
 if let Err(error)=result{error!("cannot advance subway callbacks: {error}");}
}

/// The common 0043b770 countdown runs outside subway stages too. Only one
/// owner is installed: this carry resource outside subway, Stage41Host inside.
pub fn advance_carried_clock(
    carry:Option<ResMut<SubwayCarry>>,
    sequence:Option<Res<crate::scripted_object_runtime::SequenceObjects>>,
    hall:Option<Res<crate::game::stage13_hall_host::HallSceneBindings>>,
) {
    //SequenceState.timer is C5DE58 while that controller owns the stage.
    //Carry retains the other globals, but its inactive countdown must not tick.
    if sequence.is_some()||hall.is_some(){return;} //Hall compatibility prefix already advances the same clock.
    if let Some(mut carry)=carry && carry.countdown>0 {carry.countdown-=1;}
}



#[path="stage41_checkpoint.rs"]
mod checkpoint;
pub(crate) use checkpoint::Stage41Snapshot;


