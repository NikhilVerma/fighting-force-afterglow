//! Native00434040 weapon chooser and0042aa50 authored melee progression.
//! Sparse animation bindings remain source actions; no EnemyMotion fallback.
use crate::actor_contact_history::ActorContactHistory;
use crate::{
    character_visual::CharacterAssets,
    content::CharacterId,
    enemy_combat::CombatDirector,
    game::{
        enemy_targeting::{EnemyTarget, EnemyTargetCatalog},
        player_grapple::ActorPairLinks,
        world_items::{EnemyEquipment, ItemLocation, WorldItems},
    },
    game_audio::SoundCueQueue,
    source_action_playback::SourceActionPlayback,
    stage_catalog::StageId,
    vulkan_planning::{self, VulkanPlanningState},
    vulkan_runtime::VulkanRuntime,
    world_collision::FixedPoint,
};
use bevy::prelude::{Component, Resource};
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository,
    pc_enemy_target::turn_toward_target,
    pc_enemy_weapon::{self, HandWeapon, WeaponAction},
    pc_item_projectile::Projectile,
    pc_melee_sequence::{self, MeleeSequence, MeleeSequences, UnarmedSequenceInput},
    pc_missile_spawn,
    pc_object_interactions::WORLD_ITEM_SLOTS,
    pc_player_animation_choice::choose_movement_slot,
    pc_rng_stream::{DrawSource, RandomWordSource},
    pc_spawn_item,
};

/// Immutable source MVS action/timer words. Loaded once with stage content;
/// mutable cursor/timing belongs to the actor, RNG to CombatDirector.
#[derive(Resource)]
pub(crate) struct CloseAttackTables(MeleeSequences);
impl CloseAttackTables {
    pub(crate) fn profile(&self,index:usize)->Result<&MeleeSequence,String>{
        self.0.profiles.get(index).ok_or_else(||"melee profile outside loaded MVS".into())
    }
    pub(crate) fn from_stage(
        repo: &AssetRepository,
        stage: &StageId,
        exe: &[u8],
    ) -> Result<Self, String> {
        let (mvs, _) = repo.read_wad(&stage.level_mvs())?;
        Ok(Self(MeleeSequences::from_mvs(exe, &mvs)?))
    }
}
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CloseAttackState {
    /// Cursor in authored action/timer words, not an animation frame.
    pub sequence_cursor: i32,
    ///0044e320 writes the previous normalized action at actor+40.
    pub previous_action: i16,
}
pub(crate) struct CloseTarget {
    pub slot: u8,
    pub position: FixedPoint,
    pub action: i32,
    pub links: ActorPairLinks,
}
pub(crate) struct CloseAttackInput {
    pub actor_slot: u8,
    pub position: FixedPoint,
    pub tick: i32,
    pub target: CloseTarget,
    ///00438fb0 reads the already-rendered pre-input joint3 pose. Do not
    /// rebuild it using the heading changed by this callback's target turn.
    pub cached_joint3: Option<[i32; 3]>,
    /// Global front-target lock used by0040e0d0, not the boss's AI target.
    pub rocket_lock: Option<i16>,
    pub rocket_target_position: Option<[i32;2]>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RayResult {
    pub hit: bool,
    pub projectile: Projectile,
}
/// Both services are synchronous and mandatory; no default reports success.
/// The ray service must resolve collision/damage/effects before returning.
/// The grab service must install the source actor pair before returning true.
pub(crate) trait CloseAttackHost {
    fn left_ray(
        &mut self,
        projectile: Projectile,
        items: &mut WorldItems,
    ) -> Result<RayResult, String>;
    fn try_grab(&mut self, holder: u8, victim: u8) -> Result<bool, String>;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CloseAttackAction {
    Melee {
        requested_slot: Option<i32>,
        random_words: usize,
    },
    PistolWindup,
    Rocket {
        missile_slot: Option<usize>,
    },
    LeftRay(RayResult),
    ///Same-stack native continuation: caller must trace/apply this call and
    ///then write cooldown before returning from its controller callback.
    LeftRayCall { projectile: Projectile, cooldown_until: i32 },
    Exhausted,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CloseAttackResult {
    pub action: CloseAttackAction,
    pub selected: bool,
}
struct StageWords<'a> {
    combat: &'a mut CombatDirector,
    has_choice: bool,
}
impl RandomWordSource for StageWords<'_> {
    fn draw(&mut self, source: DrawSource) -> Result<u32, String> {
        if source == DrawSource::MeleeFollowupChoice && !self.has_choice {
            return Err("MVS has no equipment-compatible choice; source would loop forever".into());
        }
        Ok(self.combat.shared_random_word())
    }
}
fn held(items: &WorldItems, slot: Option<usize>) -> Result<Option<HandWeapon>, String> {
    let Some(slot) = slot else { return Ok(None) };
    let item = items
        .slots
        .get(slot)
        .ok_or("close attack held alias outside pool")?;
    if item.model_id == -1 {
        return Err("close attack held alias points at free item".into());
    }
    Ok(Some(HandWeapon {
        model: item.model_id,
        uses: item.use_count,
    }))
}
fn usable(sequence: &MeleeSequence, item_mask: Option<u32>, choice: u32) -> bool {
    let compatible = if choice & 0x80000000 != 0 {
        item_mask.is_some_and(|mask| mask & ((choice >> 16) & 0x3fff) != 0)
    } else {
        item_mask.is_none()
    };
    compatible && sequence.actions.get((choice & 0xffff) as usize).is_some()
}
/// Consumes one pending request, even if a later service fails, so an error
/// cannot silently replay ammo expenditure/launches on following updates.
pub(crate) fn consume_pending(
    art: &CharacterAssets,
    exe: &[u8],
    tables: &CloseAttackTables,
    catalog: &EnemyTargetCatalog,
    input: CloseAttackInput,
    state: &mut CloseAttackState,
    planning: &mut VulkanPlanningState,
    playback: &mut SourceActionPlayback,
    runtime: &mut VulkanRuntime,
    contacts: &mut ActorContactHistory,
    heading: &mut u16,
    equipment: &EnemyEquipment,
    items: &mut WorldItems,
    combat: &mut CombatDirector,
    sounds: &mut SoundCueQueue,
    host: &mut impl CloseAttackHost,
) -> Result<Option<CloseAttackResult>, String> {
    if !planning.close_attack_pending {
        return Ok(None);
    }
    planning.close_attack_pending = false;
    resolve(
        art, exe, tables, catalog, input, state, planning, playback, runtime, contacts, heading, equipment,
        items, combat, sounds, host,
    )
    .map(Some)
}
pub(crate) fn resolve(
    art: &CharacterAssets,
    exe: &[u8],
    tables: &CloseAttackTables,
    catalog: &EnemyTargetCatalog,
    input: CloseAttackInput,
    state: &mut CloseAttackState,
    planning: &mut VulkanPlanningState,
    playback: &mut SourceActionPlayback,
    runtime: &mut VulkanRuntime,
    contacts: &mut ActorContactHistory,
    heading: &mut u16,
    equipment: &EnemyEquipment,
    items: &mut WorldItems,
    combat: &mut CombatDirector,
    sounds: &mut SoundCueQueue,
    host: &mut impl CloseAttackHost,
) -> Result<CloseAttackResult, String> {
    resolve_inner(art,exe,tables,catalog,input,state,planning,playback,runtime,contacts,heading,
        equipment,items,combat,sounds,host,false)
}

pub(crate) fn consume_pending_native(
    art: &CharacterAssets,
    exe: &[u8],
    tables: &CloseAttackTables,
    catalog: &EnemyTargetCatalog,
    input: CloseAttackInput,
    state: &mut CloseAttackState,
    planning: &mut VulkanPlanningState,
    playback: &mut SourceActionPlayback,
    runtime: &mut VulkanRuntime,
    contacts: &mut ActorContactHistory,
    heading: &mut u16,
    equipment: &EnemyEquipment,
    items: &mut WorldItems,
    combat: &mut CombatDirector,
    sounds: &mut SoundCueQueue,
    host: &mut impl CloseAttackHost,
) -> Result<Option<CloseAttackResult>, String> {
    if !planning.close_attack_pending {return Ok(None)}
    planning.close_attack_pending=false;
    resolve_inner(art,exe,tables,catalog,input,state,planning,playback,runtime,contacts,heading,
        equipment,items,combat,sounds,host,true).map(Some)
}

fn resolve_inner(
    art: &CharacterAssets,
    exe: &[u8],
    tables: &CloseAttackTables,
    catalog: &EnemyTargetCatalog,
    input: CloseAttackInput,
    state: &mut CloseAttackState,
    planning: &mut VulkanPlanningState,
    playback: &mut SourceActionPlayback,
    runtime: &mut VulkanRuntime,
    contacts: &mut ActorContactHistory,
    heading: &mut u16,
    equipment: &EnemyEquipment,
    items: &mut WorldItems,
    combat: &mut CombatDirector,
    sounds: &mut SoundCueQueue,
    host: &mut impl CloseAttackHost,
    native_continuation: bool,
) -> Result<CloseAttackResult, String> {
    if planning.target != Some(EnemyTarget::Player(input.target.slot)) {
        return Err("close attack requires its retained actor target".into());
    }
    let turned = turn_toward_target(
        exe,
        input.position.x,
        input.position.z,
        *heading as i16,
        input.target.position.x,
        input.target.position.z,
    )?;
    *heading = turned.heading_index as u16;
    let right = held(items, equipment.right)?;
    let left = held(items, equipment.left)?;
    let weapon = pc_enemy_weapon::choose(
        input.tick,
        planning.next_attack_at,
        turned.angular_error,
        right,
        left,
    );
    let request = |slot,
                   planning: &mut VulkanPlanningState,
                   playback: &mut SourceActionPlayback,
                   runtime: &mut VulkanRuntime,
    contacts: &mut ActorContactHistory,
                   items: &WorldItems| {
        vulkan_planning::request_action(
            art, items, equipment, planning, playback, runtime, contacts, input.tick, slot,
        )
    };
    match weapon.action {
        WeaponAction::PistolWindup | WeaponAction::RocketLaunch => {
            let slot = equipment
                .right
                .ok_or("selected weapon has no right alias")?;
            items.slots[slot].use_count =
                weapon.right.ok_or("selected right weapon vanished")?.uses;
            let selected = request(
                if weapon.action == WeaponAction::PistolWindup {
                    0x10e
                } else {
                    0xc3
                },
                planning,
                playback,
                runtime,
                contacts,
                items,
            )?;
            if weapon.action == WeaponAction::PistolWindup {
                planning.next_attack_at = weapon.cooldown_until;
                return Ok(CloseAttackResult {
                    action: CloseAttackAction::PistolWindup,
                    selected,
                });
            }
            let free = items.slots.len() < WORLD_ITEM_SLOTS
                || items
                    .slots
                    .iter()
                    .any(|item| item.location == ItemLocation::Removed);
            let missile_slot = if free {
                let point = input
                    .cached_joint3
                    .ok_or("rocket launch missing pre-input joint3")?;
                let spawn = pc_missile_spawn::launch(
                    right.unwrap().model,
                    point,
                    *heading as i16,
                    i16::from(input.actor_slot),
                    input.rocket_lock.is_some(),
                    input.rocket_lock.unwrap_or(-1),
                );
                let slot = items.spawn_missile_targeted(spawn,input.rocket_target_position)?;
                if slot.is_some() {
                    sounds.push(0x15, 255, 0x1800);
                }
                slot
            } else {
                None
            };
            planning.next_attack_at = weapon.cooldown_until;
            return Ok(CloseAttackResult {
                action: CloseAttackAction::Rocket { missile_slot },
                selected,
            });
        }
        WeaponAction::LeftHandLaunch => {
            let slot = equipment
                .left
                .ok_or("selected heavy gun has no left alias")?;
            items.slots[slot].use_count = weapon.left.ok_or("selected left weapon vanished")?.uses;
            let (previous, selected_slot) = choose_movement_slot(
                playback.action(),
                0xc1,
                left.map(|v| v.model),
                right.map(|v| v.model),
                art.bound_action_clip(CharacterId::Vulkan, 0x47).is_some(),
            );
            state.previous_action = previous;
            let selected = if let Some(slot) = selected_slot {
                runtime.select_action(
                    art,
                    playback,
                    contacts,
                    u16::try_from(slot).map_err(|_| "invalid left-gun action")?,
                )?
            } else {
                false
            };
            sounds.push(0x13, 0xa0, 0x1c00);
            let hand = input
                .cached_joint3
                .ok_or("left ray missing pre-input joint3")?;
            let model = right
                .or(left)
                .ok_or("left ray has no held source model")?
                .model;
            let projectile = Projectile {
                model,
                x: input.position.x,
                y: hand[1],
                z: input.position.z,
                heading: heading.wrapping_shl(5),
                owner: i16::from(input.actor_slot),
            };
            if native_continuation {
                return Ok(CloseAttackResult {action:CloseAttackAction::LeftRayCall {
                    projectile,cooldown_until:weapon.cooldown_until},selected});
            }
            let result = host.left_ray(projectile, items)?;
            planning.next_attack_at = weapon.cooldown_until;
            return Ok(CloseAttackResult {
                action: CloseAttackAction::LeftRay(result),
                selected,
            });
        }
        WeaponAction::Exhausted => {
            planning.next_attack_at = weapon.cooldown_until;
            let selected = request(0x9f, planning, playback, runtime, contacts, items)?;
            return Ok(CloseAttackResult {
                action: CloseAttackAction::Exhausted,
                selected,
            });
        }
        WeaponAction::Melee => {
            planning.next_attack_at = weapon.cooldown_until;
        }
    }
    let eligible = !input.target.links.is_linked()
        && pc_melee_sequence::target_action_allows_melee(input.target.action);
    if input.tick < planning.next_attack_at || !eligible {
        let requested_slot = (playback.action() != planning.default_action || playback.finished())
            .then_some(planning.default_action);
        let selected = if let Some(slot) = requested_slot {
            request(slot, planning, playback, runtime, contacts, items)?
        } else {
            false
        };
        return Ok(CloseAttackResult {
            action: CloseAttackAction::Melee {
                requested_slot,
                random_words: 0,
            },
            selected,
        });
    }
    let profile_index = catalog.melee_profile_index(exe, 50, planning.selector)?;
    let sequence = tables
        .0
        .profiles
        .get(profile_index)
        .ok_or("close melee profile outside loaded MVS")?;
    let item_mask = right
        .or(left)
        .map(|hand| {
            u16::try_from(hand.model)
                .map_err(|_| "held model outside source class table")
                .and_then(|model| {
                    pc_spawn_item::item_permission_mask(exe, model)
                        .map_err(|_| "held class mask unavailable")
                })
        })
        .transpose()?;
    let has_choice = sequence
        .choices
        .iter()
        .any(|&choice| usable(sequence, item_mask, choice));
    let only_grabs = has_choice
        && sequence
            .choices
            .iter()
            .filter(|&&choice| usable(sequence, item_mask, choice))
            .all(|choice| sequence.actions[(choice & 0xffff) as usize] == 0xa6);
    let decision = pc_melee_sequence::advance_with_grab_adapter(
        sequence,
        UnarmedSequenceInput {
            current_slot: playback.action(),
            current_frame: if playback.finished() { -1 } else { 0 },
            idle_slot: planning.default_action,
            timer: planning.next_attack_at,
            cursor: state.sequence_cursor,
            tick: input.tick,
            target_eligible: true,
        },
        &mut StageWords { combat, has_choice },
        item_mask,
        || {
            let accepted = host.try_grab(input.actor_slot, input.target.slot)?;
            if !accepted && only_grabs {
                return Err(
                    "only compatible melee choice is a rejected grab; source would loop".into(),
                );
            }
            Ok(accepted)
        },
    )?;
    state.sequence_cursor = decision.cursor.wrapping_sub(1);
    let selected = if let Some(slot) = decision.requested_slot {
        request(slot, planning, playback, runtime, contacts, items)?
    } else {
        false
    };
    planning.next_attack_at = decision.timer;
    state.sequence_cursor = decision.cursor;
    Ok(CloseAttackResult {
        action: CloseAttackAction::Melee {
            requested_slot: decision.requested_slot,
            random_words: decision.random_consumed,
        },
        selected,
    })
}


