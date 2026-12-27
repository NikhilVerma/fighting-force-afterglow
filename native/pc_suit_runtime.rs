//! PC enemy animation resource and playback boundary.
//!
//! PC `004120d0` loads `GENMALE.ADT` into shared slots at `00c5d0b0`.
//! PC `004401c0` loads `SUIT.ACH` as character type 5. `SUIT.ADT` from
//! `BADDIE1.WAD` is a separate resource and is not this stage's playback.

use crate::pc_actor_animation::{bind_pc_slots, slot_definitions, ActorAnimationState, AnimationBinding, AnimationSlotDefinition};
use crate::pc_assets::{animation_clips_region, record_region, AnimationClip};

pub struct SuitAnimationResource {
    clips: Vec<AnimationClip>,
    bindings: Vec<AnimationBinding>,
    slot_definitions: Vec<AnimationSlotDefinition>,
    character_types: &'static [i16],
    adt_name: &'static str,
    stage_id: Option<i32>,
}

const ORDINARY_SUITS: &[i16] = &[5, 6, 7];
const BIG_MALE: &[i16] = &[31];
const DRIVER: &[i16] = &[32];
pub const MAX_POSE_WORDS: usize = 81;

impl SuitAnimationResource {
    /// Parse the original CHARS11.WAD stream while preserving the following
    /// WAD bytes that PC `004488f0` can read at an ADT record boundary.
    pub fn from_chars11(exe: &[u8], wad: &[u8]) -> Result<Self, String> {
        Self::from_adt(exe, wad, "GENMALE.ADT", ORDINARY_SUITS, 20, Some(0))
    }

    /// `004120d0` binds this archive entry to the separate `-3` table at
    /// `00c5d9c0`, which the type-31 descriptor addresses on stage 11.
    pub fn from_big_male(exe: &[u8], wad: &[u8]) -> Result<Self, String> {
        Self::from_adt(exe, wad, "GENBIGMA.ADT", BIG_MALE, 21, Some(0))
    }

    /// PC `00440480` binds DRIVER.ADT to type 32 with 27 ACH bones.
    pub fn from_driver(exe: &[u8], wad: &[u8]) -> Result<Self, String> {
        Self::from_adt(exe, wad, "DRIVER.ADT", DRIVER, 27, None)
    }

    fn from_adt(
        exe: &[u8],
        wad: &[u8],
        adt_name: &'static str,
        character_types: &'static [i16],
        bone_count: usize,
        stage_id: Option<i32>,
    ) -> Result<Self, String> {
        let (region, record_len) = record_region(wad, adt_name)?;
        let clips = animation_clips_region(region, record_len, bone_count)?;
        let bindings = bind_pc_slots(exe, &clips)?;
        let slot_definitions = slot_definitions(exe)?;
        Ok(Self {
            clips,
            bindings,
            slot_definitions,
            character_types,
            adt_name,
            stage_id,
        })
    }

    pub fn binding(&self, slot: u16) -> Option<(&AnimationClip, u16)> {
        let binding = self.bindings.iter().find(|row| row.slot == slot)?;
        Some((&self.clips[binding.clip_index], binding.metadata_flags))
    }

    pub fn has_slot(&self, slot: i32) -> bool {
        u16::try_from(slot)
            .ok()
            .is_some_and(|slot| self.binding(slot).is_some())
    }

    /// A slot declared by the executable can have no clip in this actor's
    /// ADT. PC `00437a60` still selects that null slot.
    pub fn declares_slot(&self, slot: u16) -> bool {
        self.slot_definitions.iter().any(|row| row.slot == slot)
    }

    pub fn select(&self, actor: &mut SuitPlayback, slot: u16) -> Result<bool, String> {
        let definition = self.slot_definitions.iter().find(|row| row.slot == slot)
            .ok_or_else(|| format!("PC animation slot {slot:#x} is undeclared"))?;
        let binding = self.binding(slot);
        let clip = binding.map(|(clip, _)| clip);
        let metadata_flags = binding.map_or(definition.metadata_flags, |(_, flags)| flags);
        let changed = actor.state.select_common_with_stage(
            clip,
            slot as i32,
            metadata_flags,
            actor.character_type,
            self.stage_id,
        )?;
        if changed {
            actor.active_clip = self.bindings.iter()
                .find(|row| row.slot == slot).map(|row| row.clip_index);
        }
        Ok(changed)
    }

    pub fn advance(&self, actor: &mut SuitPlayback) -> Result<(), String> {
        let Some(index) = actor.active_clip else { return Ok(()); };
        let frame = actor
            .state
            .advance_with_stage(Some(&self.clips[index]), self.stage_id)?
            .ok_or("PC suit selected a null clip")?;
        if frame.angles.len() * 3 != actor.pose_len {
            return Err("PC ADT frame bone count differs from actor pose".into());
        }
        for (bone, angles) in frame.angles.iter().enumerate() {
            actor.pose[bone * 3..bone * 3 + 3].copy_from_slice(angles);
        }
        Ok(())
    }

    /// Bridge the original 0xf4-byte actor record to the decoded pose buffer.
    /// The PC stores the clip pointer at +0; native code derives it from the
    /// checked slot binding, so no process-specific pointer enters game rules.
    pub fn read_actor_record(
        &self,
        record: &[u8; 0xf4],
        pose: &[i16],
    ) -> Result<SuitPlayback, String> {
        let word = |at: usize| i32::from_le_bytes(record[at..at + 4].try_into().unwrap());
        let short = |at: usize| i16::from_le_bytes(record[at..at + 2].try_into().unwrap());
        let character_type = short(0x34);
        if !self.character_types.contains(&character_type) {
            return Err(format!(
                "actor type {character_type} does not use {}",
                self.adt_name
            ));
        }
        let slot = word(0x0c);
        let active_clip = if let Ok(slot) = u16::try_from(slot) {
            self.bindings
                .iter()
                .find(|row| row.slot == slot)
                .map(|row| row.clip_index)
        } else {
            None
        };
        if active_clip.is_none()
            && slot != 0
            && !(record[0..4] == [0; 4]
                && u16::try_from(slot).ok().is_some_and(|slot| self.declares_slot(slot)))
        {
            return Err(format!(
                "PC actor slot {slot:#x} has no {} binding",
                self.adt_name
            ));
        }
        if pose.len() > MAX_POSE_WORDS || pose.len() % 3 != 0 {
            return Err("PC suit pose has unsupported bone count".into());
        }
        let mut stored_pose = [0i16; MAX_POSE_WORDS];
        stored_pose[..pose.len()].copy_from_slice(pose);
        Ok(SuitPlayback {
            state: ActorAnimationState {
                slot,
                next_frame: word(0x04),
                roots: [word(0x10), word(0x14), word(0x18)],
                events: word(0x1c),
                field_20: word(0x20),
                field_52: short(0x52),
                field_54: short(0x54),
            },
            pose: stored_pose,
            pose_len: pose.len(),
            active_clip,
            character_type,
        })
    }

    pub fn write_actor_record(actor: &SuitPlayback, record: &mut [u8; 0xf4]) {
        let state = &actor.state;
        for (at, value) in [
            (0x04, state.next_frame),
            (0x0c, state.slot),
            (0x10, state.roots[0]),
            (0x14, state.roots[1]),
            (0x18, state.roots[2]),
            (0x1c, state.events),
            (0x20, state.field_20),
        ] {
            record[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        record[0x52..0x54].copy_from_slice(&state.field_52.to_le_bytes());
        record[0x54..0x56].copy_from_slice(&state.field_54.to_le_bytes());
    }

    pub fn select_record(
        &self,
        record: &mut [u8; 0xf4],
        pose: &mut [i16],
        slot: u16,
    ) -> Result<bool, String> {
        let mut actor = self.read_actor_record(record, pose)?;
        let selected = self.select(&mut actor, slot)?;
        Self::write_actor_record(&actor, record);
        if selected && self.binding(slot).is_none() {
            record[0..4].fill(0);
        }
        pose.copy_from_slice(&actor.pose[..pose.len()]);
        Ok(selected)
    }

    pub fn advance_record(&self, record: &mut [u8; 0xf4], pose: &mut [i16]) -> Result<(), String> {
        let slot = i32::from_le_bytes(record[0x0c..0x10].try_into().unwrap());
        if record[0..4] == [0; 4]
            && u16::try_from(slot).ok().is_some_and(|slot| self.declares_slot(slot))
            && self.binding(slot as u16).is_none()
        {
            return Ok(());
        }
        let mut actor = self.read_actor_record(record, pose)?;
        self.advance(&mut actor)?;
        Self::write_actor_record(&actor, record);
        pose.copy_from_slice(&actor.pose[..pose.len()]);
        Ok(())
    }
}

pub struct SuitPlayback {
    pub state: ActorAnimationState,
    /// Up to DRIVER's 27 ACH bones, three signed PC angle words per bone.
    pub pose: [i16; MAX_POSE_WORDS],
    pose_len: usize,
    active_clip: Option<usize>,
    character_type: i16,
}

impl Default for SuitPlayback {
    fn default() -> Self {
        Self {
            state: ActorAnimationState {
                slot: 0,
                next_frame: 0,
                roots: [0; 3],
                events: 0,
                field_20: 0,
                field_52: 0,
                field_54: 0,
            },
            pose: [0; MAX_POSE_WORDS],
            pose_len: 60,
            active_clip: None,
            character_type: 5,
        }
    }
}
