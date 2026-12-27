//! Native player mutations for Vulkan's 00402fc0 contact. The controller owns
//! contact geometry, 0041c930 preparation, sound, flags and post-scan planning.
use crate::{
    damage::{DamageRules, FighterStats},
    game::player_grapple::PlayerGrapple,
    game::{Fighter, PlayerStride},
    hit_reaction::{HitReaction, ReactionClip},
    player_heading::PlayerHeading,
};

pub(crate) struct ContactBoss<'a> {
    pub contacts:&'a mut crate::actor_contact_history::ActorContactHistory,
    pub slot: u8,
    pub stats: FighterStats,
    pub position: [i32; 3],
    pub pose: &'a crate::character_pose::SimulationPose,
    pub heading: &'a mut u16,
    pub height: i32,
    pub height_offset: i32,
    pub runtime: &'a mut crate::vulkan_runtime::VulkanRuntime,
    pub planning: &'a mut crate::vulkan_planning::VulkanPlanningState,
    pub playback: &'a mut crate::source_action_playback::SourceActionPlayback,
    pub equipment: &'a crate::game::world_items::EnemyEquipment,
}
pub(crate) struct ContactPlayer<'a> {
    pub contacts:&'a mut crate::actor_contact_history::ActorContactHistory,
    pub slot: u8,
    pub character: crate::content::CharacterId,
    pub position: [i32; 3],
    pub pose: &'a crate::character_pose::SimulationPose,
    pub present: bool,
    pub action: i32,
    pub contact: &'a mut crate::vulkan_runtime::ElectricalContactState,
    pub fighter: &'a mut Fighter,
    pub stride: &'a mut PlayerStride,
    pub heading: &'a mut PlayerHeading,
}
pub(crate) struct ContactServices<'a> {
    pub grapple:&'a mut PlayerGrapple,
    pub frame_geometry:Option<&'a crate::game::cached_actor_geometry::ActorFrameGeometry>,
    pub art: &'a crate::character_visual::CharacterAssets,
    pub executable: &'a [u8],
    pub rules: &'a DamageRules,
    ///Developer invulnerability suppresses HP/accumulator/credit writes,
    ///while source contact reaction, heading and visual effects still run.
    pub god_mode: bool,
    pub camera: crate::camera_heading::CameraPose,
    pub items: &'a crate::game::world_items::WorldItems,
    pub effects: &'a mut crate::game::world_effects::WorldEffects,
    pub combat: &'a mut crate::enemy_combat::CombatDirector,
    pub sounds: &'a mut crate::game_audio::SoundCueQueue,
}
/// Native contact scan with original ordering. Player views must be supplied
/// in ascending source-slot order, including absent slots. This owns no
/// alternate simulation: mutations use the ordinary fighter/pose/pool/RNG.
pub(crate) fn resolve_contacts(
    boss: ContactBoss<'_>,
    players: &mut [ContactPlayer<'_>],
    services: ContactServices<'_>,
    tick: u64,
) -> Result<(), String> {
    use crate::{content::CharacterId, world_collision::FixedPoint};
    use fighting_force_pc_core::{
        pc_collision_math::enemy_angle_and_distance,
        pc_vulkan_contact::{self, ContactGeometry, ContactRequest},
    };
    let now = i32::try_from(tick).map_err(|_| "Vulkan tick outside source clock")?;
    now.checked_add(80).ok_or("Vulkan contact clock overflow")?;
    for (index, player) in players.iter().enumerate() {
        if usize::from(player.slot) != index || index >= 2 {
            return Err("Vulkan contact players must retain source slot order".into());
        }
        i16::try_from(player.fighter.health).map_err(|_| "player health outside source short")?;
    }
    let positions: Vec<_> = players.iter().map(|p| p.position).collect();
    let mut source = pc_vulkan_contact::BossContactState {
        action: boss.playback.action(),
        height: boss.height,
        height_offset: boss.height_offset,
        next_attack_tick: boss.planning.next_attack_at,
        flags: boss.runtime.flags,
    };
    let mut states: Vec<_> = players
        .iter()
        .map(|p| pc_vulkan_contact::PlayerContactState {
            present: p.present,
            health: p.fighter.health as i16,
            action: p.action,
            heading: p.heading.index as i16,
            flags: p.contact.flags,
            contact_effect_until: p.contact.until_tick,
        })
        .collect();
    let mut geometries = Vec::with_capacity(players.len());
    for position in &positions {
        let result = enemy_angle_and_distance(
            services.executable,
            boss.position[0] >> 16,
            boss.position[2] >> 16,
            position[0] >> 16,
            position[2] >> 16,
        )?;
        geometries.push(ContactGeometry {
            distance: result.approximate_distance,
            bearing: result.angle_u16 as i16,
        });
    }
    let boss_mode_flags = source.flags;
    let mut finish = false;
    let result = pc_vulkan_contact::try_update(
        &mut source,
        &mut states,
        now,
        |slot| Ok::<_, String>(geometries[slot]),
        |request| {
            match request {
                ContactRequest::Prepare { player } => {
                    let victim = &mut players[player];
                    let mut masks = [boss.runtime.joint_mask, victim.contact.joint_mask];
                    services.effects.vulkan_contact_effect(
                        services.executable,
                        [boss_mode_flags, victim.contact.flags],
                        &mut masks,
                        services.combat,
                        |owner, joint| {
                            let joint = u8::try_from(joint).map_err(|_| "invalid Vulkan joint")?;
                            let (id, pose, position, heading) = if owner == 0 {
                                (CharacterId::Vulkan, boss.pose, boss.position, *boss.heading)
                            } else {
                                (
                                    victim.character,
                                    victim.pose,
                                    victim.position,
                                    victim.heading.index,
                                )
                            };
                            if let Some(cache)=services.frame_geometry{return cache.bound_view(crate::game::ActorSlot(if owner==0{boss.slot}else{victim.slot}))?.joint(services.art,joint,services.camera)}
                            services.art.simulation_joint_point_fixed(
                                id,
                                pose,
                                joint,
                                position,
                                heading,
                                services.camera,
                            )
                        },
                    )?;
                    boss.runtime.joint_mask = masks[0];
                    victim.contact.joint_mask = masks[1];
                }
                ContactRequest::SelectReaction { player, action } => {
                    if action != 0xfb {
                        return Err("unsupported Vulkan reaction".into());
                    }
                    let victim = &mut players[player];
                    if !crate::game::vulkan_outgoing::player_selection_accepted(victim.action,victim.stride,services.art)?{return Ok(());}
                    victim.fighter.attack = None;
                    victim.stride.moving = false;
                    victim.stride.turn_frame = None;
                    victim.contacts.clear();
                    victim.stride.reaction = Some(HitReaction {
                        clip: ReactionClip::ShotDead,
                        owner_slot: Some(boss.slot),
                        frame: 1,
                        entered_tick: tick,
                    });
                }
                ContactRequest::Damage { player, amount } => {
                    let victim = &mut players[player];
                    let (_, desired) = victim.heading.contact_state();
                    victim
                        .heading
                        .apply_contact((geometries[player].bearing >> 5) ^ 0x400, desired);
                    let damage = services.rules.enemy_strength(
                        amount,
                        boss.slot,
                        victim.slot,
                        boss.stats,
                        victim.fighter.stats,
                        victim.fighter.health,
                        victim.fighter.hit_total,
                    )?;
                    if !services.god_mode {
                        victim.fighter.health = i32::from(damage.health);
                        victim.fighter.hit_total = damage.hit_total;
                        victim.fighter.last_damage_from = Some(boss.slot);
                    }
                    services.grapple.damage_holder_link(crate::game::ActorSlot(victim.slot));
                }
                ContactRequest::Sound { id, volume, pitch } => {
                    services.sounds.push(id, volume, pitch);
                }
                ContactRequest::FinishAttack => finish = true,
            }
            Ok(())
        },
    );
    boss.runtime.flags = source.flags;
    boss.planning.next_attack_at = source.next_attack_tick;
    for (player, state) in players.iter_mut().zip(states) {
        player.contact.flags = state.flags;
        player.contact.until_tick = state.contact_effect_until;
    }
    result?;
    if finish {
        let target_slot = match boss.planning.target {
            Some(crate::game::enemy_targeting::EnemyTarget::Player(slot)) => usize::from(slot),
            _ => return Err("Vulkan post-contact target is not a player".into()),
        };
        let target = positions
            .get(target_slot)
            .ok_or("Vulkan contact target outside roster")?;
        crate::vulkan_planning::finish_successful_contact(
            services.art,
            services.executable,
            services.items,
            boss.equipment,
            boss.planning,
            boss.playback,
            boss.runtime,
            boss.contacts,
            boss.heading,
            FixedPoint {
                x: boss.position[0],
                z: boss.position[2],
            },
            FixedPoint {
                x: target[0],
                z: target[2],
            },
            now,
        )?;
    }
    Ok(())
}

/// Sampled source pose for either player or boss electrical effects.
pub(crate) struct ElectricalActorView<'a> {
    pub geometry:Option<crate::game::cached_actor_geometry::GeometryView<'a>>,
    pub character: crate::content::CharacterId,
    pub pose: &'a crate::character_pose::SimulationPose,
    pub position: [i32; 3],
    pub heading: u16,
    pub camera: crate::camera_heading::CameraPose,
}
///0044e970's contact-effect boundary. Caller supplies its verified source
/// clock; this helper does not infer a clock offset from native render frames.
pub(crate) fn advance_player_effect(
    state: &mut crate::vulkan_runtime::ElectricalContactState,
    tick: i32,
    art: &crate::character_visual::CharacterAssets,
    executable: &[u8],
    effects: &mut crate::game::world_effects::WorldEffects,
    combat: &mut crate::enemy_combat::CombatDirector,
    actor: ElectricalActorView<'_>,
) -> Result<bool, String> {
    state.advance(tick, |flags, mask| {
        effects.electrical_contact_effect(executable, flags, mask, combat, |joint| {
            let joint=u8::try_from(joint).map_err(|_|"invalid electrical joint")?;
            if let Some(view)=actor.geometry{return view.joint(art,joint,actor.camera)}
            art.simulation_joint_point_fixed(
                actor.character,
                actor.pose,
                joint,
                actor.position,
                actor.heading,
                actor.camera,
            )
        })?;
        Ok(())
    })
}
