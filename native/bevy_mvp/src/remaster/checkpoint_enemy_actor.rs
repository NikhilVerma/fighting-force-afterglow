//! Complete mutable enemy decision/action values. Content banks stay outside.
use super::*;
use super::enemy_fire::{ItemThrowStyle, WeaponPhase};
use crate::enemy_pickup::{PickupKind, PickupPhase};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

fn required_option<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
mod index {
    use serde::{Deserialize, Deserializer, Serializer};
    pub(super) fn serialize<S: Serializer>(value: &usize, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u64(u64::try_from(*value).map_err(serde::ser::Error::custom)?)
    }
    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<usize, D::Error> {
        usize::try_from(u64::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}
mod profile_indices {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub(super) fn serialize<S: Serializer>(value: &[usize; 5], s: S) -> Result<S::Ok, S::Error> {
        let mut words = [0u64; 5];
        for (to, from) in words.iter_mut().zip(value) {
            *to = u64::try_from(*from).map_err(serde::ser::Error::custom)?;
        }
        words.serialize(s)
    }
    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[usize; 5], D::Error> {
        let words = <[u64; 5]>::deserialize(d)?;
        let mut result = [0usize; 5];
        for (to, from) in result.iter_mut().zip(words) {
            *to = usize::try_from(from).map_err(serde::de::Error::custom)?;
        }
        Ok(result)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "EnemyKind", rename_all = "snake_case", deny_unknown_fields)]
enum KindValue {
    Street,
    Vehicle,
    Boss,
}
impl Serialize for EnemyKind {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        KindValue::serialize(self, s)
    }
}
impl<'de> Deserialize<'de> for EnemyKind {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        KindValue::deserialize(d)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "ClaimMode", rename_all = "snake_case", deny_unknown_fields)]
enum ClaimValue {
    Unassigned,
    Primary,
    Secondary,
}
impl Serialize for ClaimMode {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        ClaimValue::serialize(self, s)
    }
}
impl<'de> Deserialize<'de> for ClaimMode {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        ClaimValue::deserialize(d)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "EnemyMotion", rename_all = "snake_case", deny_unknown_fields)]
enum MotionValue {
    Stand,
    Run,
    Walk,
    StepLeft,
    StepRight,
    StepBack,
    BlockIn,
    BlockHit,
    BlockHold,
    BlockOut,
    CounterAttack,
    CounterGrab,
    CounterKick,
}
impl Serialize for EnemyMotion {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        MotionValue::serialize(self, s)
    }
}
impl<'de> Deserialize<'de> for EnemyMotion {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        MotionValue::deserialize(d)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(
    remote = "EnemyIdleClip",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum IdleValue {
    Unarmed,
    Gun,
    Bat,
    Sword,
}
impl Serialize for EnemyIdleClip {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        IdleValue::serialize(self, s)
    }
}
impl<'de> Deserialize<'de> for EnemyIdleClip {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        IdleValue::deserialize(d)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(
    remote = "EnemyAttackCompletion",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum CompletionValue {
    GetUpRear,
    CloseCombat,
    Navigation,
}
impl Serialize for EnemyAttackCompletion {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        CompletionValue::serialize(self, s)
    }
}
impl<'de> Deserialize<'de> for EnemyAttackCompletion {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        CompletionValue::deserialize(d)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "PickupKind", rename_all = "snake_case", deny_unknown_fields)]
enum PickupKindValue {
    OneHanded,
    Bulky,
    Launcher,
    HeavyGun,
}
impl Serialize for PickupKind {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        PickupKindValue::serialize(self, s)
    }
}
impl<'de> Deserialize<'de> for PickupKind {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        PickupKindValue::deserialize(d)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "PickupPhase", rename_all = "snake_case", deny_unknown_fields)]
enum PickupPhaseValue {
    Reach(PickupKind),
    Lift(PickupKind),
    CockFirst,
    CockSecond,
}
impl Serialize for PickupPhase {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        PickupPhaseValue::serialize(self, s)
    }
}
impl<'de> Deserialize<'de> for PickupPhase {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        PickupPhaseValue::deserialize(d)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(
    remote = "ItemThrowStyle",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum ThrowStyleValue {
    Light,
    Heavy,
}
impl Serialize for ItemThrowStyle {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        ThrowStyleValue::serialize(self, s)
    }
}
impl<'de> Deserialize<'de> for ItemThrowStyle {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        ThrowStyleValue::deserialize(d)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "EnemyTarget", rename_all = "snake_case", deny_unknown_fields)]
enum TargetValue {
    Player(u8),
    Item(#[serde(with = "index")] usize),
}
impl Serialize for EnemyTarget {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        TargetValue::serialize(self, s)
    }
}
impl<'de> Deserialize<'de> for EnemyTarget {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        TargetValue::deserialize(d)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "WeaponPhase", rename_all = "snake_case", deny_unknown_fields)]
enum WeaponValue {
    GunIn {
        #[serde(with = "index")]
        frame: usize,
    },
    Shoot {
        #[serde(with = "index")]
        frame: usize,
    },
    ThrowWindup {
        style: ItemThrowStyle,
        #[serde(with = "index")]
        frame: usize,
    },
    ThrowFollowup {
        style: ItemThrowStyle,
        #[serde(with = "index")]
        frame: usize,
    },
    Immediate {
        slot: u16,
        #[serde(with = "index")]
        frame: usize,
    },
}
impl Serialize for WeaponPhase {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        WeaponValue::serialize(self, s)
    }
}
impl<'de> Deserialize<'de> for WeaponPhase {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        WeaponValue::deserialize(d)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "RootStep", deny_unknown_fields)]
struct RootValue {
    lateral: i32,
    forward: i32,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "EnemyPickupAction", deny_unknown_fields)]
struct PickupValue {
    phase: PickupPhase,
    #[serde(with = "index")]
    item_slot: usize,
    #[serde(with = "index")]
    frame: usize,
}
impl Serialize for EnemyPickupAction {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        PickupValue::serialize(self, s)
    }
}
impl<'de> Deserialize<'de> for EnemyPickupAction {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        PickupValue::deserialize(d)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "EnemyBrain", deny_unknown_fields)]
struct BrainValue {
    source_type: i16,
    kind: EnemyKind,
    spawn_grace_remaining: u16,
    claim: ClaimMode,
    #[serde(deserialize_with = "required_option")]
    target: Option<EnemyTarget>,
    #[serde(deserialize_with = "required_option")]
    pickup: Option<EnemyPickupAction>,
    #[serde(with = "profile_indices")]
    melee_profiles: [usize; 5],
    #[serde(with = "index")]
    melee_selector: usize,
    contact_recovery: [u8; 5],
    dizzy_recovery: [u8; 5],
    #[serde(deserialize_with = "required_option")]
    birth_frame: Option<u16>,
    birth_turn_frame: u16,
    heading_index: u16,
    motion: EnemyMotion,
    idle_clip: EnemyIdleClip,
    #[serde(with = "index")]
    motion_frame: usize,
    #[serde(with = "RootValue")]
    last_root: RootStep,
    #[serde(deserialize_with = "required_option")]
    last_sidestep: Option<EnemyMotion>,
    reverse_step_until: u64,
    attack_chance: u8,
    attack_retry_at: u64,
    #[serde(deserialize_with = "required_option")]
    attack_completion: Option<EnemyAttackCompletion>,
    #[serde(deserialize_with = "required_option")]
    weapon_phase: Option<WeaponPhase>,
}
impl Serialize for EnemyBrain {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        BrainValue::serialize(self, s)
    }
}
impl<'de> Deserialize<'de> for EnemyBrain {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        BrainValue::deserialize(d)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "EnemyStartupAction", deny_unknown_fields)]
struct StartupValue {
    slot: u16,
    pose_slot: u16,
    #[serde(with = "index")]
    frame: usize,
    #[serde(with = "index")]
    next_frame: usize,
    vertical_root: i32,
}
impl Serialize for EnemyStartupAction {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        StartupValue::serialize(self, s)
    }
}
impl<'de> Deserialize<'de> for EnemyStartupAction {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        StartupValue::deserialize(d)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "ComboState", deny_unknown_fields)]
struct ComboValue {
    #[serde(with = "index")]
    cursor: usize,
    ready_at: u64,
}
impl Serialize for ComboState {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        ComboValue::serialize(self, s)
    }
}
impl<'de> Deserialize<'de> for ComboState {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        ComboValue::deserialize(d)
    }
}


