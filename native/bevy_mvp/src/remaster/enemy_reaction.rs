//! Suit hit and low-health animation state from PC 00439a60 and 004359c0.
use super::hit_reaction::relative_attack_bearing;
use bevy::prelude::*;
use crate::reaction_progress::ReactionProgress;

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EnemyReactionClip {
    HitRear,
    HitFront,
    DizzyHitFront,
    DizzyHitBack,
    Dizzy,
    DizzyFall,
    DizzyStand,
    DizzyGetUp,
    FallRear,
    FallFront,
    GroundRear,
    GroundFront,
    GetUpRear,
    GetUpFront,
    GetUpRearAlternate,
    ShotOne,
    ShotTwo,
    ShotDead,
    Null86,
    Null87,
    Null88,
    NullHitFrontAlternate99,
    MountedHit,
    HeldPunchHit,
    HandHitRear,
    HandHitFront,
    TossHitRear,
    TossHitFront,
    GroundHitRear,
    GroundHitFront,
}

impl EnemyReactionClip {
    /// Animation-table slot used by the PC actor selectors and callbacks.
    pub fn source_slot(self) -> i32 {
        match self {
            Self::HitRear => 0x85,
            Self::HitFront => 0x98,
            Self::NullHitFrontAlternate99 => 0x99,
            Self::DizzyHitFront => 0xea,
            Self::DizzyHitBack => 0xeb,
            Self::Dizzy => 0xec,
            Self::DizzyFall => 0xed,
            Self::DizzyStand => 0xee,
            Self::DizzyGetUp => 0xef,
            Self::FallRear => 0x93,
            Self::FallFront => 0x9a,
            Self::GroundRear => 0xfc,
            Self::GroundFront => 0xfd,
            Self::GetUpRear => 0x95,
            Self::GetUpFront => 0x96,
            Self::GetUpRearAlternate => 0x97,
            Self::ShotOne => 0xf9,
            Self::ShotTwo => 0xfa,
            Self::ShotDead => 0xfb,
            Self::Null86 => 0x86,
            Self::Null87 => 0x87,
            Self::Null88 => 0x88,
            Self::MountedHit => 0x119,
            Self::HeldPunchHit=>0x8b,
            Self::HandHitRear=>0x91,
            Self::HandHitFront=>0x92,
            Self::TossHitRear=>0x8f,
            Self::TossHitFront=>0x90,
            Self::GroundHitRear=>0x9b,
            Self::GroundHitFront=>0x9c,
        }
    }

    pub const ALL: [Self; 30] = [
        Self::HitRear,
        Self::HitFront,
        Self::DizzyHitFront,
        Self::DizzyHitBack,
        Self::Dizzy,
        Self::DizzyFall,
        Self::DizzyStand,
        Self::DizzyGetUp,
        Self::FallRear,
        Self::FallFront,
        Self::GroundRear,
        Self::GroundFront,
        Self::GetUpRear,
        Self::GetUpFront,
        Self::GetUpRearAlternate,
        Self::ShotOne,
        Self::ShotTwo,
        Self::ShotDead,
        Self::Null86,
        Self::Null87,
        Self::Null88,
        Self::NullHitFrontAlternate99,
        Self::MountedHit,
        Self::HeldPunchHit,Self::HandHitRear,Self::HandHitFront,
        Self::TossHitRear,Self::TossHitFront,Self::GroundHitRear,Self::GroundHitFront,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::HitRear => "HIT1A",
            Self::HitFront => "HIT2A",
            Self::NullHitFrontAlternate99 => "HIT2B",
            Self::DizzyHitFront => "HIT2DIZF",
            Self::DizzyHitBack => "HIT2DIZB",
            Self::Dizzy => "DIZZY",
            Self::DizzyFall => "DIZFALL",
            Self::DizzyStand => "STBY9",
            Self::DizzyGetUp => "GETUPDIZ",
            Self::FallRear => "FALL1",
            Self::FallFront => "FALL2",
            Self::GroundRear => "FSTBY",
            Self::GroundFront => "FDSBY",
            // GENMALE.ADT binds both slots 0x95 and 0x97 to GETUP1.
            Self::GetUpRear | Self::GetUpRearAlternate => "GETUP1",
            Self::GetUpFront => "GETUP2",
            Self::ShotOne => "SHOT1",
            Self::ShotTwo => "SHOT2",
            Self::ShotDead => "SHTDEAD",
            Self::MountedHit => "RHIT",
            //Bound names come from the actual bank; these are diagnostics.
            Self::HeldPunchHit=>"HIT4",
            Self::HandHitRear=>"HIT16A",Self::HandHitFront=>"HIT16B",
            Self::TossHitRear=>"HIT14A",Self::TossHitFront=>"HIT14B",
            Self::GroundHitRear=>"HIT5",Self::GroundHitFront=>"HIT15",
            Self::Null86 => "NULL86",
            Self::Null87 => "NULL87",
            Self::Null88 => "NULL88",
        }
    }

    pub fn from_contact_slot(slot:i32)->Result<Self,String>{
        Self::ALL.into_iter().find(|clip|clip.source_slot()==slot)
            .ok_or_else(||format!("unrepresented source contact response {slot:#x}"))
    }

    /// PC 00438950 selects one of slots 0x85..0x88 from the shared RNG.
    pub fn from_separation_word(word: u32) -> Self {
        match word & 3 {
            0 => Self::HitRear,
            1 => Self::Null86,
            2 => Self::Null87,
            _ => Self::Null88,
        }
    }

    pub fn is_light_hit(self) -> bool {
        matches!(self, Self::HitRear | Self::HitFront | Self::NullHitFrontAlternate99
            | Self::Null86 | Self::Null87 | Self::Null88)
    }

    pub fn is_null(self) -> bool {
        matches!(self, Self::NullHitFrontAlternate99 | Self::Null86 | Self::Null87 | Self::Null88)
    }

    /// 0044e970 selects low attack 0x1c for these nearby action slots.
    pub fn is_low_target(self) -> bool {
        matches!(
            self,
            Self::GroundRear | Self::GroundFront | Self::DizzyFall | Self::DizzyStand | Self::DizzyGetUp
        )
    }

    /// 00438950 suppresses another overlap choice only for slots 0x85..0x88.
    pub fn blocks_falling_impact(self) -> bool {
        matches!(self, Self::HitRear | Self::Null86 | Self::Null87 | Self::Null88)
    }
}

#[derive(Component, Clone, Copy, Debug)]
pub struct EnemyReaction {
    pub clip: EnemyReactionClip,
    ///Optional native attribution metadata. Fighter.last_damage_from alone
    ///owns source81; selection-only callbacks need no attacker entity.
    pub owner: Option<Entity>,
    /// Single bound/null clock; null selections have no decoded pose cursor.
    pub progress: ReactionProgress,
    pub entered_tick: u64,
    pub recovery_at: Option<u64>,
    /// Actor +2c retained after bike unlink until00434990 exhausts RHIT.
    pub dismounted_height: Option<f32>,
}

impl EnemyReaction {
    /// Resolve the actual bank entry only when a selection is accepted.
    pub fn resolve_selection_binding(&mut self, bound: bool) {
        self.progress = ReactionProgress::for_binding(bound);
    }
    pub fn source_height(&self) -> i32 {
        self.dismounted_height.map_or(0,|height|(-height*256.0*65536.0).round() as i32)
    }
    pub fn new(clip: EnemyReactionClip, owner: Entity, tick: u64, bound: bool) -> Self {
        Self::with_owner(clip,Some(owner),tick,bound)
    }
    pub fn with_owner(clip:EnemyReactionClip,owner:Option<Entity>,tick:u64,bound:bool)->Self{
        Self {
            clip,
            owner,
            progress: ReactionProgress::for_binding(bound),
            entered_tick: tick,
            recovery_at: None,
            dismounted_height: None,
        }
    }

    pub fn select(&mut self, clip: EnemyReactionClip, tick: u64, bound: bool) {
        if self.clip == EnemyReactionClip::MountedHit && clip == EnemyReactionClip::GroundRear {
            self.dismounted_height = None;
        }
        self.clip = clip;
        self.resolve_selection_binding(bound);
        self.entered_tick = tick;
    }
}

/// PC 00439a60 checks accumulated damage before the low-health pair.
/// Stage 11's first-wave suits are unarmed and bind both dizzy clips.
pub fn choose_unarmed(
    victim_position: Vec2,
    heading: u16,
    attacker_position: Vec2,
    health: i16,
    hit_total: i16,
) -> EnemyReactionClip {
    let rear = relative_attack_bearing(victim_position, heading, attacker_position) < 0;
    if hit_total >= 0x31 {
        if rear {
            EnemyReactionClip::FallRear
        } else {
            EnemyReactionClip::FallFront
        }
    } else if health < 0x20 && hit_total > 1 {
        if rear {
            EnemyReactionClip::DizzyHitFront
        } else {
            EnemyReactionClip::DizzyHitBack
        }
    } else if rear {
        EnemyReactionClip::HitRear
    } else {
        EnemyReactionClip::HitFront
    }
}

/// PC 00439a60 selects the death fall after applying damage, including a
/// guarded contact. This branch precedes the guarded-hit early return.
pub fn death_fall(
    victim_position: Vec2,
    heading: u16,
    attacker_position: Vec2,
) -> EnemyReactionClip {
    if relative_attack_bearing(victim_position, heading, attacker_position) < 0 {
        EnemyReactionClip::FallRear
    } else {
        EnemyReactionClip::FallFront
    }
}

///00440d40 increments the source stage clock before actor callbacks;
///the native wave scheduler increments completed ticks after them.
pub fn callback_clock(completed_ticks:u64) -> u64 { completed_ticks + 1 }

///00434c80 waits while globalclock<B0, independently of animation length.
pub fn recovery_due(completed_ticks:u64,deadline:u64) -> bool {
    callback_clock(completed_ticks)>=deadline
}

/// PC 004359c0 scales the recovery delay by missing health.
pub fn recovery_deadline(tick: u64, health: i32, maximum: i32, factor: u8) -> Option<u64> {
    if maximum <= 0 {
        return None;
    }
    let missing = maximum.saturating_sub(health);
    Some(tick + u64::try_from(missing * i32::from(factor) / maximum + 1).ok()?)
}



#[path = "actor_link_checkpoint.rs"]
mod checkpoint;
pub(crate) use checkpoint::{EnemyReactionSnapshot, PendingNpcReactionSnapshot, MountedRiderSnapshot, BikeActorSnapshot};
