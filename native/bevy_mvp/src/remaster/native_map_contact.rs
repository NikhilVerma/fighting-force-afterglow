//! Shared synchronous map-object callback services. Source37CE0 owns action
//! eligibility and marks the actual4000 bit BEFORE entering this dispatcher.
//! Movement's undefined fourth stack word is deliberately classified standard0.
use crate::game::{PlayerPosesBeforeUpdate, PlayerSlot};
use super::*;
use crate::object_contact;
use crate::{
    enemy_combat::CombatDirector, game_audio::SoundCueQueue, world_collision::WorldCollision,
};
use bevy::prelude::*;
#[path = "thrown_object_contact.rs"]
mod thrown;
#[path = "native_scene_contact.rs"]
mod scene;
#[path = "native_prop_contact.rs"]
mod physical_prop;

#[derive(Clone,Copy)]
pub(super) enum RecordBinding{PhysicalProp,IndependentMap}

// Native compatibility policy:37CE0 defines only XYZ. Its fourth word is
// inherited stack data (PC_MOVEMENT_CONTACT_POINT_EVIDENCE.md). Choose the
// deterministic standard impact class rather than reconstructing that defect.
const STANDARD_IMPACT_CLASS: i32 = 0;

///Callback ONLY: do not test the already marked contact bit again. Every
///mutation uses canonical components/resources and survives later errors.
pub(super) fn dispatch_movement(world:&mut World,actor:Entity,record:usize)->Result<i32,String>{
    world.resource_scope(|world,mut combat:Mut<CombatDirector>|dispatch_movement_with_combat(world,actor,record,&mut combat))
}
///Same synchronous callback with an already borrowed canonical RNG owner.
///409210 can invoke38950 while its caller still owns this resource.
pub(super) fn dispatch_movement_with_combat(
    world:&mut World,actor:Entity,record:usize,combat:&mut CombatDirector,
)->Result<i32,String>{
    let scene_code={let c=world.resource::<WorldCollision>();let r=c.runtime_record(record,world.resource::<StageRun>().exit_barrier_open(),world.resource::<StageRun>().section==StageSection::GateOpened,None)?.collision_gate;
        matches!(r,8|23|24)};
    if scene_code{return dispatch_movement_with_scene(world,actor,record,combat,None)}
    if world.contains_resource::<crate::scripted_object_runtime::SequenceObjects>(){
        world.resource_scope(|world,mut sequence:Mut<crate::scripted_object_runtime::SequenceObjects>|{
            dispatch_movement_with_scene(world,actor,record,combat,Some(&mut sequence))
        })
    }else{dispatch_movement_with_scene(world,actor,record,combat,None)}
}
fn dispatch_movement_with_scene(world:&mut World,actor:Entity,record:usize,combat:&mut CombatDirector,
    mut sequence_owner:Option<&mut crate::scripted_object_runtime::SequenceObjects>)->Result<i32,String>{
    let collision = world.resource::<WorldCollision>();
    let target = collision.callback_target(record)
        .ok_or("movement callback record has no linked object")?;
    //37CE0 indexes C6D240 with the record's live gate, not the linked
    //object's own collision definition. Empty map callbacks still latch4000.
    let gate = collision.runtime_record(record, world.resource::<StageRun>().exit_barrier_open(),
        world.resource::<StageRun>().section == StageSection::GateOpened, None)?.collision_gate;
    let code = if let crate::world_collision::CollisionCallbackTarget::AppendedObject { order } = target {
        world.iter_entities().find_map(|e|e.get::<Prop>().filter(|p|p.collision_order==order).map(|p|p.collision_code))
            .unwrap_or(i8::try_from(gate).map_err(|_|"map callback gate exceeds callback table".to_string())?)
    } else { i8::try_from(gate).map_err(|_|"map callback gate exceeds callback table".to_string())? };
    if matches!(code,0|2|3) { return Ok(0); }
    if matches!(code,8|23|24) && world.contains_resource::<crate::scripted_object_runtime::SequenceObjects>() {
        return dispatch_canonical_scene(world,actor,record,code,combat);
    }
    let exe = collision.executable_handle();
    let stage_index = collision
        .stage_id()
        .campaign_index()
        .ok_or("map callback stage index absent")? as i32;
    let prop_entity = world
        .iter_entities()
        .find(|entity| {
            entity
                .get::<Prop>()
                .is_some_and(|prop| target.matches_prop(prop))
        })
        .map(|entity| entity.id())
        .ok_or("map callback has no canonical Prop owner")?;
    let prop = world.get::<Prop>(prop_entity).unwrap();

    let point = [
        prop.source_position.x,
        0x8001_0000u32 as i32,
        prop.source_position.z,
    ];
    let special=sequence_owner.as_deref().is_some_and(|rows|rows.is_retained_truck(prop.source_mpd_offset));
    let sequence=sequence_owner.is_some();
    let fixture = world
        .resource::<StageBlueprint>()
        .props
        .iter()
        .find(|source| source.collision_order == prop.collision_order)
        .and_then(|source| source.fixture.clone());
    let actor_ref = world.entity(actor);
    let heading = actor_ref
        .get::<PlayerHeading>()
        .map(|heading| heading.index)
        .or_else(|| {
            actor_ref
                .get::<EnemyBrain>()
                .map(|brain| brain.heading_index)
        }).or_else(||actor_ref.get::<BikeActor>().map(|bike|bike.motion.heading()))
        .ok_or("map callback actor heading absent")?;
    if actor_ref.get::<ActorContactHistory>().is_none() {
        return Err("map callback actor contact history absent".into());
    }
    let camera = world.resource::<CameraHeading>().current;
    world.resource_scope(|world, mut collision: Mut<WorldCollision>| {
        world.resource_scope(|world, mut run: Mut<StageRun>| {
            world.resource_scope(|world, mut items: Mut<WorldItems>| {
                world.resource_scope(|world, mut effects: Mut<WorldEffects>| {
                        world.resource_scope(|world, mut sounds: Mut<SoundCueQueue>| {
                            let [mut actor, mut object] = world
                                .get_entity_mut([actor, prop_entity])
                                .map_err(|error| error.to_string())?;
                            let bonus=if actor.contains::<Fighter>(){
                                &mut actor.get_mut::<Fighter>().ok_or("map callback Fighter vanished")?.into_inner().bonus_tokens
                            }else{
                                actor.get_mut::<crate::bike_contact_credit::BikeContactCredit>()
                                    .ok_or("map callback actor contact-credit owner absent")?.into_inner().credit_mut()
                            };
                            let mut prop = object
                                .get_mut::<Prop>()
                                .ok_or("map callback object vanished")?;
                            if code==9&&prop.model_id==0x310{
                                if !matches!(target,crate::world_collision::CollisionCallbackTarget::AppendedObject{..}){return Err("movement310 requires actual physical record".into())}
                                let following=sequence_owner.as_deref_mut().ok_or("movement310 actual scene owner absent")?
                                    .model310_following_placement(prop.source_mpd_offset)?;
                                return dispatch_model310_contact(&mut prop,Some(MapStriker{bonus,heading:heading as i16}),
                                    [point[0],point[1],point[2],STANDARD_IMPACT_CLASS],following,MapContactServices{
                                        collision:&mut collision,run:&mut run,items:&mut items,effects:&mut effects,combat,sounds:&mut sounds,
                                        exe:&exe,camera,heading,stage_index,sequence,special,fixture:fixture.as_ref(),scene_rows:None});
                            }
                            dispatch_optional_actor(code,
                                if matches!(target,crate::world_collision::CollisionCallbackTarget::AppendedObject{..}){RecordBinding::PhysicalProp}else{RecordBinding::IndependentMap},
                                &mut prop,
                                Some(MapStriker{bonus,heading:heading as i16}),
                                [point[0],point[1],point[2],STANDARD_IMPACT_CLASS],
                                MapContactServices {
                                    collision: &mut collision,
                                    run: &mut run,
                                    items: &mut items,
                                    effects: &mut effects,
                                    combat: &mut *combat,
                                    sounds: &mut sounds,
                                    exe: &exe,
                                    camera,
                                    heading,
                                    stage_index,
                                    sequence,
                                    special,
                                    fixture: fixture.as_ref(),
                                    scene_rows:if code==22{sequence_owner.as_deref_mut().map(|rows|rows.ordered_rows_mut())}else{None},
                                },
                            )
                        })
                })
            })
        })
    })
}

///One service bundle for World and ordinary SystemParam callers. It owns
///borrowed references only; callers do not obtain a second resource owner.
pub(super) struct MapContactServices<'a> {
    pub collision: &'a mut WorldCollision,
    pub run: &'a mut StageRun,
    pub items: &'a mut WorldItems,
    pub effects: &'a mut WorldEffects,
    pub combat: &'a mut CombatDirector,
    pub sounds: &'a mut SoundCueQueue,
    pub exe: &'a [u8],
    pub camera: i16,
    pub heading: u16,
    pub stage_index: i32,
    pub sequence: bool,
    pub special: bool,
    pub fixture: Option<&'a crate::content::FixtureDefinition>,
    pub scene_rows:Option<&'a mut[fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject]>,
}
pub(super) fn dispatch_borrowed(
    mut prop: &mut Prop,
    fighter: &mut Fighter,
    point: [i32; 3],
    services: MapContactServices<'_>,
) -> Result<i32, String> {
    let code = prop.collision_code;
    dispatch_borrowed_with_record(code,RecordBinding::PhysicalProp,prop,fighter,point,services)
}

pub(super) fn dispatch_borrowed_with_code(
    code: i8,
    mut prop: &mut Prop,
    fighter: &mut Fighter,
    point: [i32;3],
    services: MapContactServices<'_>,
) -> Result<i32,String> {
    dispatch_borrowed_with_record(code,RecordBinding::IndependentMap,prop,fighter,point,services)
}
pub(super) fn hit_firebox_physical(prop:&mut Prop,point:[i32;3],bonus:Option<&mut i16>,services:breakable_panel_response::Services<'_>)->Result<i32,String>{
    physical_prop::firebox(prop,point,bonus,services)
}
pub(super) fn hit_furniture_physical(code:i8,prop:&mut Prop,point:[i32;4],actor:Option<(i16,&mut i16)>,services:breakable_panel_response::Services<'_>)->Result<i32,String>{
    physical_prop::furniture(code,prop,point,actor,services)
}
pub(super) fn hit_metal_panel_physical(prop:&mut Prop,point:[i32;3],bonus:Option<&mut i16>,services:breakable_panel_response::Services<'_>)->Result<i32,String>{
    physical_prop::metal_panel(prop,point,bonus,services)
}
///Record ownership must come from the selected collision identity. An MPD
///record cannot borrow the linked object's physical counter as a substitute.
pub(super) fn dispatch_borrowed_with_record(
    code:i8,binding:RecordBinding,mut prop:&mut Prop,fighter:&mut Fighter,
    point:[i32;3],services:MapContactServices<'_>,
)->Result<i32,String>{
    let heading=services.heading as i16;
    dispatch_optional_actor(code,binding,prop,Some(MapStriker{bonus:&mut fighter.bonus_tokens,heading}),
        [point[0],point[1],point[2],STANDARD_IMPACT_CLASS],services)
}
pub(super) struct MapStriker<'a>{pub bonus:&'a mut i16,pub heading:i16}
///Explicit391C0/43A8F0 real-actor point. Movement's compatibility
///wrapper keeps its own standard0 policy; held callers supply source1.
pub(super) fn dispatch_contact_with_actor(code:i8,binding:RecordBinding,prop:&mut Prop,
    striker:MapStriker<'_>,point:[i32;4],services:MapContactServices<'_>)->Result<i32,String>{
    //Independent map counter/gate cannot silently borrow linked Prop.health.
    //The scene-row entry owns8/23/24; other writers need actualrecordviews.
    if matches!(binding,RecordBinding::IndependentMap)&&!matches!(code,0|2|3|8){
        return Err(format!("held map callback{code} requires its actual independent record owner"));
    }
    //Existing generic9 adapter discards310's following-row write. Do not
    //promote that incomplete representation through the new shared caller.
    if code==9&&prop.model_id==0x310 {
        return Err("code9 model310 requires its actual following scene-row mutation owner".into());
    }
    dispatch_optional_actor(code,binding,prop,Some(striker),point,services)
}
///Source43CA80 model310 with a proven following scene word borrowed by caller.
///Null and real actors share the same callback and optional credit semantics.
pub(super) fn dispatch_model310_contact(prop:&mut Prop,mut striker:Option<MapStriker<'_>>,point:[i32;4],
    following_model:&mut i32,services:MapContactServices<'_>)->Result<i32,String>{
    if prop.model_id!=0x310||prop.collision_code!=9{return Err("following scene join requires actual model310/code9".into())}
    thrown::apply_optional_actor_with_following(9,prop,[point[0],point[1],point[2]],
        striker.as_mut().map(|s|(&mut *s.bonus,s.heading)),point[3]!=0,services.special,
        services.run,services.exe,services.camera,services.items,services.effects,services.combat,services.sounds,
        Some(following_model))?;
    Ok(1)
}
pub(super) fn dispatch_without_actor(code:i8,binding:RecordBinding,prop:&mut Prop,point:[i32;4],services:MapContactServices<'_>)->Result<i32,String>{
    dispatch_optional_actor(code,binding,prop,None,point,services)
}
fn dispatch_optional_actor(code:i8,binding:RecordBinding,mut prop:&mut Prop,mut striker:Option<MapStriker<'_>>,
    contact:[i32;4],services:MapContactServices<'_>)->Result<i32,String>{
    if code==22 {
        if !matches!(binding,RecordBinding::PhysicalProp){return Err("security-door22 requires its actual physical record owner".into())}
        let rows=services.scene_rows.ok_or("security-door22 requires actual ordered scene owner")?;
        return super::security_door_response::hit(prop,[contact[0],contact[1],contact[2]],
            striker.as_mut().map(|actor|&mut *actor.bonus),rows,
            breakable_panel_response::Services{exe:services.exe,camera:services.camera,run:services.run,
                items:services.items,effects:services.effects,combat:services.combat,sounds:services.sounds});
    }
    if code==23&&striker.is_none(){return Ok(0)} //43F900's first guard is param4!=NULL.
    let point=[contact[0],contact[1],contact[2]];let point_kind=contact[3];
    let attacker_heading=striker.as_ref().map(|actor|actor.heading);
    if code==12{
        if !matches!(binding,RecordBinding::PhysicalProp){return Err("code12 requires its actual physical counter and following owner".into())}
        return vehicle_body_response::hit(prop,contact,striker.as_mut().map(|actor|(actor.heading,&mut *actor.bonus)),
            breakable_panel_response::Services{exe:services.exe,camera:services.camera,run:services.run,items:services.items,
                effects:services.effects,combat:services.combat,sounds:services.sounds});
    }
    if code==1 {
        if !matches!(binding,RecordBinding::PhysicalProp){return Err("code1 MPD counter has no canonical independent owner".into())}
        return hit_firebox_physical(prop,point,striker.as_mut().map(|actor|&mut *actor.bonus),
            breakable_panel_response::Services{exe:services.exe,camera:services.camera,
                run:services.run,items:services.items,effects:services.effects,
                combat:services.combat,sounds:services.sounds});
    }
    if matches!(code,18|19){
        if !matches!(binding,RecordBinding::PhysicalProp){return Err("furniture MPD counter lacks actual independent owner".into())}
        return physical_prop::furniture(code,prop,contact,striker.as_mut().map(|actor|(actor.heading,&mut *actor.bonus)),
            breakable_panel_response::Services{exe:services.exe,camera:services.camera,run:services.run,
                items:services.items,effects:services.effects,combat:services.combat,sounds:services.sounds});
    }
    if code==16 {
        if !matches!(binding,RecordBinding::PhysicalProp){
            return Err("code16 MPD counter has no canonical independent owner".into())
        }
        return hit_metal_panel_physical(prop,point,striker.as_mut().map(|actor|&mut *actor.bonus),
            breakable_panel_response::Services{exe:services.exe,camera:services.camera,
                run:services.run,items:services.items,effects:services.effects,
                combat:services.combat,sounds:services.sounds});
    }
    let MapContactServices {
        mut collision,
        mut run,
        mut items,
        mut effects,
        mut combat,
        mut sounds,
        exe,
        camera,
        heading,
        stage_index,
        sequence,
        special,
        fixture,
        scene_rows:_,
    } = services;
    if matches!(code, 0 | 2 | 3) {
        return Ok(0);
    }
    match code {
        5 => {
            let definition = fixture
                .as_ref()
                .ok_or("code5 fixture source replacement definition absent")?;
            let hits = (prop.health - 1) as i16;
            Ok(i32::from(fixture_damage::apply_to_prop(
                &mut prop,
                hits,
                point,
                striker.as_mut().map(|actor|&mut *actor.bonus),
                &mut run,
                definition,
                &mut collision,
                camera,
                &mut items,
                &mut effects,
                &mut combat,
                &mut sounds,
            )?))
        }
        6 | 8 | 9 | 17 => {
            let handled = thrown::apply_optional_actor(
                code,
                &mut prop,
                point,
                striker.as_mut().map(|actor|(&mut *actor.bonus,actor.heading)),
                point_kind!=0,
                special,
                &mut run,
                &exe,
                camera,
                &mut items,
                &mut effects,
                &mut combat,
                &mut sounds,
            )?;
            if !handled {
                return Err(format!(
                    "source map callback{code} model{:x} unsupported",
                    prop.model_id
                ));
            }
            Ok(if matches!(code, 8 | 17) { 2 } else { 1 })
        }
        7 => {
            let mut bounds = prop.attack_shape.window_bounds(code)?;
            let mut object = fighting_force_pc_core::pc_window_break::WindowObject {
                model: prop.model_id,
                x: prop.source_position.x,
                z: prop.source_position.z,
            };
            let hit = effects.window_hit(
                &mut bounds,
                &mut object,
                striker.as_mut().map(|actor|&mut *actor.bonus),
                &mut run.prop_shake,
                &mut combat,
                &mut sounds,
            )?;
            prop.model_id = object.model;
            prop.collision_code = bounds.collision_code as i8;
            Ok(i32::from(hit))
        }
        10 => {
            if prop.health<1{return physical_prop::car_final_break(prop,point,striker.as_mut().map(|actor|&mut *actor.bonus),
                breakable_panel_response::Services{exe:&exe,camera,run:&mut run,items:&mut items,effects:&mut effects,combat:&mut combat,sounds:&mut sounds})}
            let (outcome, _) = prop.contact_car(
                point,
                point_kind,
                attacker_heading.unwrap_or(0),
                camera,
                stage_index,
                &exe,
                &mut items,
                &mut effects,
                &mut combat,
                &mut sounds,
            )?;
            if matches!(
                outcome,
                CarBodyHit::Transition {
                    phase: CarBodyPhase::Open
                }
            ) {
                if let Some(actor)=striker.as_mut(){*actor.bonus=actor.bonus.wrapping_add(1);}
            }
            Ok(2)
        }
        11 => {
            use fighting_force_pc_core::pc_vehicle_shell_hit::{
                ShellCollision, ShellObject, ShellWorld,
            };
            let shell = prop
                .shell
                .as_ref()
                .ok_or("code11 actual linked vehicle row absent")?;
            let mut state = ShellObject {
                model: prop.model_id,
                position: [
                    prop.source_position.x,
                    prop.bounce_y_fixed,
                    prop.source_position.z,
                ],
                heading: prop.source_heading,
                pitch_target: shell.pitch_target,
                roll_target: shell.roll_target,
                following_model: shell.following.model,
                part_anchor: [shell.following.position[0], shell.following.position[2]],
            };
            let mut bounds = ShellCollision {
                hits_minus_one: (prop.health - 1) as i16,
            };
            let mut globals = ShellWorld {
                contact_side: run.last_object_contact_side,
                loop_sound_handle: shell.loop_sound_handle,
            };
            let result = vehicle_shell_damage::apply(
                &mut bounds,
                &mut state,
                &mut [point[0], point[1], point[2], point_kind],
                striker.as_mut().map(|actor|(&mut *actor.bonus,actor.heading)),
                &mut globals,
                &exe,
                camera,
                &mut items,
                &mut effects,
                &mut combat,
                &mut sounds,
            );
            //Commit source writes even when a later service reports an error.
            prop.model_id = state.model;
            prop.health = i32::from(bounds.hits_minus_one) + 1;
            let shell = prop.shell.as_mut().unwrap();
            shell.pitch_target = state.pitch_target;
            shell.roll_target = state.roll_target;
            shell.following.model = state.following_model;
            shell.loop_sound_handle = globals.loop_sound_handle;
            run.last_object_contact_side = globals.contact_side;
            Ok(result?.return_code)
        }
        13 => {
            let position = [
                prop.source_position.x,
                prop.bounce_y_fixed,
                prop.source_position.z,
            ];
            let response = prop.contact_jeep(crate::jeep_impact::JeepContact {
                point,
                object_position: position,
                hit_word: point_kind,
                attacker_heading,
            })?;
            match response {
                crate::jeep_impact::JeepResponse::Impact(impact) => {
                    items.spawn_impact_flash(impact.model_id, impact.point, camera)?;
                    effects.body_debris(impact.point, impact.debris_heading, &mut combat)?;
                    sounds.push(impact.sound.id, impact.sound.volume, impact.sound.pitch);
                }
                crate::jeep_impact::JeepResponse::Breakup(breakup) => {
                    sounds.push(breakup.sound.id, breakup.sound.volume, breakup.sound.pitch);
                    effects.jeep_breakup(
                        &exe,
                        &breakup,
                        position,
                        prop.source_heading,
                        &mut combat,
                    )?;
                    if let Some(actor)=striker.as_mut(){*actor.bonus=actor.bonus.wrapping_add(breakup.attacker_hit_credit);}
                    run.prop_effect_frames = breakup.break_timer;
                    run.prop_shake = breakup.break_effect;
                }
                crate::jeep_impact::JeepResponse::RemovedWithoutEffects => {}
            }
            Ok(2)
        }
        14 => physical_prop::gate(prop,point,striker.as_mut().map(|actor|&mut *actor.bonus),
            if sequence{run.scripted_sequence.state.stage_phase==1}else{run.section==StageSection::GateArmed},
            breakable_panel_response::Services{exe:&exe,camera,run:&mut run,items:&mut items,effects:&mut effects,combat:&mut combat,sounds:&mut sounds}),
        15 => panel_contact(
            &mut prop,
            if sequence {
                run.scripted_sequence.state.stage_phase
            } else {
                run.source_stage_state()
            },
            point,
            striker.as_mut().map(|actor|&mut *actor.bonus),
            &mut run,
            &exe,
            camera,
            &mut items,
            &mut effects,
            &mut combat,
            &mut sounds,
        ),
        20 => {
            let hits = (prop.health - 1) as i16;
            Ok(i32::from(wall_gate_damage::hit(
                &mut prop,
                hits,
                point,
                striker.as_mut().map(|actor|&mut *actor.bonus),
                &mut run,
                &exe,
                camera,
                &mut items,
                &mut effects,
                &mut combat,
                &mut sounds,
            )?))
        }
        21 => Ok(
            if explosive_prop_damage::apply_to_prop(
                &mut prop,
                [point[0], point[1], point[2], point_kind],
                striker.as_mut().map(|actor|(&mut *actor.bonus,actor.heading)),
                &mut run,
                &exe,
                camera,
                &mut items,
                &mut effects,
                &mut combat,
                &mut sounds,
            )?
            .hit
            {
                2
            } else {
                0
            },
        ),
        other => Err(format!(
            "source37CE0 callback code{other} lacks a synchronous native service"
        )),
    }
}

///43E2D0 complete standard contact, including the source fragment/part order.
pub(super) fn panel_contact(
    prop: &mut Prop,
    stage_phase: i32,
    point: [i32; 3],
    bonus: Option<&mut i16>,
    run: &mut StageRun,
    exe: &[u8],
    camera: i16,
    items: &mut WorldItems,
    effects: &mut WorldEffects,
    combat: &mut CombatDirector,
    sounds: &mut SoundCueQueue,
) -> Result<i32, String> {
    prop.gate_motion
        .as_mut()
        .ok_or("code15 panel source motion absent")?
        .hit_timer = 8;
    if stage_phase != 1 {
        prop.health = 5;
        items.spawn_impact_flash(0x362, point, camera)?;
        return Ok(1);
    }
    items.spawn_impact_flash(0x361, point, camera)?;
    sounds.push(0x76, 0xff, 0x1800);
    sounds.push(0x86, 0xa0, 0x1800);
    let hits = (prop.health.wrapping_sub(1) as i16).wrapping_sub(1);
    if hits >= 0 {
        prop.health = i32::from(hits) + 1;
        return Ok(1);
    }
    prop.health = 0;
    prop.collision_code = 0;
    prop.model_id = 0x37;
    let motion = prop.gate_motion.as_mut().unwrap();
    motion.hit_timer = 0;
    // Code 15 clears the source +0x1a word used by panel shake.
    motion.base_z = 0;
    motion.extra_timer = 0;
    if let Some(bonus)=bonus{*bonus=bonus.wrapping_add(1);}
    sounds.push(0x75, 0xff, 0x1800);
    sounds.push(0x13, 0x60, 0x1800);
    run.prop_effect_frames = 8;
    run.prop_shake = 4;
    let x = prop.source_position.x;
    let z = prop.source_position.z;
    for (count, heading) in [(8, 0), (4, 0x400)] {
        for _ in 0..count {
            let y = -((combat.shared_random_word() & 0x7f) as i32).wrapping_shl(16);
            let offset = ((combat.shared_random_word() & 0x1ff) as i32 - 0x100).wrapping_shl(16);
            let model = 0x38a + (combat.shared_random_word() & 3) as i32;
            effects.fixture_directed_fragment(
                exe,
                model,
                [x.wrapping_add(offset), y, z],
                heading,
                combat,
            )?;
        }
    }
    for (model, y) in [(0x7e, 0xffa40000u32 as i32), (0x7d, 0xfeec0000u32 as i32)] {
        for offset in [-0x12c0000, -0x640000, 0x640000, 0x12c0000] {
            items.spawn_loose_part(model, [x.wrapping_add(offset), y, z], 0)?;
        }
    }
    Ok(1)
}



///The actual expanded scene slot is authoritative even when no Prop exists.
///Codes8/23 never read or write record+10; its absent native owner is not
///replaced by a Prop health value. Other families keep their explicit boundary.
/// Actual391C0/43F590/43F900 point and source identities. Unlike movement's
/// wrapper this does not replace the supplied point with an object center.
pub(super) fn dispatch_scene_borrowed(code:i8,row:&mut fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject,
    gate:&mut i16,point:[i32;4],slot:u8,position:FixedPoint,heading:u16,services:breakable_panel_response::Services<'_>)->Result<i32,String>{
    scene::dispatch(code,row,scene::ContactRecord{gate},point,scene::Striker{slot,position,heading},
        scene::SceneContactServices{exe:services.exe,camera:services.camera,items:services.items,
            effects:services.effects,combat:services.combat,sounds:services.sounds})
}

///391C0 whole-row continuation; source24 needs its actual linked child row.
pub(super) fn dispatch_scene_rows(code:i8,rows:&mut[fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject],slot:usize,record:usize,
    collision:&mut WorldCollision,point:[i32;4],actor_slot:u8,position:FixedPoint,heading:u16,services:breakable_panel_response::Services<'_>)->Result<i32,String>{
    collision.with_record_gate(record,|gate|scene::dispatch_rows(code,rows,slot,scene::ContactRecord{gate},point,
        scene::Striker{slot:actor_slot,position,heading},scene::SceneContactServices{exe:services.exe,camera:services.camera,
            items:services.items,effects:services.effects,combat:services.combat,sounds:services.sounds}))?
}

fn dispatch_canonical_scene(world:&mut World,actor:Entity,record:usize,code:i8,combat:&mut CombatDirector)->Result<i32,String>{
    let collision=world.resource::<WorldCollision>();
    let slot=collision.linked_scene_slot(record).ok_or("scene callback has no stable source slot")?;
    let exe=collision.executable_handle();
    let actor_ref=world.entity(actor);
    let striker=scene::Striker{
        slot:actor_ref.get::<ActorSlot>().ok_or("scene callback actor slot absent")?.0,
        position:actor_ref.get::<Body>().ok_or("scene callback actor Body absent")?.source_position,
        heading:actor_ref.get::<PlayerHeading>().map(|h|h.index)
            .or_else(||actor_ref.get::<EnemyBrain>().map(|b|b.heading_index))
            .or_else(||actor_ref.get::<BikeActor>().map(|b|b.motion.heading()))
            .ok_or("scene callback actor heading absent")?,
    };
    let camera=world.resource::<CameraHeading>().current;
    world.resource_scope(|world,mut objects:Mut<crate::scripted_object_runtime::SequenceObjects>|{
        let row=objects.ordered_row(slot).ok_or("scene callback slot absent")?;
        let point=[row.position.x,0x80010000u32 as i32,row.position.z,STANDARD_IMPACT_CLASS];
        world.resource_scope(|world,mut collision:Mut<WorldCollision>|{
            world.resource_scope(|world,mut items:Mut<WorldItems>|{
                world.resource_scope(|world,mut effects:Mut<WorldEffects>|{
                        world.resource_scope(|_world,mut sounds:Mut<SoundCueQueue>|{
                            collision.with_record_gate(record,|gate|scene::dispatch_rows(code,objects.ordered_rows_mut(),slot,
                                scene::ContactRecord{gate},point,striker,
                                scene::SceneContactServices{exe:&exe,camera,items:&mut items,
                                    effects:&mut effects,combat:&mut *combat,sounds:&mut sounds}))?
                        })
                })
            })
        })
    })
}





