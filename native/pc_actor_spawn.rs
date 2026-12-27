//! PC enemy actor allocation, bounded at the first animation selection call.
//!
//! Translated from FFORCE.EXE 0042cab0. The first-level wave interpreter
//! (0042cce0) supplies the seven allocator arguments. Character data pointer
//! and its byte-6 stat come from the PC character descriptor table.

pub const ACTOR_BYTES: usize = 0xf4;
pub const ENEMY_SLOTS: usize = 6; // actor indices 2..7

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpawnArguments {
    pub character_type: i32,
    pub x_fixed: i32,
    pub z_fixed: i32,
    pub heading: i16,
    pub byte_75: u8,
    pub short_50: i16,
    pub field_08: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharacterDescriptor {
    /// PC 0046bcc8[type] at runtime.
    pub pointer: u32,
    /// Byte at descriptor +6; determines three initial health fields.
    pub stat_byte_6: u8,
    /// PC 00c79780[type], passed to animation selection.
    pub animation_table: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitialAnimation {
    None,
    Slot { table: u32, slot: i32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Allocation {
    pub actor_index: usize,
    pub initial_animation: InitialAnimation,
}

fn put_i16(actor: &mut [u8; ACTOR_BYTES], offset: usize, value: i16) {
    actor[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn put_i32(actor: &mut [u8; ACTOR_BYTES], offset: usize, value: i32) {
    actor[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn put_u32(actor: &mut [u8; ACTOR_BYTES], offset: usize, value: u32) {
    actor[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

pub fn character_type(actor: &[u8; ACTOR_BYTES]) -> i16 {
    i16::from_le_bytes([actor[0x34], actor[0x35]])
}

/// The actor's fallback and movement action slots at `0046bda0[type]`.
/// `0042cab0` stores these at `+0xc8/+0xcc`, and `0044e7f0` uses the
/// fallback slot when deciding whether a target can be grabbed.
pub fn default_action_slots(exe: &[u8], kind: i16) -> Result<[i32; 2], String> {
    let kind = u32::try_from(kind).map_err(|_| "negative PC actor type")?;
    let row = 0x0046_bda0u32
        .checked_add(kind.checked_mul(8).ok_or("PC actor type table overflow")?)
        .ok_or("PC actor type table overflow")?;
    let mut slots = [0; 2];
    for (index, slot) in slots.iter_mut().enumerate() {
        let at = crate::pc_level_data::pe_offset(exe, row + index as u32 * 4)?;
        let bytes = exe.get(at..at + 4).ok_or("short PC actor action descriptor")?;
        *slot = i32::from_le_bytes(bytes.try_into().unwrap());
    }
    Ok(slots)
}

/// Finish the two descriptor slot words that PC `0042cab0` writes after its
/// first animation request. Stage 11 also uses this descriptor pair for
/// type 31, which has its own animation table.
pub fn finish_first_wave_slots(exe: &[u8], actor: &mut [u8; ACTOR_BYTES]) -> Result<(), String> {
    let kind = character_type(actor);
    if !matches!(kind, 5..=7 | 31) {
        return Err("actor type has no checked stage-11 descriptor slots".into());
    }
    let row = 0x0046_bda0 + (kind as u32) * 8;
    for (offset, address) in [(0xc8, row), (0xcc, row + 4)] {
        let at = crate::pc_level_data::pe_offset(exe, address)?;
        let value = exe.get(at..at + 4).ok_or("short PC suit slot descriptor")?;
        actor[offset..offset + 4].copy_from_slice(value);
    }
    Ok(())
}

/// Runs 0042cab0 through the first animation call. The returned slot is the
/// same actor index used by the original, or None if all six slots are busy.
/// Later initialization by 00437a60, 004378b0 and the wave interpreter is
/// deliberately separate.
pub fn allocate_prefix(
    actors: &mut [[u8; ACTOR_BYTES]; ENEMY_SLOTS],
    args: SpawnArguments,
    descriptor: CharacterDescriptor,
) -> Option<Allocation> {
    for (local_index, actor) in actors.iter_mut().enumerate() {
        if character_type(actor) != -1 {
            continue;
        }
        actor.fill(0);
        actor[0x7a] = 0xff;
        actor[0x78] = 0xff;
        put_i32(actor, 0xac, -1);
        actor[0x7d] = 0xff;
        actor[0x7e] = 0xff;
        put_i16(actor, 0x34, args.character_type as i16);
        put_u32(actor, 0xb4, descriptor.pointer);
        let stat = i16::from(descriptor.stat_byte_6) * 8;
        put_i16(actor, 0x44, stat);
        put_i16(actor, 0x48, stat);
        put_i16(actor, 0x42, stat - 4);
        put_i16(actor, 0x50, args.short_50);
        put_i16(actor, 0x38, args.heading);
        put_i32(actor, 0x28, args.x_fixed);
        actor[0x75] = args.byte_75;
        put_i32(actor, 0x30, args.z_fixed);
        put_i32(actor, 0x08, args.field_08);
        put_i16(actor, 0x58, -1);
        let initial_animation = match args.character_type {
            0x11 => {
                put_i32(actor, 0x0c, -1);
                put_i32(actor, 0x04, -1);
                InitialAnimation::None
            }
            0x33 => InitialAnimation::Slot {
                table: descriptor.animation_table,
                slot: 0x115,
            },
            _ => InitialAnimation::Slot {
                table: descriptor.animation_table,
                slot: 0x45,
            },
        };
        return Some(Allocation {
            actor_index: local_index + 2,
            initial_animation,
        });
    }
    None
}

/// Actor animation request state read by 0042d970. Optional item IDs stand
/// for the item record IDs addressed through actor bytes +0x7d and +0x7e.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnimationRequest {
    pub character_type: i16,
    pub primary_item_id: Option<i32>,
    pub secondary_item_id: Option<i32>,
    pub current_slot: i32,
    pub current_frame: i32,
    pub base_slot: i32,
    pub alternate_slot: i32,
    pub turn_lock_kind: i32,
    pub turn_lock_expiry: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnimationDecision {
    /// None means 0042d970 returns without calling 00437a60.
    pub selected_slot: Option<i32>,
    pub turn_lock_kind: i32,
    pub turn_lock_expiry: i32,
}

///PC42DD40 actor normalization. This is distinct from player44E2A0:
///e.g player47/4E remain unchanged here, while4C uses actual actor+C8.
pub fn normalize_action_slot(slot: i32, base: i32, alternate: i32) -> i32 {
    match slot {
        0x4f | 0x50 | 0x51 | 0x46 | 0x49 | 0x4a | 0x4c => base,
        0x55 | 0x53 => alternate,
        0x64 | 0x66 => 0x62,
        0x69 | 0x6b => 0x67,
        0x73 | 0x75 => 0x71,
        0x6e | 0x70 => 0x6c,
        0xa1 => 0x9f,
        0xa2 => 0xa0,
        0x3d => 0x39,
        0x3f => 0x3b,
        0x40 => 0x3c,
        0x3e => 0x3a,
        0x31 => 0x24,
        _ => slot,
    }
}

/// 0042d970 through its call to 00437a60. `has_clip(slot)` is the exact
/// nonzero check of 00437b80 against the actor's animation-slot pointer table.
pub fn decide_animation<F: Fn(i32) -> bool>(
    state: AnimationRequest,
    requested_slot: i32,
    clock: i32,
    has_clip: F,
) -> AnimationDecision {
    let mut slot = requested_slot;
    let mut lock_kind = state.turn_lock_kind;
    let mut lock_expiry = state.turn_lock_expiry;
    if matches!(slot, 0x71 | 0x75) && lock_kind == 0x6c && clock < lock_expiry {
        slot = state.base_slot;
    }
    if matches!(slot, 0x6c | 0x70) && lock_kind == 0x71 && clock < lock_expiry {
        slot = state.base_slot;
    }
    if state.character_type == 0xc && slot == 0x24 {
        slot = 0x31;
    }
    if let Some(item) = state.secondary_item_id {
        if !(499..=503).contains(&item) {
            if matches!(item, 0x1dd | 0x1eb | 0x1ed) {
                if slot == state.base_slot && has_clip(0x50) {
                    slot = 0x50;
                }
            } else if item == 0x1ea {
                if slot == state.base_slot && has_clip(0x51) {
                    slot = 0x51;
                }
            } else if matches!(item, 0x1fd | 0x1fb | 0x1fc | 0x1fa) {
                if slot == state.base_slot && has_clip(0x4c) {
                    slot = 0x4c;
                }
            } else if item > 0x209 {
                for (source, target) in [
                    (state.base_slot, 0x46),
                    (state.alternate_slot, 0x55),
                    (0x57, 0x55),
                    (0x62, 0x66),
                    (0x67, 0x6b),
                    (0x71, 0x75),
                    (0x6c, 0x70),
                    (0x9f, 0xa1),
                    (0xa0, 0xa2),
                ] {
                    if slot == source && has_clip(target) {
                        slot = target;
                    }
                }
            }
        } else if slot == state.base_slot && has_clip(0x4f) {
            slot = 0x4f;
        }
    }
    if state.primary_item_id.is_some() {
        for (source, target) in [
            (state.base_slot, 0x49),
            (state.alternate_slot, 0x53),
            (0x57, 0x53),
            (0x62, 0x64),
            (0x67, 0x69),
            (0x71, 0x73),
            (0x6c, 0x6e),
        ] {
            if slot == source && has_clip(target) {
                slot = target;
            }
        }
    }
    if slot == 0x57 && !has_clip(0x57) {
        slot = state.alternate_slot;
    }
    if matches!(slot, 0x71 | 0x75) {
        lock_kind = 0x71;
        lock_expiry = clock.wrapping_add(0x78);
    }
    if matches!(slot, 0x6c | 0x70) {
        lock_kind = 0x6c;
        lock_expiry = clock.wrapping_add(0x78);
    }
    let selected_slot = if state.current_slot == slot
        && normalize_action_slot(state.current_slot, state.base_slot, state.alternate_slot)
            == state.base_slot
        && state.current_frame != -1
    {
        None
    } else {
        Some(slot)
    };
    AnimationDecision {
        selected_slot,
        turn_lock_kind: lock_kind,
        turn_lock_expiry: lock_expiry,
    }
}

/// The item-free path after 0042cab0 returns to 0042cce0. These six words
/// follow the allocator's first six data words in each PC spawn record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PostSpawnWords(pub [i16; 6]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PostSpawnResult {
    /// Final requested clip, or None for the `-1` sentinel actor branch.
    pub requested_animation: Option<i32>,
}

pub fn apply_item_free_stage_tail(
    actor: &mut [u8; ACTOR_BYTES],
    words: PostSpawnWords,
    player_count: i32,
) -> Result<PostSpawnResult, String> {
    let [mode, target_player, profile, primary_item, secondary_item, animation] = words.0;
    if primary_item != -1 || secondary_item != -1 {
        return Err("item-bearing stage spawn needs the 00431290 item path".into());
    }
    let character = character_type(actor);
    let behavior_table = match character {
        0x1c => 0x00c6_f4e0,
        0x20 => 0x00c7_0f20,
        0x30 => 0x00c6_3ea0,
        0x32 => 0x00c6_d340,
        _ => 0x00c7_13c0,
    };
    put_u32(actor, 0xa0, behavior_table);
    let mut owner = i32::from(target_player);
    let mut mode = i32::from(mode);
    if matches!(mode, 1 | 2) && player_count <= owner {
        mode = 2;
        owner = player_count - 1;
    }
    put_i32(actor, 0xa4, mode);
    put_i32(actor, 0xa8, owner);
    put_i32(actor, 0xb8, i32::from(profile));
    put_i32(actor, 0xbc, 0);
    actor[0x7e] = 0xff;
    actor[0x7d] = 0xff;
    if animation == -1 {
        put_i32(actor, 0, 0);
        put_i32(actor, 0x0c, -1);
        put_i32(actor, 0x04, -1);
    }
    Ok(PostSpawnResult {
        requested_animation: (animation != -1).then_some(i32::from(animation)),
    })
}
