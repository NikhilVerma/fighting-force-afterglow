//! PC sound identifiers, first-level WAD samples, and two actor sound callbacks.
//!
//! Sources: FFORCE.EXE 00427ef0, 00427df0, 00428010, 00410210, 00410350.
//! This module resolves sound requests to the original PCM data. It does not
//! model DirectSound channels, mixing, distance attenuation, or CD music.

use crate::pc_level_data::pe_offset;

const SOUND_TABLE_VA: u32 = 0x0046_9d78;
const SOUND_ROW_BYTES: usize = 20;
const SOUND_ROW_LIMIT: usize = 248;

fn u32le(bytes: &[u8], at: usize) -> Result<u32, String> {
    let four = bytes.get(at..at + 4).ok_or("short sound data")?;
    Ok(u32::from_le_bytes(four.try_into().unwrap()))
}

fn u32be(bytes: &[u8], at: usize) -> Result<u32, String> {
    let four = bytes.get(at..at + 4).ok_or("short WAD data")?;
    Ok(u32::from_be_bytes(four.try_into().unwrap()))
}

fn c_string(bytes: &[u8], at: usize, limit: usize) -> Result<&str, String> {
    let window = bytes
        .get(at..at.checked_add(limit).ok_or("string overflow")?)
        .ok_or("string outside sound data")?;
    let end = window
        .iter()
        .position(|&byte| byte == 0)
        .ok_or("unterminated sound name")?;
    std::str::from_utf8(&window[..end]).map_err(|_| "non-ASCII sound name".into())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundDescriptor {
    pub id: u32,
    pub name: String,
}

/// The 20-byte descriptor rows at 00469d78. A repeated ID is retained: the
/// original 00427ef0 writes the later row to its ID-to-row map.
pub fn sound_descriptors(exe: &[u8]) -> Result<Vec<SoundDescriptor>, String> {
    let mut out = Vec::new();
    for row in 0..SOUND_ROW_LIMIT {
        let va = SOUND_TABLE_VA + (row * SOUND_ROW_BYTES) as u32;
        let at = pe_offset(exe, va)?;
        let name_va = u32le(exe, at)?;
        let id = u32le(exe, at + 4)?;
        if id == u32::MAX {
            return Ok(out);
        }
        if id as usize >= SOUND_ROW_LIMIT {
            return Err(format!("sound ID {id} exceeds PC table"));
        }
        let name_at = pe_offset(exe, name_va)?;
        let name = c_string(exe, name_at, 32)?.to_owned();
        out.push(SoundDescriptor { id, name });
    }
    Err("PC sound table has no terminator".into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PcmWave<'a> {
    pub sample_rate: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub samples: &'a [u8],
}

fn parse_wave(bytes: &[u8]) -> Result<PcmWave<'_>, String> {
    if bytes.get(..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return Err("sample is not RIFF/WAVE".into());
    }
    let riff_end = (u32le(bytes, 4)? as usize)
        .checked_add(8)
        .ok_or("RIFF size overflow")?;
    if riff_end > bytes.len() {
        return Err("truncated RIFF sample".into());
    }
    let mut at = 12usize;
    let mut format = None;
    let mut samples = None;
    while at.checked_add(8).is_some_and(|end| end <= riff_end) {
        let chunk = bytes.get(at..at + 4).ok_or("short RIFF chunk")?;
        let size = u32le(bytes, at + 4)? as usize;
        let body_at = at + 8;
        let body_end = body_at.checked_add(size).ok_or("RIFF chunk overflow")?;
        let body = bytes.get(body_at..body_end).ok_or("truncated RIFF chunk")?;
        if body_end > riff_end {
            return Err("chunk exceeds RIFF size".into());
        }
        if chunk == b"fmt " {
            if body.len() < 16 {
                return Err("short PCM format".into());
            }
            let tag = u16::from_le_bytes(body[0..2].try_into().unwrap());
            if tag != 1 {
                return Err(format!("unsupported WAV format {tag}"));
            }
            format = Some((
                u16::from_le_bytes(body[2..4].try_into().unwrap()),
                u32::from_le_bytes(body[4..8].try_into().unwrap()),
                u16::from_le_bytes(body[14..16].try_into().unwrap()),
            ));
        } else if chunk == b"data" {
            samples = Some(body);
        }
        at = body_end
            .checked_add(size & 1)
            .ok_or("RIFF padding overflow")?;
    }
    let (channels, sample_rate, bits_per_sample) = format.ok_or("missing PCM format")?;
    Ok(PcmWave {
        sample_rate,
        channels,
        bits_per_sample,
        samples: samples.ok_or("missing PCM data")?,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WadSample<'a> {
    pub name: String,
    pub wav: PcmWave<'a>,
}

/// 004432a0 looks up a 12-character uppercase name in a WAD directory.
pub fn wad_samples(wad: &[u8]) -> Result<Vec<WadSample<'_>>, String> {
    let count = u32be(wad, 0)? as usize;
    if count > 10_000 {
        return Err("WAD directory too large".into());
    }
    let directory_end = 4usize
        .checked_add(count.checked_mul(20).ok_or("WAD count overflow")?)
        .ok_or("WAD directory overflow")?;
    if directory_end > wad.len() {
        return Err("truncated WAD directory".into());
    }
    let mut out = Vec::with_capacity(count);
    for row in 0..count {
        let at = 4 + row * 20;
        let name_window = &wad[at..at + 12];
        let name_end = name_window.iter().position(|&b| b == 0).unwrap_or(12);
        let name = std::str::from_utf8(&name_window[..name_end])
            .map_err(|_| "invalid WAD sound name")?
            .to_owned();
        let size = u32be(wad, at + 12)? as usize;
        let offset = u32be(wad, at + 16)? as usize;
        let end = offset.checked_add(size).ok_or("WAD sample overflow")?;
        if offset < directory_end {
            return Err("WAD sample overlaps directory".into());
        }
        let bytes = wad.get(offset..end).ok_or("WAD sample outside file")?;
        out.push(WadSample {
            name,
            wav: parse_wave(bytes)?,
        });
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundRequest {
    pub id: u32,
    pub volume: u32,
    pub pitch: u32,
}

/// The request boundary is before 00442600 converts the global and per-sound
/// volume. Preserve both the frame and insertion order: one PC frame can
/// request the same sound several times.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimedSoundRequest {
    pub frame: u64,
    pub request: SoundRequest,
}

#[derive(Debug, Default)]
pub struct SoundRequestQueue {
    pending: Vec<TimedSoundRequest>,
}

impl SoundRequestQueue {
    pub fn emit(&mut self, frame: u64, request: SoundRequest) {
        self.pending.push(TimedSoundRequest { frame, request });
    }

    pub fn drain(&mut self) -> Vec<TimedSoundRequest> {
        std::mem::take(&mut self.pending)
    }
}

/// 00442600 reads the high byte of 0046f004 as master sound volume, then
/// converts request volume to a DirectSound buffer volume. The constants are
/// the exact double values at 0045e978 and 0045e980. 004535d0 truncates.
pub fn pc_direct_sound_volume(master_sound_word: u32, request_volume: u32) -> i32 {
    let master = (master_sound_word & 0x00ff_0000) as f64;
    let master_gain = master * f64::from_bits(0x3e70_1010_1010_1010);
    let adjusted_volume = (request_volume as i32) as f64 * master_gain;
    (adjusted_volume * f64::from_bits(0x401f_5f5f_5f5f_5f5f) - 2000.0).trunc() as i32
}

/// An explicit asset replacement by PC descriptor name. The override is
/// optional; absent names continue to resolve from the original WAD.
#[derive(Debug, Clone, Copy)]
pub struct SoundOverride<'a> {
    pub name: &'a str,
    pub wav_bytes: &'a [u8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundSource {
    OriginalWad,
    Override,
}

/// The native playback adapter receives PCM and the original PC request in
/// order. `direct_sound_volume` is verified at 00428010's call boundary.
/// The PC play path does not set a frequency from `request.pitch`; retain it
/// for evidence and future call paths while playing this WAV at sample_rate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSound<'a> {
    pub frame: u64,
    pub request: SoundRequest,
    pub name: String,
    pub pcm: PcmWave<'a>,
    pub source: SoundSource,
    pub direct_sound_volume: i32,
    pub looped: bool,
}

/// Loaded for one PC stage from its sample WAD and an explicit optional mod
/// layer. Only original descriptor IDs can be requested through this bank.
pub struct PcSoundBank<'a> {
    descriptors: Vec<SoundDescriptor>,
    originals: Vec<WadSample<'a>>,
    overrides: Vec<WadSample<'a>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundChannelInfo {
    pub id: u32,
    /// Last descriptor row assigned to this ID by PC `00427ef0`.
    pub descriptor_row: usize,
    pub name: String,
    pub loaded: bool,
    pub looped: bool,
}

impl<'a> PcSoundBank<'a> {
    /// PCM addressed by the final descriptor row for an ID. The loaded
    /// DirectSound buffer uses the same lookup as `00427ef0`; a replacement
    /// WAV takes precedence at the native asset boundary.
    pub fn pcm_for_id(&self, id: u32) -> Option<PcmWave<'a>> {
        let name = &self.descriptors.iter().rev().find(|row| row.id == id)?.name;
        self.overrides
            .iter()
            .rev()
            .find(|sample| sample.name.eq_ignore_ascii_case(name))
            .or_else(|| {
                self.originals
                    .iter()
                    .find(|sample| sample.name.eq_ignore_ascii_case(name))
            })
            .map(|sample| sample.wav)
    }

    /// Fixed ID-to-row and loaded-buffer state after the PC stage sample
    /// loader. A replacement WAV can supply a buffer absent from this WAD.
    pub fn channel_info(&self) -> Vec<Option<SoundChannelInfo>> {
        let mut channels = vec![None; SOUND_ROW_LIMIT];
        for (descriptor_row, descriptor) in self.descriptors.iter().enumerate() {
            let loaded = self
                .overrides
                .iter()
                .any(|sample| sample.name.eq_ignore_ascii_case(&descriptor.name))
                || self
                    .originals
                    .iter()
                    .any(|sample| sample.name.eq_ignore_ascii_case(&descriptor.name));
            channels[descriptor.id as usize] = Some(SoundChannelInfo {
                id: descriptor.id,
                descriptor_row,
                name: descriptor.name.clone(),
                loaded,
                looped: descriptor.name.starts_with("L_"),
            });
        }
        channels
    }

    pub fn load(
        exe: &[u8],
        stage_samples_wad: &'a [u8],
        replacements: &[SoundOverride<'a>],
    ) -> Result<Self, String> {
        let descriptors = sound_descriptors(exe)?;
        let originals = wad_samples(stage_samples_wad)?;
        let mut overrides = Vec::with_capacity(replacements.len());
        for replacement in replacements {
            if replacement.name.is_empty()
                || replacement.name.len() > 12
                || !replacement.name.is_ascii()
            {
                return Err("override name must be ASCII and fit a PC WAD record".into());
            }
            overrides.push(WadSample {
                name: replacement.name.to_owned(),
                wav: parse_wave(replacement.wav_bytes)?,
            });
        }
        Ok(Self {
            descriptors,
            originals,
            overrides,
        })
    }

    pub fn resolve(
        &self,
        event: TimedSoundRequest,
        master_sound_word: u32,
    ) -> Option<ResolvedSound<'a>> {
        let name = self
            .descriptors
            .iter()
            .rev()
            .find(|row| row.id == event.request.id)?
            .name
            .as_str();
        let (sample, source) = if let Some(sample) = self
            .overrides
            .iter()
            .rev()
            .find(|sample| sample.name.eq_ignore_ascii_case(name))
        {
            (sample, SoundSource::Override)
        } else {
            (
                self.originals
                    .iter()
                    .find(|sample| sample.name.eq_ignore_ascii_case(name))?,
                SoundSource::OriginalWad,
            )
        };
        Some(ResolvedSound {
            frame: event.frame,
            request: event.request,
            name: name.to_owned(),
            pcm: sample.wav,
            source,
            direct_sound_volume: pc_direct_sound_volume(master_sound_word, event.request.volume),
            looped: name.starts_with("L_"),
        })
    }

    pub fn resolve_batch(
        &self,
        events: &[TimedSoundRequest],
        master_sound_word: u32,
    ) -> Vec<ResolvedSound<'a>> {
        events
            .iter()
            .filter_map(|&event| self.resolve(event, master_sound_word))
            .collect()
    }
}

/// Original actor callback 00410210. The input is actor +0x34 character type
/// and actor +0x1c flag word. It is bound to player attack frames at 0041a590.
pub fn player_attack_sound(character_type: i16, actor_flags: u32) -> Option<SoundRequest> {
    if actor_flags & 0x8000 != 0 {
        return None;
    }
    let (id, volume) = match character_type {
        0 | 2 => (0x31, 0x50),
        1 | 3 => (0x47, 0xa0),
        0x31 => (0xaa, 0xa0),
        _ => return None,
    };
    Some(SoundRequest {
        id,
        volume,
        pitch: 0x1800,
    })
}

/// Original actor callback 00410350. The flagged branch mutates player state;
/// callers must handle it separately and must not infer a sound request there.
pub fn generic_swoosh_sound(actor_flags: u32) -> Option<SoundRequest> {
    (actor_flags & 0x8000 == 0).then_some(SoundRequest {
        id: 0x16,
        volume: 0xff,
        pitch: 0x1800,
    })
}

/// 004103b0 -> 00408f00 for JUMP1's ordinary 0x1000 callback.
/// The caller handles the flagged 0x800/0x8000 branches separately.
pub fn player_jump_callback_sound(character_type: i16, pitch_word: u32) -> SoundRequest {
    let id = match character_type {
        0 | 0xe => 0x27,
        1 | 0xc | 0x1d | 0x1e | 0x26 => 0x3f,
        2 | 0x20 | 0x31 => 0x50,
        3 => 0x63,
        0x30 => 0xbe,
        _ => 0x50,
    };
    SoundRequest { id, volume: 0xff, pitch: 0x1800 - (pitch_word & 0xff) }
}

/// 004103b0 -> 00408fd0 when JUMP1's event also carries 0x800.
pub fn player_jump_flagged_callback_sound(character_type: i16, pitch_word: u32) -> SoundRequest {
    let id = match character_type {
        0 | 0xe => 0x28,
        1 | 3 | 0xc | 0x1d | 0x1e | 0x26 => 0x40,
        2 => 0x51,
        0x20 => 0xa6,
        0x31 => 0xae,
        0x30 => 0xc6,
        _ => 0x51,
    };
    SoundRequest { id, volume: 0xff, pitch: 0x1800 - (pitch_word & 0xff) }
}

/// Bounded 0044e970 frame-event dispatch for the unarmed first player.
/// 0041a590 binds these twelve Hawk slots to 00410210. See
/// PC_PLAYER_ANIMATION_CALLBACK_AUDIT.md for the executable table addresses
/// and flagged HAWK.ADT frames, including KICK2's event on frame 8.
/// Pass the actor's event word *before* advancing to the next ADT frame.
pub fn unarmed_player_frame_sound(
    animation_slot: i32,
    frame_events: i32,
    character_type: i16,
) -> Option<SoundRequest> {
    if frame_events & 0x1000 == 0
        || !matches!(animation_slot, 0 | 1 | 2 | 0x0b | 0x18 | 0x19
            | 0x1a | 0x1b | 0x1c | 0x22 | 0x9f | 0xa1)
    {
        return None;
    }
    player_attack_sound(character_type, frame_events as u32)
}

/// Bounded 0044e970 actor-contact sound branch for Hawk's PUNCH1/KICK1.
/// The caller must supply the verified 0043a720 result for that frame.
/// A result of one emits the voice sample; zero or other results do not.
pub fn hawk_unarmed_contact_sound(
    animation_slot: i32,
    frame_events: i32,
    contact_result: i32,
) -> Option<SoundRequest> {
    if contact_result != 1 {
        return None;
    }
    let id = match animation_slot {
        0 if frame_events & 4 != 0 => 0x22,    // HAWK_P1.WAV
        0x1a if frame_events & 8 != 0 => 0x25, // HAWK_K1.WAV
        _ => return None,
    };
    Some(SoundRequest {
        id,
        volume: 0xff,
        pitch: 0x1800,
    })
}

/// PC `0044e970` joint-event voice branches after `0043a720` returns one.
/// These rows are the exact character-type and normalized animation-slot
/// cases reached by the Stage 11 unarmed player paths. Type 4 has no voice
/// branch in the executable. Pass one joint bit per call; dispatch combined masks separately.
pub fn player_unarmed_contact_sound(
    character_type: i16,
    animation_slot: i32,
    frame_events: u32,
    contact_result: i32,
) -> Option<SoundRequest> {
    if contact_result != 1 {
        return None;
    }
    let id = if frame_events & 1 != 0 {
        match character_type { 0..=3 => 0x2c, _ => return None }
    } else if frame_events & 0x80 != 0 {
        match (character_type, animation_slot) {
            (0..=3, 0x28) => 0x2e,
            _ => return None,
        }
    } else if frame_events & 0x20 != 0 {
        match (character_type, animation_slot) {
            (0, 0x18) => 0x22,
            (1, 0x18) => 0x3a,
            (2, 0x18) => 0x4d,
            (2, 0x42) => 0x4e,
            (3, 0x18) => 0x5e,
            _ => return None,
        }
    } else if frame_events & 0x40 != 0 {
        match (character_type, animation_slot) {
            (0, 0x19) => 0x23,
            (1, 0x19) => 0x3b,
            (2, 0x19) | (2, 0x42) => 0x4e,
            (3, 0x19) => 0x5f,
            (3, 2) => 0x60,
            _ => return None,
        }
    } else if frame_events & 2 != 0 {
        match (character_type, animation_slot) {
            (0, 1) => 0x23, (0, 0x0b) => 0x2d,
            (0, 0x18) => 0x22, (0, 0x19) => 0x24,
            (1, 1) => 0x3b, (1, 0x0b) | (1, 0x18) => 0x3a,
            (1, 0x19) => 0x3c,
            (2, 1) | (2, 0x42) => 0x4e, (2, 0x0b) | (2, 0x18) => 0x4d,
            (2, 0x19) => 0x4f,
            (3, 1) | (3, 0x0f) => 0x5f, (3, 0x0b) | (3, 0x18) => 0x5e,
            (3, 0x19) => 0x60,
            _ => return None,
        }
    } else if frame_events & 4 != 0 {
        match (character_type, animation_slot) {
            (0, 0) => 0x22,
            (0, 2) => 0x24,
            (0, 0x19) => 0x23,
            (1, 0) | (1, 0x14) => 0x3a,
            (1, 2) => 0x3c,
            (1, 0x19) | (1, 0x15) => 0x3b,
            (2, 0) => 0x4d,
            (2, 2) => 0x4f,
            (2, 0x19) | (2, 0x42) => 0x4e,
            (3, 0) | (3, 0x0e) => 0x5e,
            (3, 2) => 0x60,
            (3, 0x19) => 0x5f,
            _ => return None,
        }
    } else if frame_events & 8 != 0 {
        match character_type {
            0 => {
                if animation_slot == 0x1a {
                    0x25
                } else {
                    0x26
                }
            }
            1 | 3 => 0x3d,
            2 => 0x25,
            _ => return None,
        }
    } else if frame_events & 0x10 != 0 {
        match character_type {
            0 | 2 => 0x26,
            1 | 3 => 0x3e,
            _ => return None,
        }
    } else {
        return None;
    };
    Some(SoundRequest {
        id,
        volume: 0xff,
        pitch: 0x1800,
    })
}

/// 00433780's active-actor `0x4000` frame event for the checked enemy
/// character types 5, 6, 7, 31, and 32. The caller must have passed that function's
/// alive and active gates. The RNG value is the original 00453610 result.
pub fn first_level_enemy_step_sound(
    character_type: i16,
    frame_events: u32,
    rng_value: u32,
) -> Option<SoundRequest> {
    if !matches!(character_type, 5..=7 | 31 | 32) || frame_events & 0x4000 == 0 {
        return None;
    }
    Some(SoundRequest {
        id: 0x35 + (rng_value & 3),
        volume: 0x60,
        pitch: 0x1800,
    })
}

/// PC `0044e970` player animation event `0x4000`. Character indices 0–3
/// select the four-sample family; the caller supplies the next `00453610`
/// word only after this event passes the active-player path.
pub fn player_step_sound(
    player_character: i32,
    frame_events: u32,
    rng_value: u32,
) -> Option<SoundRequest> {
    if frame_events & 0x4000 == 0 {
        return None;
    }
    let base = match player_character {
        0 => 0x35,
        1 | 3 => 0x49,
        2 => 0x58,
        _ => return None,
    };
    Some(SoundRequest {
        id: base + (rng_value & 3),
        volume: 0xff,
        pitch: 0x1800,
    })
}

/// Reproduces 00427ef0's ID-to-descriptor overwrite and first-level WAD
/// filename lookup; absent samples remain unresolved, as in 00428010.
pub fn first_level_sample<'a>(
    descriptors: &[SoundDescriptor],
    samples: &'a [WadSample<'a>],
    id: u32,
) -> Option<&'a WadSample<'a>> {
    let name = descriptors
        .iter()
        .rev()
        .find(|row| row.id == id)?
        .name
        .as_str();
    samples
        .iter()
        .find(|row| row.name.eq_ignore_ascii_case(name))
}
