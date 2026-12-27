//! One player's held-weapon selectors and immediate object/NPC continuation.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct HeldMeleeIdentity { entity: Entity, actor: ActorSlot, owner: PlayerSlot, character: CharacterId }
impl HeldMeleeIdentity {
    pub(crate) fn new(entity: Entity, actor: ActorSlot, character: CharacterId) -> Result<Self, &'static str> {
        let owner = PlayerSlot::new(actor.0)?;
        Ok(Self {entity, actor, owner, character})
    }
    pub(crate) fn owner(self) -> PlayerSlot { self.owner }
}
pub(crate) struct HeldMeleeActor<'a> {
    pub fighter: &'a mut Fighter,
    pub body: &'a Body,
    pub equipment: &'a mut PlayerEquipment,
    pub visual: &'a SimulationPose,
    pub contacts: &'a mut ActorContactHistory,
    pub heading: &'a PlayerHeading,
    pub prior: &'a PlayerPoseBeforeUpdate,
}

type HeldEnemies<'w, 's> = Query<'w, 's,
        (
            Entity,
            &'static mut Fighter,
            &'static Body,
            &'static mut EnemyBrain,
            &'static ActorSlot,
            Option<&'static mut EnemyReaction>,
            Option<&'static super::super::EnemyStartupAction>,
            &'static mut super::super::npc_action_state::PendingNpcReaction,
            &'static CharacterId,
            &'static mut ActorContactHistory,
            &'static mut crate::actor_elevation::ActorElevation,
            &'static mut super::super::world_items::EnemyEquipment,
            Option<&'static SimulationPose>,
            Option<&'static mut crate::enemy_life::EnemyDeath>,
            Option<&'static super::super::MountedRider>,
        ),
        (With<Enemy>, Without<Player>),
    >;

pub(crate) struct HeldMeleeServices<'a, 'sw, 'ss, 'ew, 'es, 'pw, 'ps> {
    pub selection: &'a mut HeldNpcSelections<'sw, 'ss>,
    pub run: &'a mut StageRun,
    pub lives: &'a mut crate::game::PlayerLives,
    pub player_pairs: &'a mut crate::game::PlayerGrapple,
    pub enemy_pairs: &'a mut crate::game::enemy_grab::EnemyGrab,
    pub stage: &'a StageBlueprint,
    pub sequence_objects: Option<&'a mut crate::scripted_object_runtime::SequenceObjects>,
    pub collision: &'a mut WorldCollision,
    pub motion: &'a MotionProfile,
    pub damage: &'a DamageRules,
    pub characters: &'a CharacterAssets,
    pub frame_geometry: Option<&'a ActorFrameGeometry>,
    pub camera: &'a CameraHeading,
    pub combat: &'a mut CombatDirector,
    pub effects: &'a mut WorldEffects,
    pub items: &'a mut WorldItems,
    pub sounds: &'a mut SoundCueQueue,
    pub target: &'a mut crate::game::TargetSelection,
    pub enemies: &'a mut HeldEnemies<'ew, 'es>,
    pub props: &'a mut Query<'pw, 'ps, &'static mut Prop>,
}

pub(crate) fn contact_for_actor(
    identity: HeldMeleeIdentity,
    actor: HeldMeleeActor<'_>,
    services: HeldMeleeServices<'_, '_, '_, '_, '_, '_, '_>,
) {
    contact_for_actor_events(identity,None,actor,services);
}
pub(crate) fn contact_for_actor_events(
    identity: HeldMeleeIdentity,
    retained_events: Option<u16>,
    actor: HeldMeleeActor<'_>,
    services: HeldMeleeServices<'_, '_, '_, '_, '_, '_, '_>,
) {
    let HeldMeleeActor {fighter: mut player_fighter, body: player_body,
        mut equipment, visual, mut contacts, heading: player_heading, prior: pose} = actor;
    let HeldMeleeServices {mut selection, mut run, mut lives, mut player_pairs,
        mut enemy_pairs, stage, mut sequence_objects, mut collision, motion,
        damage, characters, frame_geometry, camera, mut combat, mut effects,
        mut items, mut sounds, target: target_hud, mut enemies, mut props} = services;
    let player_entity = identity.entity;
    let player_slot = &identity.actor;
    let player_character = &identity.character;
    let Some(mut action) = equipment.held_action else {
        return;
    };
    if !is_bat_contact_event(retained_events.unwrap_or_else(||motion.player_event(action.clip, action.frame))) {
        return;
    }
    if !matches!(action.clip, "BAT1" | "BAT2" | "BAT3" | "KNIFE2" | "KNIFE3") {
        return;
    }
    let Some(item_slot) = equipment.right else {
        return;
    };
    let Some(item) = items.slots.get(item_slot) else {
        return;
    };
    let item_model = item.model_id;
    if !(0x1dc..0x20a).contains(&item_model) {
        return;
    }
    let executable=collision.executable_handle();
    let stage_index=stage.stage_id.campaign_index().expect("held callback stage must be numbered") as i32;
    let mut ordered = enemies
        .iter()
        .map(|(entity, _, _, _, slot, ..)| (slot.0, entity))
        .collect::<Vec<_>>();
    ordered.sort_by_key(|(slot, _)| *slot);
    for selector in 0..=1 {
        let Ok(point) = pre_input_geometry(frame_geometry.as_deref(), player_entity, *player_slot, *player_character, Some(visual), pose)
            .and_then(|geometry| geometry.held(&characters, item_model, selector, camera.pose())) else {
            return;
        };
        let xy = [point[0] >> 16, point[2] >> 16];
        let selected={
            let rows=sequence_objects.as_deref_mut().map(|objects|&*objects.ordered_rows_mut()).unwrap_or(&[]);
            super::super::canonical_scene_melee::scan(point,&mut contacts,&collision,&run,rows,props.iter())
        };
        let selected=match selected{Ok(hit)=>hit,Err(error)=>{error!("held391C0 selector: {error}");return}};
        if let Some(hit)=selected {
            if let Some(side)=hit.oriented_side{run.last_object_contact_side=side;}
            let code=match i8::try_from(hit.collision_code){Ok(code)=>code,Err(_)=>{error!("held callback code exceeds source byte");return}};
            let target=collision.callback_target(hit.record_index).expect("selected held record has source target");
            let response:Result<i32,String>=(||{
                if matches!(code,0|2|3){return Ok(0)}
                if let crate::world_collision::CollisionCallbackTarget::AppendedObject{order}=target {
                    if let Some(mut prop)=props.iter_mut().find(|prop|prop.collision_order==order) {
                        let special=if prop.model_id==0x30d {
                            sequence_objects.as_deref().ok_or("held truck target requires actual initialized scene identity")?
                                .is_retained_truck(prop.source_mpd_offset)
                        }else{sequence_objects.as_deref().is_some_and(|objects|objects.is_retained_truck(prop.source_mpd_offset))};
                        let fixture=stage.props.iter().find(|source|source.collision_order==order)
                            .and_then(|source|source.fixture.as_ref());
                        if code==9&&prop.model_id==0x310{
                            let slot=collision.linked_scene_slot(hit.record_index).ok_or("held310 selected collider lacks actual scene identity")?;
                            let following=sequence_objects.as_deref_mut().ok_or("held310 requires actual ordered scene owner")?
                                .model310_following_model(slot,prop.source_mpd_offset)?;
                            return super::super::native_map_contact::dispatch_model310_contact(&mut prop,
                                Some(super::super::native_map_contact::MapStriker{bonus:&mut player_fighter.bonus_tokens,heading:player_heading.index as i16}),
                                [point[0],point[1],point[2],1],following,super::super::native_map_contact::MapContactServices{
                                    collision:&mut collision,run:&mut run,items:&mut items,effects:&mut effects,
                                    combat:&mut combat,sounds:&mut sounds,exe:&executable,camera:camera.current,
                                    heading:player_heading.index,stage_index,sequence:true,special,fixture,scene_rows:None});
                        }
                        return super::super::native_map_contact::dispatch_contact_with_actor(code,
                            super::super::native_map_contact::RecordBinding::PhysicalProp,&mut prop,
                            super::super::native_map_contact::MapStriker{bonus:&mut player_fighter.bonus_tokens,heading:player_heading.index as i16},
                            [point[0],point[1],point[2],1],super::super::native_map_contact::MapContactServices{
                                collision:&mut collision,run:&mut run,items:&mut items,effects:&mut effects,
                                combat:&mut combat,sounds:&mut sounds,exe:&executable,camera:camera.current,
                                heading:player_heading.index,stage_index,sequence:sequence_objects.is_some(),special,fixture,
                                scene_rows:if code==22{sequence_objects.as_deref_mut().map(|rows|rows.ordered_rows_mut())}else{None}});
                    }
                }
                //A map collider is a distinct record owner even if its linked
                //scene object also has a physical Prop. Never proxy its counter.
                let slot=collision.linked_scene_slot(hit.record_index).ok_or("held scene target has no actual linked row")?;
                let objects=sequence_objects.as_deref_mut().ok_or("held scene target requires actual ordered rows")?;
                super::super::native_map_contact::dispatch_scene_rows(code,objects.ordered_rows_mut(),slot,
                    hit.record_index,&mut collision,[point[0],point[1],point[2],1],player_slot.0,
                    player_body.source_position,player_heading.index,
                    super::super::breakable_panel_response::Services{exe:&executable,camera:camera.current,
                        run:&mut run,items:&mut items,effects:&mut effects,combat:&mut combat,sounds:&mut sounds})
            })();
            let response=match response{Ok(value)=>value,Err(error)=>{error!("held callback record{} code{code}: {error}",hit.record_index);return}};
            if response!=0 {
                let(uses,released)=consume_bat_contact(&mut equipment,&mut items,item_slot,
                    pre_input_geometry(frame_geometry.as_deref(),player_entity,*player_slot,*player_character,Some(visual),pose)
                        .unwrap_or_else(|error|panic!("PC held release geometry: {error}")),&characters,&camera)
                    .unwrap_or_else(|error|panic!("PC held item release: {error}"));
                equipment.held_action=Some(action);
                info!("held callback tick={} selector={selector} record={} code{code} result{response} uses{uses} released{released}",run.ticks+1,hit.record_index);
                return;
            }
            //391C0's8000 remains set for zero-return callbacks. NPC scan is
            //still required; a later selector must not rescan map records.
        }
        for &(slot, entity) in &ordered {
            if contacts.has_hit(slot) {
                continue;
            }
            let Ok((_, mut victim, victim_body, mut brain, _,mut reaction,startup,mut pending,victim_character,mut victim_contacts,mut elevation,mut victim_equipment,victim_pose,mut death,mounted)) = enemies.get_mut(entity)
            else {
                continue;
            };
            let current_action=super::super::owned_npc_action(&selection.actions,entity)
                .expect("held contact authoritative NPC action").map(|(action,_)|action)
                .unwrap_or_else(||super::super::npc_action_state::action_slot(&brain,reaction.as_deref(),startup,Some(&pending)));
            //43A8F0 has no vitality gate: protected119 may retain a dead
            //actor's old raw action. Age guards, not health, prevent re-credit.
            if !brain.kind.uses_suit_rules()
                || !fighting_force_pc_core::pc_held_item_actor_contact::target_action_admitted(
                    brain.source_type,current_action,brain.spawn_grace_remaining,elevation.source_fixed())
            {
                continue;
            }
            let target = [
                victim_body.source_position.x >> 16,
                victim_body.source_position.z >> 16,
            ];
            let Some(radius) = actor_radius(brain.source_type) else {
                warn!("PC held contact actor type {} has no loaded radius", brain.source_type);
                continue;
            };
            let in_range = bat_actor_in_range(xy, target, radius);
            debug!("held contact tick={} clip={} frame={} selector={selector} model={item_model:#x} point={point:?} target_slot={slot} target={target:?} radius={radius} in_range={in_range}",
                run.ticks + 1, action.clip, action.frame);
            if !in_range {
                continue;
            }
            let (after_model, glass_model) = breakable_held_model(item_model)
                .map_or((item_model, None), |(after, fragment)| (after, Some(fragment)));
            let Ok(result) = damage.player_held_model(
                collision.executable(), item_model, slot,
                player_fighter.stats, victim.stats, victim.health, victim.hit_total,
            ) else {
                error!("PC held contact model {item_model:#x} damage boundary failed");
                return;
            };
            // 0043a8f0 allocates the flash, requests target and bat sounds,
            // then emits 8+32 particles before damage and reaction.
            let flash = match items.spawn_impact_flash(0x361, point, camera.current) {
                Ok(slot) => slot,
                Err(error) => {
                    error!("held actor flash: {error}");
                    return;
                }
            };
            let impact_sound=effects.held_actor_voice(brain.source_type,&mut combat);
            sounds.push(impact_sound.id as i32,impact_sound.volume as i32,impact_sound.pitch as i32);
            if victim_equipment.has_special_hand(&items){
                let view=if let Some(cache)=frame_geometry.as_deref(){cache.view(entity,ActorSlot(slot))}
                    else{GeometryView::Decoded{character:*victim_character,pose:victim_pose.expect("held special drop lacks its retained pose"),
                        origin:[victim_body.source_position.x,elevation.source_fixed(),victim_body.source_position.z],heading:brain.heading_index}};
                let right=view.joint(&characters,3,camera.pose()).expect("held victim cached right hand");
                let left=view.joint(&characters,2,camera.pose()).expect("held victim cached left hand");
                victim_equipment.release_special_hands(&mut items,right,left).expect("source432250 held victim special drop");
            }
            sounds.push(0x17,0xff,0x1800);
            let (uses, released) = consume_bat_contact(
                &mut equipment, &mut items, item_slot,
                pre_input_geometry(frame_geometry.as_deref(), player_entity, *player_slot, *player_character, Some(visual), pose)
                    .unwrap_or_else(|error| panic!("PC held release geometry: {error}")),
                &characters, &camera,
            ).unwrap_or_else(|error| panic!("PC held item release failed: {error}"));
            if glass_model.is_some() {
                items.slots[item_slot].change_model(after_model);
                equipment.right_model = equipment.right.map(|_| after_model);
            }
            if glass_model.is_some(){sounds.push(0x72,0xff,0x1900);}
            let particles=match effects.held_actor_particles(brain.source_type,point,brain.heading_index,glass_model,&mut combat){
                Ok(count)=>count,Err(error)=>{error!("held actor particles: {error}");return;}
            };
            let rear = relative_attack_bearing(
                victim_body.position,
                brain.heading_index,
                player_body.position,
            ) < 0;
            victim.health=i32::from(result.health);
            victim.last_damage_from=Some(player_slot.0);
            victim.hit_total=result.hit_total;
            if result.health>0{contacts.record_hit(slot);}
            let response=(||->Result<(),String>{
                use super::super::vulkan_outgoing::{OutgoingNpc,OutgoingServices,DedicatedNpcState};
                use super::super::native_area_contact::{self,PairOwners,BikeMounts};
                let mut dedicated=selection.actions.get_mut(entity).ok();
                let mut jet_runtime=selection.jet_runtimes.get_mut(entity).ok();
                let dedicated=match dedicated.as_mut(){
                    None=>None,
                    Some((playback,vulkan,jet,scripted))=>if let Some(playback)=scripted.as_deref_mut(){
                        Some(DedicatedNpcState::Scripted{playback})
                    }else{
                        let playback=playback.as_deref_mut().ok_or("held receiver missing authoritative playback")?;
                        if let Some(runtime)=vulkan.as_deref_mut(){Some(DedicatedNpcState::Vulkan{playback,runtime})}
                        else{Some(DedicatedNpcState::Jet{playback,
                            counters:jet.as_deref_mut().ok_or("held Jet receiver has no action owner")?,
                            runtime:jet_runtime.as_deref_mut().ok_or("held Jet receiver has no lifecycle owner")?})}
                    },
                };
                //This cell is live through the entire same-stack victim/owner/
                //mounted tail. Structural publication waits only for Bevy's barrier.
                let mut pending_death=None;
                let mut npc=OutgoingNpc{entity,slot:ActorSlot(slot),body:victim_body,
                    fighter:&mut victim,brain:&mut brain,character:*victim_character,
                    equipment:&mut victim_equipment,pose:victim_pose,reaction:reaction.as_deref_mut(),startup,
                    pending_reaction:Some(&mut pending),dedicated,death:death.as_deref_mut(),
                    hit_feedback:None,pending_death:Some(&mut pending_death),mounted,
                    contacts:&mut victim_contacts,elevation:&mut elevation};
                let mut services=OutgoingServices{grapple:None,frame_geometry:frame_geometry.as_deref(),art:&characters,
                    exe:collision.executable(),rules:&damage,camera:camera.pose(),items:&mut items,
                    effects:&mut effects,combat:&mut combat,sounds:&mut sounds,god_mode:false};
                let mut pairs=PairOwners{player:&mut player_pairs,enemy:&mut enemy_pairs};
                let tick=run.ticks+1;
                held_contact_response::victim(&mut npc,player_entity,rear,&mut services,&mut run,&mut lives,tick,&mut pairs)?;
                //43A8F0 owner accounting is after the full victim branch, but
                //before the inline43A6A0 mounted override. Player77 is owned
                //by PlayerLives; an already-entered death must not replay it.
                if player_fighter.health>0||lives.get(identity.owner).source_death_age()==0{
                    let hands=if player_fighter.health<1&&(equipment.right.is_some()||equipment.left.is_some()){
                        let cache=pre_input_geometry(frame_geometry.as_deref(),player_entity,*player_slot,*player_character,Some(visual),pose)?;
                        Some([cache.joint(&characters,3,camera.pose())?,cache.joint(&characters,2,camera.pose())?])
                    }else{None};
                    native_area_contact::account_player_owner_parts(player_character.player_source_kind().ok_or("held owner identity absent")?,
                        &mut player_fighter,&mut equipment,hands,ActorSlot(slot),&mut services,target_hud)?;
                }else{player_fighter.health=0;target_hud.show(ActorSlot(slot));}
                let mut mounts=BikeMounts{bikes:&mut selection.bikes};
                native_area_contact::dismount_npc_after_contact(&mut npc,player_entity,run.ticks+1,&characters,&mut mounts)?;
                drop(npc);
                if let Some(death)=pending_death{selection.commands.entity(entity).insert(death);}
                pending.flush(&mut selection.commands,entity);
                Ok(())
            })();
            if let Err(error)=response{error!("held receiver continuation: {error}");return;}
            equipment.held_action = Some(action);
            //44E970 consumes43A8F0 result3 AFTER the victim selection;
            //result1/2 map callbacks never enter this caller sound branch.
            let word=combat.shared_random_word();
            sounds.push((word as i32)%3+0x22,0xff,0x1800);
            info!(
                "{} model {item_model:#x} hit suit slot {slot} at tick {}: hp={}, uses={}, flash={flash:?}, particles={particles}",
                action.clip,
                run.ticks + 1, result.health, uses
            );
            if released {
                info!("held action {} released exhausted item slot {item_slot} at tick {}", action.clip, run.ticks + 1);
            }
            return;
        }
    }
}
