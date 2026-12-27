//! Typed campaign event content decoded from the PC stage script tables.
//! The gameplay scheduler consumes these values; PE addresses stay here.

use crate::stage_catalog::StageId;
use fighting_force_pc_core::pc_level_data::{self, StageEvent};
use std::path::Path;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EncounterKind {
    Regular,
    LockedCrossing,
    Completion,
    LockedStageState,
    /// Preserves a PC command whose gameplay callback is not translated yet.
    PcCommand(i16),
}

impl EncounterKind {
    fn from_opcode(opcode: i16) -> Self {
        match opcode {
            1 => Self::Regular,
            2 => Self::Completion,
            3 => Self::LockedCrossing,
            4 => Self::LockedStageState,
            _ => Self::PcCommand(opcode),
        }
    }
}

/// Interpreter command 2 opens completion controls; a -1 terminator only
/// reports exhaustion. 00440d40 waits for actor retirement in the latter case.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScriptEnding { CompletionCommand, Exhausted, StageCallback }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActorSource {
    Suit,
    AfroSuit,
    BaldSuit,
    Orange,
    Security,
    Vehicle,
    BigBlack,
    /// Identity is known from the PC stream; behavior and presentation are pending.
    PcType(i16),
}

impl ActorSource {
    fn from_pc_type(actor_type: i16) -> Result<Self, String> {
        match actor_type {
            5 | 8 => Ok(Self::Suit),
            6 | 9 => Ok(Self::AfroSuit),
            7 | 10 => Ok(Self::BaldSuit),
            11 => Ok(Self::Orange),
            27 => Ok(Self::Security),
            17 => Ok(Self::Vehicle),
            31 => Ok(Self::BigBlack),
            value if value >= 0 => Ok(Self::PcType(value)),
            _ => Err(format!("negative PC actor type {actor_type}")),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ScriptSpawn {
    pub actor_type: i16,
    pub source: ActorSource,
    /// `0042cce0` allocates type 51 immediately after biker types 44–46
    /// and links the two actor records through their `+0x58` fields.
    pub linked_actor_type: Option<i16>,
    pub delay_ticks: i16,
    pub x_source: i16,
    pub z_source: i16,
    pub heading_index: i16,
    /// Remaining executable fields stay available until their callbacks are translated.
    pub pc_fields: [i16; 12],
}

#[derive(Clone, Debug)]
pub struct Encounter {
    pub source_address: u32,
    pub kind: EncounterKind,
    /// Raw first event-header word. Stage 22 opcode 3 uses -1 as a sentinel
    /// even though its decoded actor-spawn list is empty.
    pub pc_header_spawn_count: i16,
    /// Raw opcode payloads stay at the PC content boundary until translated.
    pub pc_prefix: Vec<i16>,
    pub scripted_objects: Vec<[i16; 6]>,
    pub active_actor_threshold: i16,
    pub claim_limit: i16,
    pub spawns: Vec<ScriptSpawn>,
}

#[derive(Clone, Debug)]
pub struct StageScript {
    pub stage: StageId,
    pub encounters: Vec<Encounter>,
    termination: pc_level_data::StageEventTermination,
}

impl StageScript {
    pub fn ending(&self) -> ScriptEnding {
        if self.encounters.last().is_some_and(|event| event.kind == EncounterKind::Completion) {
            ScriptEnding::CompletionCommand
        } else if self.termination==pc_level_data::StageEventTermination::MarkerMinusOne {
            ScriptEnding::Exhausted
        } else { ScriptEnding::StageCallback }
    }
    pub fn load(game_root: &Path, stage: StageId) -> Result<Self, String> {
        let script_va = stage
            .script_va()
            .ok_or_else(|| format!("stage {} script table is unverified", stage.as_str()))?;
        let executable = fighting_force_pc_core::pc_assets::installed_image(game_root)?;
        let stream = pc_level_data::stage_event_stream_with_va(&executable, script_va)?;
        Self::from_events(stage, stream.events,stream.termination)
    }

    fn from_events(stage: StageId, events: Vec<StageEvent>,termination:pc_level_data::StageEventTermination) -> Result<Self, String> {
        let encounters = events
            .into_iter()
            .map(|event| {
                let kind = EncounterKind::from_opcode(event.opcode);
                let spawns = event
                    .spawns
                    .into_iter()
                    .map(|spawn| {
                        let actor_type = spawn.fields[0];
                        Ok(ScriptSpawn {
                            actor_type,
                            source: ActorSource::from_pc_type(actor_type)?,
                            linked_actor_type: matches!(actor_type, 44..=46).then_some(51),
                            delay_ticks: spawn.delay,
                            x_source: spawn.fields[1],
                            z_source: spawn.fields[2],
                            heading_index: spawn.fields[3],
                            pc_fields: spawn.fields,
                        })
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                Ok(Encounter {
                    source_address: event.virtual_address,
                    kind,
                    pc_header_spawn_count: event.header[0],
                    pc_prefix: event.prefix,
                    scripted_objects: event.scripted_objects,
                    active_actor_threshold: event.header[1],
                    claim_limit: event.header[2],
                    spawns,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        if encounters.is_empty() {
            return Err(format!("stage {} has no PC script events", stage.as_str()));
        }
        // Only these two stage completion envelopes are translated into the
        // shared runtime. Later scripts may finish with other PC commands.
        if matches!(stage.as_str(), "11" | "12")
            && encounters.last().is_none_or(|event: &Encounter| {
                event.kind != EncounterKind::Completion || !event.spawns.is_empty()
            })
        {
            return Err(format!(
                "stage {} has no final zero-spawn completion event",
                stage.as_str()
            ));
        }
        Ok(Self { stage, encounters,termination })
    }
}
