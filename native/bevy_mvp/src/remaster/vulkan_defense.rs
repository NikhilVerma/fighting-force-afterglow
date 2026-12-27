//! Dedicated-controller bridge to shared00435270 guard/counter decisions.
use crate::actor_contact_history::ActorContactHistory;
use crate::{
    camera_heading::CameraPose,
    character_pose::SimulationPose,
    character_visual::CharacterAssets,
    content::CharacterId,
    enemy_combat::CombatDirector,
    game::{
        enemy_targeting::EnemyTarget,
        world_items::{EnemyEquipment, WorldItems},
    },
    source_action_playback::SourceActionPlayback,
    vulkan_planning::{self, VulkanPlanningState},
    vulkan_runtime::VulkanRuntime,
    world_collision::FixedPoint,
};
use fighting_force_pc_core::pc_enemy_attack::{self, AttackInput};

pub(crate) struct DefenseTarget {
    pub slot: u8,
    pub action: i32,
    pub position: FixedPoint,
    pub heading: i16,
    prediction_enabled: bool,
}
impl DefenseTarget {
    ///435270 reads441F60's prediction history byte, not target vitality.
    ///Production callers must provide that semantic owner explicitly.
    pub(crate) fn from_player_history(
        slot:u8,action:i32,position:FixedPoint,heading:i16,
        history:&fighting_force_pc_core::pc_player_attack_history::PlayerAttackHistory,
    )->Self {
        Self{slot,action,position,heading,prediction_enabled:history.enabled}
    }
    pub(crate) fn prediction_enabled(&self)->bool{self.prediction_enabled}
}
pub(crate) struct DefenseInputs<'a> {
    pub geometry:Option<crate::game::cached_actor_geometry::GeometryView<'a>>,
    pub executable: &'a [u8],
    pub position: FixedPoint,
    pub heading: i16,
    pub pose: &'a SimulationPose,
    pub camera: CameraPose,
    pub global_flags: u8,
    /// Byte3 of the actor's base INT profile, not a guessed difficulty rate.
    pub chance: u8,
    pub tick: u64,
    pub target: Option<DefenseTarget>,
}
/// True means00435270 handled the update and the action callback must be
/// skipped, including an unfinished BLOCK1 hold. Geometry gates consume no RNG.
pub(crate) fn respond(
    art: &CharacterAssets,
    input: DefenseInputs<'_>,
    planning: &mut VulkanPlanningState,
    playback: &mut SourceActionPlayback,
    runtime: &mut VulkanRuntime,
    contacts: &mut ActorContactHistory,
    equipment: &mut EnemyEquipment,
    items: &mut WorldItems,
    combat: &mut CombatDirector,
) -> Result<bool, String> {
    let target = match (planning.target, input.target) {
        (Some(EnemyTarget::Player(slot)), Some(target)) if slot == target.slot => target,
        (Some(EnemyTarget::Player(_)), Some(_)) => {
            return Err("Vulkan defense target mismatch".into());
        }
        _ => return Ok(false),
    };
    let tick = i32::try_from(input.tick).map_err(|_| "Vulkan defense tick outside source clock")?;
    let (active_attacks, attack_limit, attack_budget) = combat.defense_budget()?;
    let mut source = AttackInput {
        global_flags: input.global_flags,
        tick,
        cooldown: runtime.defense_ready_at,
        slot: playback.action(),
        slot_variant: planning.default_action,
        slot_variant_cc: planning.approach_action,
        event_flags: u32::from(playback.events()),
        frame: if playback.finished() { -1 } else { 0 },
        target_index: i32::from(target.slot),
        mode: if planning.secondary_claim { 2 } else { 1 },
        x: input.position.x,
        z: input.position.z,
        heading: input.heading,
        target_slot: target.action,
        target_x: target.position.x,
        target_z: target.position.z,
        target_heading: target.heading,
        target_enabled: target.prediction_enabled(),
        chance: input.chance,
        random_chance: 0,
        random_variant: 0,
        active_attacks,
        attack_limit,
        attack_budget,
    };
    if !pc_enemy_attack::attack_preconditions(input.executable, source)? {
        return Ok(false);
    }
    source.random_chance = combat.attack_chance_word();
    let holding =
        pc_enemy_attack::effective_slot(source.slot, source.slot_variant, source.slot_variant_cc)
            == 0x3c;
    if u32::from(input.chance) >= source.random_chance & 255
        && !holding
        && source.mode == 1
        && matches!(pc_enemy_attack::target_category(target.action), 1 | 4)
    {
        source.random_variant = combat.attack_variant_word();
    }
    let decision = pc_enemy_attack::decide(
        input.executable,
        source,
        equipment.right.is_some() || equipment.left.is_some(),
    )?;
    runtime.defense_ready_at = decision.cooldown;
    if decision.drop_held_items {
        let point = |present: bool, joint| {
            if present {
                if let Some(view)=input.geometry{return view.joint(art,joint,input.camera)}
                art.simulation_joint_point_fixed(
                    CharacterId::Vulkan,
                    input.pose,
                    joint,
                    [input.position.x, 0, input.position.z],
                    input.heading as u16,
                    input.camera,
                )
            } else {
                Ok([0; 3])
            }
        };
        let right = point(equipment.right.is_some(), 3)?;
        let left = point(equipment.left.is_some(), 2)?;
        equipment.release_hands(items, right, left)?;
    }
    if let Some(slot) = decision.selected_slot {
        vulkan_planning::request_action(art, items, equipment, planning, playback, runtime, contacts, tick, slot)?;
    }
    if decision.attacked && !holding {
        combat.attack_started(input.tick);
    }
    Ok(decision.attacked)
}


