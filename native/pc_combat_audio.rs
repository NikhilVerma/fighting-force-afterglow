//! Bounded PC first-wave combat sound selectors.
//!
//! Each word is one original `00453610` return, in callback order. Callers
//! own RNG and pass observed draws; this module neither advances a stream nor
//! chooses whether a contact happened.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CombatSoundRequest {
    pub id: u32,
    pub volume: u32,
    pub pitch: u32,
}

///00408a80 selects the holder's grab voice without drawing RNG.
pub fn actor_grab_voice(kind: i16) -> CombatSoundRequest {
    CombatSoundRequest {
        id: match kind {
            1 | 12 | 29 | 30 | 38 => 0x44,
            2 | 32 | 14 => 0x54,
            3 => 0x68,
            48 => 0xc4,
            49 => 0xb1,
            _ => 0x30,
        },
        volume: 0xff,
        pitch: if kind == 14 { 0x1700 } else { 0x1800 },
    }
}

/// One completed `00410510 -> 00408e30` request, retained with the actor
/// that dispatched the animation callback so the host can restore frame order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorReactionSoundEvent {
    pub actor_slot: usize,
    pub character_type: i16,
    pub pitch_word: u32,
}

/// `00433780` zero-health path: `00438ef0 -> 00408d10` draws these
/// words in volume, variant, pitch order before the actor's normal events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorDeathSoundEvent {
    pub actor_slot: usize,
    pub character_type: i16,
    pub volume_word: u32,
    pub variant_word: u32,
    pub pitch_word: u32,
}

/// `00408be0` for Hawk actor type zero, hit by a first-wave suit.
pub fn hawk_impact(pitch_word: u32, volume_word: u32) -> CombatSoundRequest {
    CombatSoundRequest {
        id: 0x29,
        volume: 0xff - (volume_word & 0x3f),
        pitch: 0x1740 + (pitch_word & 0xff),
    }
}

/// `00408d10` type-zero branch reached on Hawk's first lethal hit.
pub fn hawk_death(volume_word: u32, pitch_word: u32) -> CombatSoundRequest {
    CombatSoundRequest {
        id: 0x2b,
        volume: 0xc0 - (volume_word & 0x3f),
        pitch: 0x1740 + (pitch_word & 0xff),
    }
}

/// Selected player branches of PC `00408be0`. The caller must draw a
/// variant first for types 1, 3, and 4, then pitch and volume in that order.
pub fn selected_player_impact(
    kind: i16,
    variant: Option<u32>,
    pitch: u32,
    volume: u32,
) -> Result<CombatSoundRequest, String> {
    let id = match (kind, variant) {
        (0, None) => 0x29,
        (1, Some(word)) => 0x41 + (word & 1),
        (2, None) => 0x55,
        (3, Some(word)) => 100 + (word & 1),
        (4, Some(word)) => (9i32 + (word as i32) % 3) as u32,
        _ => {
            return Err(format!(
                "PC impact selector unexpected type {kind}/variant {variant:?}"
            ));
        }
    };
    Ok(CombatSoundRequest {
        id,
        volume: 0xff - (volume & 0x3f),
        pitch: 0x1740 + (pitch & 0xff),
    })
}

/// Selected player branches of PC `00408d10`. Type 4 draws a fallback
/// variant after volume; types 0..3 have fixed IDs.
pub fn selected_player_death(
    kind: i16,
    volume: u32,
    variant: Option<u32>,
    pitch: u32,
) -> Result<CombatSoundRequest, String> {
    let id = match (kind, variant) {
        (0, None) => 0x2b,
        (1, None) => 0x46,
        (2, None) => 0x53,
        (3, None) => 0x69,
        (4, Some(word)) => 0x0c + (word & 1),
        _ => {
            return Err(format!(
                "PC death selector unexpected type {kind}/variant {variant:?}"
            ));
        }
    };
    Ok(CombatSoundRequest {
        id,
        volume: 0xc0 - (volume & 0x3f),
        pitch: 0x1740 + (pitch & 0xff),
    })
}

/// Complete `00408e30` actor selector reached through `00410510`.
/// The PC branches on actor type, then consumes exactly one pitch word.
pub fn actor_reaction_sound(character_type: i16, pitch_word: u32) -> Option<CombatSoundRequest> {
    Some(CombatSoundRequest {
        id: match character_type {
            1 | 12 | 48 | 29 | 30 | 38 => 0x45,
            3 => 0x66,
            49 => 0xa9,
            14 => 0xd2,
            _ => 0x33,
        },
        volume: 0xff,
        pitch: 0x1800 - (pitch_word & 0xff),
    })
}

/// 00433780's 0x4000 animation event. Exactly one RNG word selects
/// the sample; EXC has a distinct family and louder source volume.
pub fn enemy_step_sound(character_type:i16, word:u32) -> CombatSoundRequest {
    let (base,volume)=if character_type==49 { (0x58,0xff) } else { (0x35,0x60) };
    CombatSoundRequest { id:base+(word&3),volume,pitch:0x1800 }
}

/// Verified player branches at00450875. Type4 retains a reused stack
/// local in the original and needs separate evidence before supporting it.
pub fn player_step_sound(character_type:i16, word:u32) -> Result<CombatSoundRequest,String> {
    let base=match character_type { 0=>0x35,1|3=>0x49,2=>0x58,
        other=>return Err(format!("unverified player step selector for type{other}")) };
    Ok(CombatSoundRequest { id:base+(word&3),volume:0xff,pitch:0x1800 })
}

/// `00408be0` fallback branch for first-wave suit types 5 through 7.
pub fn suit_impact(variant_word: u32, pitch_word: u32, volume_word: u32) -> CombatSoundRequest {
    CombatSoundRequest {
        id: (9i32 + (variant_word as i32) % 3) as u32,
        volume: 0xff - (volume_word & 0x3f),
        pitch: 0x1740 + (pitch_word & 0xff),
    }
}

/// Full PC `00408be0` victim selector. Fixed-ID types draw two words;
/// variable-ID types draw one extra word before pitch and volume.
pub fn actor_impact_sound(kind: i16, mut next_word: impl FnMut() -> u32) -> CombatSoundRequest {
    let id = match kind {
        0 => 0x29,
        1 | 0x0c | 0x1d | 0x1e | 0x26 => 0x41 + (next_word() & 1),
        2 | 0x31 => 0x55,
        3 => 100 + (next_word() & 1),
        0x30 => 0xbf + (next_word() & 1),
        0x20 => 0xa0,
        0x0e => 0xd1,
        _ => ((next_word() as i32) % 3 + 9) as u32,
    };
    let pitch = 0x1740 + (next_word() & 0xff);
    let volume = 0xff - (next_word() & 0x3f);
    CombatSoundRequest { id, volume, pitch }
}

/// `00408d10` fallback branch for first-wave suit types 5 through 7.
/// The PC draws volume, then variant, then pitch, in that order.
pub fn suit_death(volume_word: u32, variant_word: u32, pitch_word: u32) -> CombatSoundRequest {
    CombatSoundRequest {
        id: 0x0c + (variant_word & 1),
        volume: 0xc0 - (volume_word & 0x3f),
        pitch: 0x1740 + (pitch_word & 0xff),
    }
}

/// `00433780` first-wave suit voice after a successful unarmed contact.
pub fn suit_contact_voice(word: u32) -> CombatSoundRequest {
    actor_contact_voice(5, ||word)
}

/// 00433780 after a successful joint1..9 contact. Fixed EXC/Zeng
/// samples consume no RNG; other actors draw one signed sample variant.
pub fn actor_contact_voice(kind:i16, mut next_word:impl FnMut()->u32) -> CombatSoundRequest {
    let id=match kind {
        49=>0xb2,
        14=>0xd3,
        32=>(0x4di32+(next_word() as i32)%3) as u32,
        _=>(0x22i32+(next_word() as i32)%3) as u32,
    };
    CombatSoundRequest {
        id,
        volume: 0xff,
        pitch: 0x1800,
    }
}

///00409180: attacker-kind voice for a strong/lethal contact. Unmatched
///kinds return before453610, so they consume no random word.
pub fn actor_strong_hit_voice(kind:i16,mut next_word:impl FnMut()->u32)->Option<CombatSoundRequest>{
    let(id,base)=match kind{32|50=>(0xa4,0x1800),48=>(0xc3,0x1800),49=>(0xb0,0x1800),14=>(0xd0,0x1600),_=>return None};
    Some(CombatSoundRequest{id,volume:0xff,pitch:base-(next_word()&0xff)})
}

///00408F00/00408FD0 attack voices. These are distinct from the contact,
///reaction and strong-hit voice tables; exactly one453610 word is consumed
///by the caller whenever either original function is invoked.
pub fn actor_attack_voice(kind:i16,strong:bool,word:u32)->CombatSoundRequest{
    let id=if strong{match kind{
        1|3|12|29|30|38=>0x40,2|14=>0x51,48=>0xc6,32=>0xa6,49=>0xae,_=>0x28,
    }}else{match kind{
        1|12|29|30|38=>0x3f,2|14|32|49=>0x50,3=>0x63,48=>0xbe,_=>0x27,
    }};
    CombatSoundRequest{id,volume:0xff,pitch:0x1800-(word&0xff)}
}
///00410210's non8000 sound branch. Its8000 player-trail writes belong to
///the actor event host; this selector neither emits a trail nor draws RNG.
pub fn actor_light_swing_voice(kind:i16)->Option<CombatSoundRequest>{
    let(id,volume)=match kind{0|2=>(0x31,0x50),1|3=>(0x47,0xa0),49=>(0xaa,0xa0),_=>return None};
    Some(CombatSoundRequest{id,volume,pitch:0x1800})
}
