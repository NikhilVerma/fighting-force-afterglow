//! Translate verified PC encounter records into the shared Bevy enemy content.
//! Script addresses and LEV.INT layouts end at this boundary.

use super::{
    content::{CharacterId, EnemyKind, EnemySpawn, SpawnOpening, Wave, WaveKind, WaveSpawn, ScriptLock, permitted_carried_items},
    damage::FighterStats,
};
use crate::{
    stage_catalog::StageId,
    stage_script::{ActorSource, EncounterKind, StageScript},
};
use bevy::prelude::Vec2;
use fighting_force_pc_core::{pc_asset_repository::AssetRepository, pc_spawn_item};
use std::path::Path;

const SOURCE_UNITS_PER_METRE: f32 = 256.0;
const LEV_INT_RUNTIME_BASE: u32 = 0x00c7_3d00;

/// A typed PC encounter that the shared enemy systems can spawn.
/// Stage-specific progression gates are deliberately handled by stage flow.
pub fn scripted_encounter(
    repository: &AssetRepository,
    game_root: &Path,
    stage: &StageId,
    index: usize,
) -> Result<Wave, String> {
    let script = StageScript::load(game_root, stage.clone())?;
    let event = script
        .encounters
        .get(index)
        .ok_or_else(|| format!("stage {} has no encounter {index}", stage.as_str()))?;
    let wave_kind = match event.kind {
        EncounterKind::Regular => WaveKind::Regular,
        EncounterKind::PcCommand(opcode @ (17 | 18)) => WaveKind::HoverBikeWave {
            pattern: fighting_force_pc_core::pc_hover_bike_spawn::WavePattern::from_opcode(opcode)?,
            paths: event.scripted_objects.iter().map(|row| super::content::HoverBikePath {
                start: [row[0],row[1]], approach: [row[2],row[3]], departure: [row[4],row[5]],
            }).collect(),
        },
        EncounterKind::PcCommand(19) => WaveKind::EndHoverBikeTracking,
        EncounterKind::PcCommand(9) if stage.as_str()=="33" => WaveKind::BusBreakup,
        EncounterKind::PcCommand(15) => WaveKind::FloorBoundary,
        EncounterKind::PcCommand(opcode @ (11 | 12 | 14 | 16)) => WaveKind::Sequence(
            fighting_force_pc_core::pc_scripted_sequence::SequenceCommand::from_pc(opcode, &event.pc_prefix)?),
        EncounterKind::PcCommand(20) if matches!(stage.as_str(), "21" | "41") => WaveKind::Locked(ScriptLock::AdvanceStageState),
        EncounterKind::LockedStageState => WaveKind::Locked(ScriptLock::SetStageState),
        // PC 0042cce0 opcode 8 installs the shared script lock before
        // processing its ordinary spawn header. Stage callbacks release it.
        EncounterKind::PcCommand(8) => WaveKind::Locked(ScriptLock::Callback),
        EncounterKind::PcCommand(10) if stage.as_str() == "42" => WaveKind::Locked(ScriptLock::FinalWave),
        EncounterKind::LockedCrossing if stage.as_str() == "22"
            && event.pc_header_spawn_count == -1
            && event.spawns.is_empty() => WaveKind::StageStartTimer {
                header_spawn_count: event.pc_header_spawn_count,
            },
        // 0042cce0 sets DAT_00c5b56c for Stage 13 opcode 6 before
        // processing the ordinary event header and spawn list. Its unlock
        // belongs to the separate 0043b770 moving-hall callback.
        EncounterKind::PcCommand(6) if stage.as_str() == "13" => WaveKind::Locked(ScriptLock::Hall),
        // 0042cce0 opcode 3 sets the script lock and stage state 1.
        // Stage 14's 0043b770 releases it at Hawk Z > 32 units; Stage 21
        // releases it through its static vehicle callbacks.
        EncounterKind::LockedCrossing if matches!(stage.as_str(), "14" | "21" | "33" | "33A" | "61" | "66" | "72") => WaveKind::Locked(ScriptLock::Crossing),
        other => {
            return Err(format!(
                "stage {} encounter {index} at {:#x} needs {:?} progression",
                stage.as_str(),
                event.source_address,
                other,
            ));
        }
    };
    let exe = fighting_force_pc_core::pc_assets::installed_image(game_root)?;
    let (lev_int, _) = repository.read_wad(&stage.level_int())?;
    let (lev_mvs, _) = repository.read_wad(&stage.level_mvs())?;
    let profile_masks = pc_spawn_item::load_profile_masks(&exe, &lev_mvs)?;
    let spawns = event
        .spawns
        .iter()
        .map(|source| {
            let (character, kind) = match source.source {
                ActorSource::Suit => (CharacterId::Suit, EnemyKind::Street),
                ActorSource::AfroSuit => (CharacterId::AfroSuit, EnemyKind::Street),
                ActorSource::BaldSuit => (CharacterId::BaldSuit, EnemyKind::Street),
                ActorSource::Orange => (CharacterId::Orange, EnemyKind::Street),
                ActorSource::Security => (CharacterId::Security, EnemyKind::Street),
                ActorSource::PcType(18) => (CharacterId::Thug1, EnemyKind::Street),
                ActorSource::PcType(19) => (CharacterId::Thug2, EnemyKind::Street),
                ActorSource::PcType(23) => (CharacterId::AfroThug, EnemyKind::Street),
                // 00413610 loads 004402a0/00440340 for these PC types.
                ActorSource::PcType(20) => (CharacterId::Thug3, EnemyKind::Street),
                ActorSource::PcType(24) => (CharacterId::AfroThug2, EnemyKind::Street),
                ActorSource::PcType(25) => (CharacterId::AfroThug3, EnemyKind::Street),
                // Stage51's 00414d80 roster uses these four identities.
                // 00418f00 binds each to 00433780; LEV51.INT and the
                // ordered animation banks below retain their own profiles.
                ActorSource::PcType(21) => (CharacterId::ThugA, EnemyKind::Street),
                ActorSource::PcType(22) => (CharacterId::ThugB, EnemyKind::Street),
                ActorSource::PcType(29) => (CharacterId::BadBabe, EnemyKind::Street),
                //00414f60 loads these identities;00418f00 binds00433780.
                ActorSource::PcType(30) => (CharacterId::FemaleSoldier, EnemyKind::Street),
                //00440360 loads distinct XOM models;00418f00 assigns
                //both actor callbacks to the shared00433780 combat owner.
                ActorSource::PcType(33) => (CharacterId::Xom1, EnemyKind::Street),
                ActorSource::PcType(34) => (CharacterId::Xom2, EnemyKind::Street),
                ActorSource::PcType(35) => (CharacterId::Soldier, EnemyKind::Street),
                ActorSource::PcType(36) => (CharacterId::Soldier2, EnemyKind::Street),
                ActorSource::PcType(37) => (CharacterId::Sas, EnemyKind::Street),
                //00440500 binds WETS;00418f00 uses the shared00433780 controller.
                ActorSource::PcType(38) => (CharacterId::Wetsuit, EnemyKind::Street),
                ActorSource::PcType(kind @ (39..=43|53)) if stage.as_str()=="71" =>
                    (CharacterId::from_pc_actor_type(u16::try_from(kind).map_err(|_|"negative Stage71 source actor kind")?).ok_or("Stage71 source character identity missing")?,EnemyKind::Street),
                ActorSource::PcType(52) => (CharacterId::Tramp, EnemyKind::Street),
                //00419bdc installs generic00433780 for type26; model and
                //ordered MONKEY.ADT overlays retain their own identity.
                ActorSource::PcType(26) => (CharacterId::Monkey, EnemyKind::Street),
                // 00436490 delegates to suit AI only after the +0x58 bike
                // link clears. The link below prevents premature spawning.
                ActorSource::PcType(44) => (CharacterId::Biker1, EnemyKind::Street),
                ActorSource::PcType(45) => (CharacterId::Biker2, EnemyKind::Street),
                ActorSource::PcType(46) => (CharacterId::Biker3, EnemyKind::Street),
                ActorSource::PcType(47) => (CharacterId::AirBiker, EnemyKind::Street),
                ActorSource::BigBlack => (CharacterId::BigBlack, EnemyKind::Boss),
                ActorSource::PcType(48) => (CharacterId::Jet, EnemyKind::Boss),
                ActorSource::PcType(50) => (CharacterId::Vulkan, EnemyKind::Boss),
                ActorSource::PcType(12) if stage.as_str() == "15" => (CharacterId::Vamp, EnemyKind::Street),
                //00418d80 delegates final-stage Zeng to ordinary00433780;
                //00416650→00440390 retains his own actor14 model/bank.
                ActorSource::PcType(14) if matches!(stage.as_str(), "15" | "73") => (CharacterId::Zeng, EnemyKind::Boss),
                // `00440480` binds type 32 to DRIVER.ACH/ADT for Stage 22.
                ActorSource::PcType(32) if stage.as_str() == "22" => (CharacterId::Driver, EnemyKind::Street),
                // 00440630 loads EXC for type49; 0042c560 dispatches it
                // through the shared 00433780 enemy callback.
                ActorSource::PcType(49) if stage.as_str() == "42" => (CharacterId::Exc, EnemyKind::Street),
                ActorSource::Vehicle => (CharacterId::Vehicle, EnemyKind::Vehicle),
                ActorSource::PcType(actor_type) => {
                    return Err(format!(
                        "stage {} encounter {index} at {:#x} uses PC actor type {actor_type}; character behavior and assets are not bound yet",
                        stage.as_str(),
                        event.source_address,
                    ));
                }
            };
            let actor_type = u16::try_from(source.actor_type)
                .map_err(|_| format!("negative actor type {}", source.actor_type))?;
            let combat = EnemyCombatContent::load(&exe, &lev_int, actor_type)?;
            let heading_index = u16::try_from(source.heading_index)
                .map_err(|_| format!("negative actor heading {}", source.heading_index))?;
            if heading_index > 2047 {
                return Err(format!(
                    "actor heading {heading_index} exceeds PC turn table"
                ));
            }
            Ok(WaveSpawn {
                behavior: super::content::SpawnBehavior::from_pc_fields(source.pc_fields),
                delay_ticks: source.delay_ticks.max(1) as u16,
                enemy: EnemySpawn {
                    position: Vec2::new(
                        f32::from(source.x_source) / SOURCE_UNITS_PER_METRE,
                        f32::from(source.z_source) / SOURCE_UNITS_PER_METRE,
                    ),
                    source_type: source.actor_type,
                    linked_actor_type: source.linked_actor_type,
                    kind,
                    character,
                    health: combat.health,
                    maximum_health: combat.maximum_health,
                    stats: combat.stats,
                    attack_chance: combat.attack_chance,
                    contact_recovery: combat.contact_recovery,
                    dizzy_recovery: combat.dizzy_recovery,
                    heading_index,
                    spawn_grace_ticks: source.pc_fields[5].max(0) as u16,
                    melee_profiles: combat.melee_profiles,
                    opening: SpawnOpening::from_stage_clip(
                        source.pc_fields[11],
                        source.pc_fields[5].max(0) as u16,
                    ),
                    carried_items: permitted_carried_items(
                        &exe, &lev_int, &profile_masks, actor_type,
                        source.pc_fields[8], [source.pc_fields[9], source.pc_fields[10]],
                    )?,
                },
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Wave {
        kind: wave_kind,
        active_actor_threshold: usize::try_from(event.active_actor_threshold)
            .map_err(|_| "negative active actor threshold")?,
        claim_limit: usize::try_from(event.claim_limit)
            .map_err(|_| "negative source claim limit")?,
        spawns,
    })
}

/// Shared descriptor content for scripted enemies and indirect deployments.
/// Original0042cab0/00433780 select this data independently of spawn origin.
struct EnemyCombatContent {
    health: i32,
    maximum_health: i32,
    stats: FighterStats,
    attack_chance: u8,
    melee_profiles: [usize; 5],
    contact_recovery: [u8; 5],
    dizzy_recovery: [u8; 5],
}
impl EnemyCombatContent {
    fn load(exe: &[u8], lev_int: &[u8], actor_type: u16) -> Result<Self, String> {
        let (pointer, health_unit) = pc_spawn_item::actor_descriptor_header(exe, lev_int, actor_type)?;
        let descriptor = pointer.checked_sub(LEV_INT_RUNTIME_BASE)
            .ok_or("actor descriptor precedes LEV.INT")? as usize;
        let entry = |profile: usize, byte: usize| lev_int.get(descriptor + profile * 8 + byte)
            .copied().ok_or_else(|| format!("actor{actor_type} descriptor is short"));
        let melee_profiles = (0..5).map(|selector|
            pc_spawn_item::actor_profile_index(exe, lev_int, actor_type, selector))
            .collect::<Result<Vec<_>, _>>()?.try_into().map_err(|_| "expected five melee profiles")?;
        let contact_recovery = (0..5).map(|selector| entry(selector, 1))
            .collect::<Result<Vec<_>, _>>()?.try_into().map_err(|_| "expected five contact profiles")?;
        let dizzy_recovery = (0..5).map(|selector| entry(selector, 2))
            .collect::<Result<Vec<_>, _>>()?.try_into().map_err(|_| "expected five dizzy profiles")?;
        Ok(Self { health: i32::from(health_unit)*8-4, maximum_health: i32::from(health_unit)*8,
            stats: FighterStats { attack: entry(0,5)?, defense: entry(0,7)? },
            attack_chance: entry(0,3)?, melee_profiles, contact_recovery, dizzy_recovery })
    }
}

///0040d2c0 creates actor47 without inventory, then0042bce0 selects deployment
///action0x10d with grace25. Callers must retain request.position for the exact
///Body coordinate; the world-space Vec2 here is only the content-facing pose.
pub fn hover_bike_rider(
    repository: &AssetRepository, game_root: &Path, stage: &StageId,
    request: fighting_force_pc_core::pc_hover_bike_motion::RiderDeployment,
) -> Result<EnemySpawn, String> {
    if request.actor_type != 47 { return Err("hover-bike deployment must request actor47".into()); }
    if request.heading_index > 2047 { return Err("deployment heading exceeds source turn table".into()); }
    let exe = fighting_force_pc_core::pc_assets::installed_image(game_root)?;
    let (lev_int, _) = repository.read_wad(&stage.level_int())?;
    let combat = EnemyCombatContent::load(&exe, &lev_int, request.actor_type)?;
    Ok(EnemySpawn {
        position: Vec2::new(request.position[0] as f32, request.position[1] as f32)
            / (65536.0 * SOURCE_UNITS_PER_METRE),
        source_type: 47, linked_actor_type: None, kind: EnemyKind::Street,
        character: CharacterId::AirBiker, health: combat.health, maximum_health: combat.maximum_health,
        stats: combat.stats, attack_chance: combat.attack_chance,
        contact_recovery: combat.contact_recovery, dizzy_recovery: combat.dizzy_recovery,
        melee_profiles: combat.melee_profiles, heading_index: request.heading_index,
        spawn_grace_ticks: 25, opening: SpawnOpening::SourceAction { slot: 0x10d },
        carried_items: [None, None],
    })
}



/// Immutable stage-loaded content; deployments perform no archive I/O.
#[derive(bevy::prelude::Resource)]
pub struct HoverBikeRiderContent(EnemySpawn);
impl HoverBikeRiderContent {
    pub fn load(repository: &AssetRepository, root: &Path, stage: &StageId) -> Result<Self, String> {
        Ok(Self(hover_bike_rider(repository, root, stage,
            fighting_force_pc_core::pc_hover_bike_motion::RiderDeployment {
                actor_type: 47, position: [0,0], heading_index: 0,
            })?))
    }
    pub fn at(&self, request: fighting_force_pc_core::pc_hover_bike_motion::RiderDeployment) -> EnemySpawn {
        let mut spawn = self.0.clone();
        spawn.position = Vec2::new(request.position[0] as f32, request.position[1] as f32)
            / (65536.0 * SOURCE_UNITS_PER_METRE);
        spawn.heading_index = request.heading_index;
        spawn
    }
}


