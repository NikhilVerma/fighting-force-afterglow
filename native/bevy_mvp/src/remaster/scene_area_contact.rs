//! Live actor/map services for a scene object's synchronous00439440 call.
//! Queries borrow actual state; SourceSceneObject rows remain the same pool
//! through nested391C0 callbacks. No queue substitutes for the damage callback.
use super::*;
use bevy::ecs::{query::QueryData,system::SystemParam};
use fighting_force_pc_core::{pc_attack_object_scan::{self,AttackRecord},pc_scene_static_initializer::SourceSceneObject};
use super::{native_area_contact as area,vulkan_outgoing::{OutgoingNpc,OutgoingPlayer,OutgoingServices,DedicatedNpcState}};

#[derive(QueryData)]#[query_data(mutable)]
struct ScenePlayer{
    completion:&'static mut super::player_action_completion::PlayerActionCompletion,
    entity:Entity,slot:&'static ActorSlot,character:&'static CharacterId,body:&'static Body,
    fighter:&'static mut Fighter,stride:&'static mut PlayerStride,heading:&'static mut PlayerHeading,
    equipment:&'static mut PlayerEquipment,pose:Option<&'static SimulationPose>,
    elevation:&'static crate::actor_elevation::ActorElevation,contacts:&'static mut ActorContactHistory,
    counter:&'static mut crate::vulkan_runtime::PlayerContactCounter,
}
#[derive(QueryData)]#[query_data(mutable)]
struct SceneNpc{
    entity:Entity,slot:&'static ActorSlot,character:&'static CharacterId,body:&'static Body,
    fighter:&'static mut Fighter,brain:&'static mut EnemyBrain,equipment:&'static mut EnemyEquipment,
    elevation:&'static mut crate::actor_elevation::ActorElevation,contacts:&'static mut ActorContactHistory,
    pose:Option<&'static SimulationPose>,reaction:Option<&'static mut EnemyReaction>,startup:Option<&'static EnemyStartupAction>,
    pending:&'static mut npc_action_state::PendingNpcReaction,death:Option<&'static mut crate::enemy_life::EnemyDeath>,
    feedback:&'static mut npc_hit_feedback::NpcHitFeedback,mounted:Option<&'static MountedRider>,
    scripted:Option<&'static mut ScriptedActorPlayback>,playback:Option<&'static mut crate::source_action_playback::SourceActionPlayback>,
    vulkan:Option<&'static mut crate::vulkan_runtime::VulkanRuntime>,jet:Option<&'static mut crate::jet_ground_movement::JetActionState>,
    jet_runtime:Option<&'static mut jet_native_controller::JetRuntime>,
}
#[derive(SystemParam)]
pub(super) struct SceneAreaContact<'w,'s>{
    players:Query<'w,'s,ScenePlayer,(With<Player>,Without<Enemy>)>,
    npcs:ParamSet<'w,'s,(
        Query<'w,'s,(Entity,Option<&'static EnemyBrain>,Has<VehicleBrain>,Has<BikeActor>),With<Enemy>>,
        Query<'w,'s,SceneNpc,(With<Enemy>,Without<Player>)>,
    )>,
    bikes:Query<'w,'s,&'static mut BikeActor,(Without<Player>,Without<Enemy>)>,
    props:Query<'w,'s,&'static mut Prop>,
    slots: Option<ResMut<'w, ActorSlots>>,
    frame_geometry:Option<Res<'w,super::cached_actor_geometry::ActorFrameGeometry>>,
    rules:Res<'w,DamageRules>,lives:ResMut<'w,PlayerLives>,grapple:ResMut<'w,PlayerGrapple>,
    grab:ResMut<'w,enemy_grab::EnemyGrab>,target:ResMut<'w, crate::game::PlayerTargetSelections>,
}
/// One owner for shared resources, borrowed once by the ordered scene pass.
/// Pending death cells survive all rows until the explicit ECS barrier.
pub(super) struct Services<'a,'w,'s>{
    pub art:&'a CharacterAssets,pub camera:&'a CameraHeading,pub stage:&'a StageBlueprint,
    pub items:&'a mut WorldItems,pub effects:&'a mut WorldEffects,pub combat:&'a mut CombatDirector,
    pub retained_truck_slot:Option<usize>,
    pub sounds:&'a mut SoundCueQueue,pub commands:&'a mut Commands<'w,'s>,pub god_mode:bool,
    pub pending_deaths:&'a mut std::collections::HashMap<Entity,Option<crate::enemy_life::EnemyDeath>>,
}
impl SceneAreaContact<'_,'_>{
    /// Actual391C0, before actor views exist. Its8000 write happens inside the
    /// verified scan BEFORE any callback; accepted nested selection may clear it.
    fn objects(&mut self,rows:&mut[SourceSceneObject],collision:&mut WorldCollision,run:&mut StageRun,
        owner:i16,point:[i32;3],s:&mut Services<'_,'_,'_>)->Result<bool,String>{
        let exe=collision.executable_handle();
        //391C0 has one lazy source-ordered selector for melee and moving
        //objects. Read no later geometry after a hit or preexisting8000.
        let slot = u8::try_from(owner).ok().filter(|&v| v < 8)
            .map(ActorSlot).ok_or("moving object attacker outside the roster")?;
        let mut player = self.players.iter_mut().find(|p| *p.slot == slot);
        let mut query = self.npcs.p1();
        let mut npc = query.iter_mut().find(|n| *n.slot == slot);
        let (position, heading, history, bonus) = if let Some(p) = player.as_mut() {
            (p.body.source_position, p.heading.index, &mut *p.contacts, &mut p.fighter.bonus_tokens)
        } else if let Some(n) = npc.as_mut() {
            (n.body.source_position, n.brain.heading_index, &mut *n.contacts, &mut n.fighter.bonus_tokens)
        } else {
            let saved = self.slots.as_deref_mut().and_then(|slots| slots.retired_striker(slot))
                .ok_or_else(|| format!("moving object has no live or retired attacker in slot {owner}"))?;
            debug!("moving object uses retired attacker {owner} at tick {}", run.ticks);
            let [x, z] = saved.position;
            (FixedPoint { x, z }, saved.heading, &mut saved.contacts, &mut saved.bonus_tokens)
        };
        let hit = canonical_scene_melee::scan(point, history, collision, run, rows, self.props.iter())?;
        let Some(hit)=hit else{return Ok(false)};
        if let Some(side)=hit.oriented_side{run.last_object_contact_side=side;}
        let code=i8::try_from(hit.collision_code).map_err(|_|"391C0 callback code exceeds PC table")?;
        if matches!(code,0|2|3){return Ok(false)}
        let record=hit.record_index;let slot=collision.linked_scene_slot(record);
        let point=[point[0],point[1],point[2],0];
        if matches!(code,8|23|24){
            return native_map_contact::dispatch_scene_rows(code,rows,slot.ok_or("391C0 scene callback has no exact canonical link")?,record,collision,point,
                u8::try_from(owner).map_err(|_|"391C0 owner exceeds source slots")?,position,heading,
                breakable_panel_response::Services{exe:&exe,camera:s.camera.current,run,items:s.items,effects:s.effects,combat:s.combat,sounds:s.sounds}).map(|v|v!=0);
        }
        let order=collision.object_order_for_record(record).ok_or("391C0 nonempty MPD callback needs actual counter/scene host")?;
        let mut prop=self.props.iter_mut().find(|p|p.collision_order==order).ok_or("391C0 physical callback lacks canonical Prop")?;
        let fixture=s.stage.props.iter().find(|p|p.collision_order==order).and_then(|p|p.fixture.as_ref());
        let special=slot.is_some()&&slot==s.retained_truck_slot;
        let stage_index=s.stage.stage_id.campaign_index().ok_or("391C0 stage index absent")?as i32;
        //Borrow the whole actual pool before creating310's disjoint
        //following-word borrow. The security door owns a first15C scan.
        let striker = native_map_contact::MapStriker { bonus, heading: heading as i16 };
        // Only the 310 callback may mutate the immediately following model.
        // The security door instead needs the complete rows for its 15C scan.
        let mut services = native_map_contact::MapContactServices {
            collision, run, items: s.items, effects: s.effects, combat: s.combat, sounds: s.sounds,
            exe: &exe, camera: s.camera.current, heading, stage_index, sequence: true, special,
            fixture, scene_rows: None,
        };
        let response = if code == 9 && prop.model_id == 0x310 {
            let next = slot.ok_or("scene310 missing collider link")?.checked_add(1)
                .ok_or("scene310 following slot overflow")?;
            let following = rows.get_mut(next).ok_or("scene310 following live row absent")?;
            native_map_contact::dispatch_model310_contact(
                &mut prop, Some(striker), point, &mut following.model_id, services,
            )?
        } else {
            if code == 22 {
                services.scene_rows = Some(rows);
            }
            native_map_contact::dispatch_contact_with_actor(
                code, native_map_contact::RecordBinding::PhysicalProp, &mut prop, striker, point,
                services,
            )?
        };
        Ok(response != 0)
    }
}
impl SceneAreaContact<'_,'_>{
    pub(super) fn contact(&mut self,rows:&mut[SourceSceneObject],collision:&mut WorldCollision,run:&mut StageRun,
        owner:i16,point:[i32;4],model:i32,s:&mut Services<'_,'_,'_>)->Result<i32,String>{
        //39440 overwrites fourth word0 before391C0. Its actor stage only
        //caches XYZ, so caller420D90's leading-point fourth word1 is not used.
        let xyz=[point[0],point[1],point[2]];
        if self.objects(rows,collision,run,owner,xyz,s)?{return Ok(2)}
        let identities=self.npcs.p0().iter().map(|(entity,brain,vehicle,bike)|{
            let kind=brain.map(|brain|brain.source_type).or(if vehicle{Some(17)}else if bike{Some(51)}else{None});
            (entity,kind)
        }).collect::<Vec<_>>();
        for (entity,kind) in identities{
            let kind=kind.ok_or_else(||format!("scene39440 allocated NPC{entity:?} has no actual source identity"))?;
            //Original excludes these BEFORE animation/pose reads.
            if matches!(kind,-1|17|51){continue}
            if self.npcs.p1().get(entity).is_err(){return Err(format!("scene39440 allocated NPC{entity:?} lacks canonical receiver fields"))}
        }
        let exe=collision.executable_handle();
        let mut player_data=self.players.iter_mut().collect::<Vec<_>>();
        if player_data.len()!=1||player_data[0].slot.0!=0{return Err("scene39440 requires the real current solo player0 pair owner".into())}
        let p=&mut player_data[0];
        let player_position=[p.body.source_position.x,p.elevation.source_fixed(),p.body.source_position.z];
        let action=player_held_victim_action_for(*p.character,&p.fighter,&p.stride,&p.equipment,&self.grapple,s.art,s.items)?;
        let kind=p.character.player_source_kind().ok_or("scene39440 player bank identity invalid")?;
        let player_pose=p.pose.ok_or("scene39440 player lacks authoritative cached pose")?;
        let hands=if let Some(cache)=self.frame_geometry.as_deref(){let view=if super::actor_presence::project(*p.slot,true,kind,Some(&self.lives))?.is_some(){cache.view(p.entity,*p.slot)}else{cache.retained_slot_view(*p.slot)?};[view.joint(s.art,3,s.camera.pose())?,view.joint(s.art,2,s.camera.pose())?]}else{[s.art.simulation_joint_point_fixed(*p.character,player_pose,3,player_position,p.heading.index,s.camera.pose())?,
             s.art.simulation_joint_point_fixed(*p.character,player_pose,2,player_position,p.heading.index,s.camera.pose())?]};
        let mut motion=[None;8];
        motion[0]=Some(area::AreaMotion{grace:0,vertical_sum:p.elevation.source_fixed().wrapping_add(pose_root(s.art,*p.character,player_pose)?),loaded:s.art.source_bank_loaded(*p.character)});
        let player_entity=p.entity;
        let mut players=vec![OutgoingPlayer{completion:Some(&mut p.completion),electrical:None,contacts:&mut p.contacts,body:None,slot:0,present:super::actor_presence::project(ActorSlot(0),true,kind,Some(&self.lives))?.is_some(),actor_type:kind,
            position:player_position,radius:0x78,action,fighter:&mut p.fighter,stride:&mut p.stride,heading:&mut p.heading,
            equipment:&mut p.equipment,cached_hands:hands,contact_counter:&mut p.counter.0}];
        let mut npc_query=self.npcs.p1();
        let mut npc_data=npc_query.iter_mut().filter(|n|!matches!(n.brain.source_type,-1|17|51)).collect::<Vec<_>>();
        npc_data.sort_by_key(|n|n.entity);
        for n in &npc_data{s.pending_deaths.entry(n.entity).or_insert(None);}
        let ids=npc_data.iter().map(|n|n.entity).collect::<Vec<_>>();
        let mut death_cells=s.pending_deaths.iter_mut().filter(|(e,_)|ids.contains(e)).collect::<Vec<_>>();
        death_cells.sort_by_key(|(entity,_)|**entity);
        let mut npcs=Vec::new();
        for (n,(entity,cell)) in npc_data.iter_mut().zip(death_cells){
            if n.entity!=*entity{return Err("scene39440 pending death owner mismatch".into())}
            let slot=usize::from(n.slot.0);if !(2..8).contains(&slot){return Err("scene39440 NPC outside original slots2..7".into())}
            let root=if let Some(p)=n.scripted.as_deref(){p.roots()[0]}else if let Some(p)=n.playback.as_deref(){p.roots()[0]}
                else{pose_root(s.art,*n.character,n.pose.ok_or("scene39440 generic NPC lacks authoritative cached pose")?)?};
            motion[slot]=Some(area::AreaMotion{grace:n.brain.spawn_grace_remaining as i16,
                vertical_sum:n.elevation.source_fixed().wrapping_add(root),loaded:s.art.source_bank_loaded(*n.character)});
            let dedicated=if let Some(playback)=n.scripted.as_deref_mut(){
                if n.playback.is_some(){return Err("scene39440 NPC has competing playback owners".into())}
                Some(DedicatedNpcState::Scripted{playback})
            }else if let Some(playback)=n.playback.as_deref_mut(){match(n.vulkan.as_deref_mut(),n.jet.as_deref_mut()){
                (Some(runtime),None)=>Some(DedicatedNpcState::Vulkan{playback,runtime}),
                (None,Some(counters))=>Some(DedicatedNpcState::Jet{playback,counters,runtime:n.jet_runtime.as_deref_mut().ok_or("scene39440 Jet lifecycle owner absent")?}),
                _=>return Err("scene39440 playback lacks its native controller owner".into()),
            }}else{None};
            npcs.push(OutgoingNpc{elevation:&mut n.elevation,contacts:&mut n.contacts,entity:n.entity,slot:*n.slot,body:n.body,
                fighter:&mut n.fighter,brain:&mut n.brain,character:*n.character,equipment:&mut n.equipment,pose:n.pose,
                reaction:n.reaction.as_deref_mut(),startup:n.startup,pending_reaction:Some(&mut n.pending),dedicated,
                death:n.death.as_deref_mut(),hit_feedback:Some(&mut n.feedback),pending_death:Some(cell),mounted:n.mounted});
        }
        let mut outgoing=OutgoingServices{grapple:Some(&mut self.grapple),frame_geometry:self.frame_geometry.as_deref(),art:s.art,exe:&exe,rules:&self.rules,camera:s.camera.pose(),items:s.items,
            effects:s.effects,combat:s.combat,sounds:s.sounds,god_mode:s.god_mode};
        let tick=run.ticks;
        let result=if owner==0{
            let mut owner=players.remove(0);
            area::resolve_after_object_scan(area::AreaOwner::Player{entity:player_entity,player:&mut owner},xyz,model,
                &mut players,&mut npcs,&motion,&mut outgoing,run,&mut self.lives,self.target.get_mut(crate::game::PlayerSlot::FIRST),tick,
                &mut area::BikeMounts{bikes:&mut self.bikes},&mut self.grab)
        } else {
            let mut active;
            let attacker = if let Some(index) = npcs.iter().position(|n| i16::from(n.slot.0) == owner) {
                active = npcs.remove(index);
                area::AreaOwner::Npc(&mut active)
            } else {
                let slot = ActorSlot(u8::try_from(owner).map_err(|_| "invalid moving object attacker")?);
                let saved = self.slots.as_deref_mut().and_then(|slots| slots.retired_striker(slot))
                    .ok_or_else(|| format!("moving object lost attacker in slot {owner}"))?;
                area::AreaOwner::Retired(slot, saved)
            };
            area::resolve_after_object_scan(attacker, xyz, model, &mut players, &mut npcs,
                &motion, &mut outgoing, run, &mut self.lives,
                self.target.get_mut(crate::game::PlayerSlot::FIRST), tick,
                &mut area::BikeMounts { bikes: &mut self.bikes }, &mut self.grab)
        };
        //Publish pending structural updates after all actual mutable owner views
        //are released, including partial work when a later source service errs.
        drop(npcs);drop(players);drop(npc_data);drop(npc_query);drop(player_data);
        for mut n in self.npcs.p1().iter_mut(){n.pending.flush(s.commands,n.entity);}
        for (&entity,death) in s.pending_deaths.iter(){if let Some(death)=death{s.commands.entity(entity).insert(*death);}}
        result
    }
    pub(super) fn prop_gate(&self,order:usize)->Option<i8>{self.props.iter().find(|p|p.collision_order==order).map(|p|p.collision_code)}
    pub(super) fn live_shape(&self,rows:&[SourceSceneObject],collision:&WorldCollision,run:&StageRun,record:usize)
        ->Result<fighting_force_pc_core::pc_collision::RuntimeShape,String>{
        let prop=collision.object_order_for_record(record).and_then(|order|self.props.iter().find(|p|p.collision_order==order));
        super::scene_collision_view::record(rows,collision,run,record,prop)
    }
}

pub(super) struct HazardActorServices<'a,'b,'w,'s,'cw,'cs>{
    pub actors:&'a mut SceneAreaContact<'w,'s>,pub services:&'a mut Services<'b,'cw,'cs>,
}
impl super::scene_hazard_motion::HazardContacts for HazardActorServices<'_,'_,'_,'_,'_,'_>{
    fn damage(&mut self,rows:&mut[SourceSceneObject],collision:&mut WorldCollision,run:&mut StageRun,
        owner:i16,point:[i32;4],model:i32)->Result<(),String>{
        self.actors.contact(rows,collision,run,owner,point,model,self.services).map(|_|())
    }
    fn prop_gate(&self,order:usize)->Option<i8>{self.actors.prop_gate(order)}
    fn runtime_shape(&self,rows:&[SourceSceneObject],collision:&WorldCollision,run:&StageRun,record:usize)
        ->Result<fighting_force_pc_core::pc_collision::RuntimeShape,String>{self.actors.live_shape(rows,collision,run,record)}
}

fn pose_root(art:&CharacterAssets,character:CharacterId,pose:&SimulationPose)->Result<i32,String>{
    if let Some(root)=pose.vertical_root{return Ok(root)}
    art.clip(character,&pose.clip)?.frames.get(pose.frame).map(|frame|frame.root[0])
        .ok_or_else(||"scene39440 cached pose frame outside actual bank".into())
}
