//! Vulkan close-player attack decision, recovered from PC 00402fc0.
//! Geometry queries and synchronous combat callees belong to the host.
#[derive(Clone, Copy)]
pub struct BossContactState {
    pub action: i32,
    pub height: i32,
    pub height_offset: i32,
    pub next_attack_tick: i32,
    pub flags: u32,
}
#[derive(Clone, Copy)]
pub struct PlayerContactState {
    pub present: bool,
    pub health: i16,
    pub action: i32,
    pub heading: i16,
    pub flags: u32,
    /// Actor +0xb0: 0044e970 draws the contact effect while +0xe8 bit0
    /// is set, then clears that bit when this deadline is strictly past.
    /// This field does not itself grant damage immunity.
    pub contact_effect_until: i32,
}
#[derive(Clone, Copy)]
pub struct ContactGeometry {
    pub distance: i32,
    pub bearing: i16,
}
#[derive(Debug, PartialEq, Eq)]
pub enum ContactRequest {
    Prepare { player: usize },
    SelectReaction { player: usize, action: i32 },
    Damage { player: usize, amount: i32 },
    Sound { id: i32, volume: i32, pitch: i32 },
    FinishAttack,
}
/// The caller supplies players in original slot order. Requests execute
/// synchronously; the reaction/damage host must not defer their side effects.
pub fn update(
    boss: &mut BossContactState,
    players: &mut [PlayerContactState],
    now: i32,
    mut geometry: impl FnMut(usize) -> ContactGeometry,
    mut emit: impl FnMut(ContactRequest),
) {
    let result: Result<(), std::convert::Infallible> = try_update(
        boss,
        players,
        now,
        |slot| Ok(geometry(slot)),
        |request| {
            emit(request);
            Ok(())
        },
    );
    match result {
        Ok(()) => {}
        Err(never) => match never {},
    }
}

/// Fallible synchronous services stop the scan at the failing boundary;
/// earlier effects remain applied, just as an already executed callback.
pub fn try_update<E>(
    boss: &mut BossContactState,
    players: &mut [PlayerContactState],
    now: i32,
    mut geometry: impl FnMut(usize) -> Result<ContactGeometry, E>,
    mut emit: impl FnMut(ContactRequest) -> Result<(), E>,
) -> Result<(), E> {
    if boss.height.wrapping_add(boss.height_offset) < -0x1000000
        || matches!(boss.action, 0x112..=0x114)
    {
        return Ok(());
    }
    let mut attacked = false;
    for (slot, player) in players.iter_mut().enumerate() {
        if !player.present || player.health <= 0 {
            continue;
        }
        let contact = geometry(slot)?;
        if contact.distance < 0x500 && boss.next_attack_tick < now.wrapping_add(20) {
            boss.flags |= 1;
        }
        if contact.distance >= 0x1c0
            || matches!(player.action, 0x93 | 0x94 | 0xfc | 0xfb)
            || boss.next_attack_tick > now
        {
            continue;
        }
        emit(ContactRequest::Prepare { player: slot })?;
        emit(ContactRequest::SelectReaction {
            player: slot,
            action: 0xfb,
        })?;
        player.heading = (contact.bearing >> 5) ^ 0x400;
        emit(ContactRequest::Damage {
            player: slot,
            amount: 20,
        })?;
        emit(ContactRequest::Sound {
            id: 0xba,
            volume: 255,
            pitch: 0x1800,
        })?;
        player.flags |= 1;
        player.contact_effect_until = now.wrapping_add(20);
        attacked = true;
    }
    // Source updates the boss cooldown after the scan: both players can be hit.
    if attacked {
        boss.next_attack_tick = now.wrapping_add(80);
        emit(ContactRequest::FinishAttack)?;
    }
    Ok(())
}

/// Joint/descriptor/mask rows read by 0041c930 at004675b8. File layout is
/// confined here; native gameplay supplies posed joints and typed flags.
#[derive(Clone, Copy, Debug)]
pub struct ContactPattern {
    pub first_joint: i32,
    pub second_joint: i32,
    pub descriptor: i16,
    pub joint_mask: u32,
}
pub fn contact_patterns(exe: &[u8]) -> Result<[ContactPattern; 16], String> {
    read_patterns(exe, 0x004675b8)
}
pub fn electrical_patterns(exe: &[u8]) -> Result<[ContactPattern; 16], String> {
    read_patterns(exe, 0x004674b8)
}
fn read_patterns(exe: &[u8], address: u32) -> Result<[ContactPattern; 16], String> {
    let at = crate::pc_level_data::pe_offset(exe, address)?;
    let bytes = exe
        .get(at..at + 256)
        .ok_or("short Vulkan contact pattern table")?;
    Ok(std::array::from_fn(|i| {
        let row = &bytes[i * 16..i * 16 + 16];
        let word = |offset| i32::from_le_bytes(row[offset..offset + 4].try_into().unwrap());
        ContactPattern {
            first_joint: word(0),
            second_joint: word(4),
            descriptor: word(8) as i16,
            joint_mask: word(12) as u32,
        }
    }))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContactEffects {
    pub line: Option<usize>,
    pub smoke: Option<usize>,
}
/// Source0041c930. Joint callback order is boss then player. Line exhaustion
/// does not prevent joint-mask writes or the separate smoke attempt. The
/// smoke allocator consumes its variant word only after finding a free slot.
pub fn prepare_contact(
    patterns: &[ContactPattern; 16],
    pool: &mut crate::pc_line_effect::EffectPool,
    mode_flags: [u32; 2],
    joint_masks: &mut [u32; 2],
    mut random: impl FnMut() -> u32,
    mut joint: impl FnMut(usize, i32) -> Result<[i32; 3], String>,
) -> Result<Option<ContactEffects>, String> {
    if (mode_flags[0] | mode_flags[1]) & 2 != 0 {
        return Ok(None);
    }
    let pattern = patterns[(random() & 15) as usize];
    let start = joint(0, pattern.first_joint)?;
    let end = joint(1, pattern.second_joint)?;
    let line = crate::pc_line_effect::spawn(
        pool,
        crate::pc_line_effect::LineEffect {
            descriptor: pattern.descriptor,
            start,
            end,
            render_word: 0x02000200,
            color: 0x028090f0,
        },
    );
    joint_masks[0] |= pattern.joint_mask;
    joint_masks[1] |= pattern.joint_mask;
    let smoke = crate::pc_prop_motion::allocate_smoke(
        pool,
        crate::pc_prop_motion::SmokeEffect {
            model: 0x367,
            position: end,
            variant_base: 0,
        },
        |_| random(),
    );
    Ok(Some(ContactEffects { line, smoke }))
}

///0041c800 joins two joints on the same actor. One RNG draw is required even
/// when the pool is full; suppression bit2 prevents all work. There is no
/// smoke allocation here, unlike the cross-actor0041c930 preparation.
pub fn electrical_effect(
    patterns: &[ContactPattern; 16], pool: &mut crate::pc_line_effect::EffectPool,
    flags: u32, joint_mask: &mut u32, random: impl FnOnce() -> u32,
    mut joint: impl FnMut(i32) -> Result<[i32; 3], String>,
) -> Result<Option<usize>, String> {
    if flags & 2 != 0 { return Ok(None); }
    let pattern = patterns[(random() & 15) as usize];
    let start = joint(pattern.first_joint)?;
    let end = joint(pattern.second_joint)?;
    let line = crate::pc_line_effect::spawn(pool, crate::pc_line_effect::LineEffect {
        descriptor: pattern.descriptor, start, end, render_word: 0x02000200, color: 0x00c0c0c0,
    });
    *joint_mask |= pattern.joint_mask;
    Ok(line)
}
