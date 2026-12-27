//! Actor clip state from FFORCE.EXE 00437a60, 004488c0, and 004488f0.
//!
//! The frame decoder in model_probe.rs has been checked against the original
//! PC function. This module reproduces selection and one-frame advancement
//! for the ordinary STBY1/WALK/RUN paths. Slot 010d's stage-dependent
//! negative vertical root is shared with the Bevy pose adapter below.

use crate::pc_assets::{AnimationClip, AnimationFrame};
use crate::pc_level_data::pe_offset;

const SLOT_TABLE_VA: u32 = 0x0046_c8b0;

/// PC 00437a60/00438670 modify only negative JUMPOFF vertical roots.
pub fn scaled_vertical_root(slot: u16, root: i32, stage_index: i32) -> i32 {
    if slot != 0x10d || root >= 0 {
        return root;
    }
    match stage_index {
        0 => root.wrapping_mul(2),
        0xf => (root & !1).wrapping_add(root.wrapping_mul(2)),
        0x11 | 0x12 | 0x17 => root.wrapping_mul(4),
        _ => root,
    }
}



#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnimationBinding {
    pub slot: u16,
    pub metadata_flags: u16,
    pub clip_index: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnimationSlotDefinition {
    pub name: Vec<u8>,
    pub metadata_flags: u16,
    pub slot: u16,
}

fn word(exe: &[u8], va: u32) -> Result<u32, String> {
    let at = pe_offset(exe, va)?;
    let bytes = exe.get(at..at + 4).ok_or("short PC animation slot word")?;
    Ok(u32::from_le_bytes(bytes.try_into().unwrap()))
}

/// Source action names and metadata from the executable. A declared slot can
/// remain unbound for a particular ADT, in which case PC `00437a60` selects
/// a null clip pointer and `004488f0` does not advance a frame.
pub fn slot_definitions(exe: &[u8]) -> Result<Vec<AnimationSlotDefinition>, String> {
    let mut rows = Vec::new();
    let mut terminated = false;
    for index in 0..1024u32 {
        let row = SLOT_TABLE_VA + index * 12;
        let slot = word(exe, row + 8)?;
        if slot == u32::MAX {
            terminated = true;
            break;
        }
        let pointer = word(exe, row)?;
        let name_at = pe_offset(exe, pointer)?;
        let name_end = (0..32)
            .find(|offset| exe.get(name_at + offset) == Some(&0))
            .ok_or("unterminated PC animation name")?;
        let name = exe
            .get(name_at..name_at + name_end)
            .ok_or("short PC animation name")?;
        rows.push(AnimationSlotDefinition {
            name: name.to_vec(),
            metadata_flags: word(exe, row + 4)? as u16,
            slot: u16::try_from(slot).map_err(|_| "PC animation slot exceeds u16")?,
        });
    }
    if !terminated {
        return Err("PC animation slot table has no terminator".into());
    }
    Ok(rows)
}

/// Reproduce 00431ad0's name match and assignment for a loaded ADT record.
/// Later matching clips overwrite earlier slot bindings, as in the PC array.
pub fn bind_pc_slots(exe: &[u8], clips: &[AnimationClip]) -> Result<Vec<AnimationBinding>, String> {
    let rows = slot_definitions(exe)?;
    let mut table = Vec::new();
    for (clip_index, clip) in clips.iter().enumerate() {
        for row in &rows {
            if clip.name.as_bytes() == row.name.as_slice() {
                table.retain(|binding: &AnimationBinding| binding.slot != row.slot);
                table.push(AnimationBinding {
                    slot: row.slot,
                    metadata_flags: row.metadata_flags,
                    clip_index,
                });
            }
        }
    }
    table.sort_by_key(|binding| binding.slot);
    Ok(table)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActorAnimationState {
    /// Actor +0x0c. The PC stores an integer animation slot here.
    pub slot: i32,
    /// Actor +0x04. -1 marks the end of a clip.
    pub next_frame: i32,
    /// Actor +0x10, +0x14, +0x18.
    pub roots: [i32; 3],
    /// Actor +0x1c: signed extension of the 16-bit frame event field.
    pub events: i32,
    /// Actor +0x20.
    pub field_20: i32,
    /// Actor +0x52 and +0x54.
    pub field_52: i16,
    pub field_54: i16,
}

impl ActorAnimationState {
    pub fn select_common(
        &mut self,
        clip: Option<&AnimationClip>,
        slot: i32,
        metadata_flags: u16,
        character_type: i16,
    ) -> Result<bool, String> {
        self.select_common_with_stage(clip, slot, metadata_flags, character_type, None)
    }

    /// Original 00437a60 applies an extra negative root scale for slot
    /// 0x10d according to stage global 00c5a6b8. The stage-11 resource
    /// supplies that value explicitly instead of baking it into generic
    /// animation selection.
    pub fn select_common_with_stage(
        &mut self,
        clip: Option<&AnimationClip>,
        slot: i32,
        metadata_flags: u16,
        character_type: i16,
        stage_id: Option<i32>,
    ) -> Result<bool, String> {
        // 00437a60 preserves slot 0119 until its current clip ends.
        if self.slot == 0x119 && self.next_frame != -1 {
            return Ok(false);
        }
        if metadata_flags & 2 == 0 && character_type != 0x11 && slot == 0x10d && stage_id.is_none()
        {
            return Err("slot 0x10d requires stage-specific root scaling".into());
        }
        self.slot = slot;
        self.next_frame = 0;
        self.field_52 = 0;
        self.field_54 = 0;
        self.field_20 = 0;
        self.events = 0;
        if metadata_flags & 2 == 0 && character_type != 0x11 {
            if let Some(clip) = clip {
                // 004488c0 uses the low frame-header offset relative to the
                // count word, four bytes before 004488f0's frame payload.
                // Its second read is payload +4. The middle actor word stays.
                self.roots[0] = clip.selection_preload[0];
                self.roots[2] = clip.selection_preload[1];
                let first = &clip.frames[0];
                self.events = i32::from(first.events as i16);
                if slot == 0x10d && self.roots[0] < 0 {
                    self.roots[0] = scaled_vertical_root(slot as u16, self.roots[0],
                        stage_id.ok_or("slot 0x10d requires stage-specific root scaling")?);
                }
            }
        }
        Ok(true)
    }

    pub fn advance<'a>(
        &mut self,
        clip: Option<&'a AnimationClip>,
    ) -> Result<Option<&'a AnimationFrame>, String> {
        self.advance_with_stage(clip, None)
    }

    ///Pure4488F0 frame decode. Actor38670 movement gates own subsequent
    ///stage-dependent10D height changes; no movement policy runs here.
    pub fn advance_raw<'a>(&mut self,clip:Option<&'a AnimationClip>)->Result<Option<&'a AnimationFrame>,String>{
        let Some(clip) = clip else {
            return Ok(None);
        };
        let frame_index = usize::try_from(self.next_frame)
            .map_err(|_| "animation has already reached its final frame")?;
        let frame = clip
            .frames
            .get(frame_index)
            .ok_or("animation frame out of range")?;
        self.next_frame = if frame_index + 1 == clip.frames.len() {
            -1
        } else {
            self.next_frame + 1
        };
        self.roots = frame.root;
        self.events = i32::from(frame.events as i16);
        Ok(Some(frame))
    }
    ///Legacy combined decoder API retained for callers not yet migrated.
    pub fn advance_with_stage<'a>(
        &mut self,clip:Option<&'a AnimationClip>,stage_id:Option<i32>,
    )->Result<Option<&'a AnimationFrame>,String>{
        let frame=self.advance_raw(clip)?;
        if frame.is_some()&&self.slot==0x10d&&self.next_frame == -1&&self.roots[0]<0{
            self.roots[0]=scaled_vertical_root(self.slot as u16,self.roots[0],stage_id.ok_or("slot 0x10d frame needs stage-specific root scaling")?);
        }
        Ok(frame)
    }

}
