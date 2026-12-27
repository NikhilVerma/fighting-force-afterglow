//! One ordered PC `00453610` stream shared by stage, actors, audio, and effects.
//!
//! `DrawSource` is the boundary between a game event and its PC return site.
//! The frame runner owns this stream; individual systems ask it for a word at
//! the exact branch where the decompiled game calls `00453610`.

use crate::pc_rng::PcRng;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DrawSource {
    ///4181E0 inline island-cinematic allocation fields.
    IslandRandom(u32),
    /// Inline bus breakup draws retain their own original return sites.
    BusBreakupRandom(u32),
    ///0041cd60/0041cee0 moving-trail allocator and ground-scatter sites.
    ChargeTrailRandom(u32),
    ///Inline response20 gate destruction draws, separate from allocator draws.
    WallGateRandom(u32),
    ScriptedPartHeading,
    StageGroundItemRotation,
    /// `00409e90` first two rendered frames of an animated stage object.
    SceneAnimatedPhase,
    /// `0040a200` first update of a model-0x25d scene effect.
    SceneFragmentPhase,
    ///409FB0 first large-smoke update.
    SceneLargeSmokePhase,
    /// Water jet spawn, successful allocation and scatter at phase 11.
    HydrantOffsetZ,
    HydrantOffsetX,
    HydrantPhase,
    HydrantDriftX,
    HydrantDriftZ,
    PlayerStepSound,
    /// `00411750` model-0x241 ADT callback.
    PlayerShotEffectAngle,
    PlayerShotEffectLifetime,
    PlayerShotEffectSpeed,
    /// `00408f00` JUMP1 event-0x1000 callback pitch draw.
    PlayerJumpCallbackSound,
    /// `00408fd0` JUMP1 flagged 0x800 callback pitch draw.
    PlayerJumpFlaggedCallbackSound,
    /// `0043c240` item-angle draw after a KICK4 object impact.
    KickObjectItemAngle,
    /// `00408e30` reaction callback pitch draw for a player or suit actor.
    ActorReactionSoundPitch,
    EnemyStepSound,
    EnemyContactSoundJoint1,
    EnemyContactSoundJoint2,
    EnemyContactSoundA,
    EnemyContactSoundB,
    EnemyContactSoundJoint5,
    EnemyContactSoundJoint6,
    EnemyContactSoundJoint7,
    /// `00433780` joint-8 event voice draw after `0042b060` succeeds.
    EnemyContactSoundJoint8,
    EnemyContactSoundJoint9,
    /// `00433780` held-item event 0x400 voice after `0042b4d0` returns 1.
    EnemyHeldContactVoice,
    /// `00434660` randomizes the suit's held-item follow-up after pickup.
    EnemyPickupItemVariant,
    /// `00434c80` chooses one of two suit get-up clips after a fall.
    EnemyFallRecoveryVariant,
    EnemyAttackChance,
    EnemyAttackCategoryOneVariant,
    MeleeEntryChoice,
    MeleeFollowupChoice,
    RearHitReactionChoice,
    FrontHitReactionChoice,
    /// `0043a8f0` held-item front hit chooses `0x98` or `0x99`.
    HeldActorReactionChoice,
    /// `0044e970` event-0x400 voice after first/second joint returns three.
    Event400VoiceJoint0,
    Event400VoiceJoint1,
    /// `00433780` four-way drop branch when its pattern byte is zero.
    CorpseDropModelChoice,
    /// `00433780` two-way drop branch when its pattern byte is nonzero.
    CorpseDropModelChoicePair,
    ImpactSoundVariant,
    ImpactSoundPitch,
    ImpactSoundVolume,
    DeathSoundVariant,
    DeathSoundPitch,
    DeathSoundVolume,
    WideParticleAngle,
    WideParticleLifetime,
    WideParticleMagnitude,
    NarrowParticleAngle,
    NarrowParticleLifetime,
    NarrowParticleMagnitude,
    /// `0040eb30` actor-aware wide particle branch.
    ActorWideParticleAngle,
    ActorWideParticleLifetime,
    ActorWideParticleMagnitude,
    /// `0040ebe0` actor-aware narrow particle branch.
    ActorNarrowParticleAngle,
    ActorNarrowParticleLifetime,
    ActorNarrowParticleMagnitude,
    /// `0040f7f0` projectile actor impact's inline narrow particle loop.
    ProjectileNarrowParticleAngle,
    ProjectileNarrowParticleLifetime,
    ProjectileNarrowParticleMagnitude,
    /// `0040f7f0` projectile actor impact's inline wide particle loop.
    ProjectileWideParticleAngle,
    ProjectileWideParticleLifetime,
    ProjectileWideParticleMagnitude,
    ProjectileReactionChoice,
    /// `00438950` special actor separation reaction slot selection.
    ActorSeparationReaction,
    /// `0040eeb0` type-6 debris used by car/object impact callbacks.
    CarParticleAngle,
    CarParticleLifetime,
    CarParticleMagnitude,
    /// `0043ceb0` first 24 model-0x366 debris points, two sampled axes.
    CarTransitionLowerX,
    CarTransitionLowerZ,
    /// `0043ceb0` next 16 model-0x366 debris points, two sampled axes.
    CarTransitionUpperX,
    CarTransitionUpperZ,
    /// `0040f090` variation for each successfully allocated model-0x366 effect.
    CarTransitionEffectVariant,
    /// `0040be60` fallen gate's two debris coordinates.
    GateDebrisX,
    GateDebrisZ,
    /// `0040c0c0` phase-two car-body update, left/right model-0x367 samples.
    CarBodyUpdateLeftDepth,
    CarBodyUpdateLeftWidth,
    CarBodyUpdateLeftVariantBase,
    CarBodyUpdateLeftHeight,
    CarBodyUpdateRightDepth,
    CarBodyUpdateRightWidth,
    CarBodyUpdateRightVariantBase,
    CarBodyUpdateRightHeight,
    /// `0043daa0` first body transition's left and right debris requests.
    VehicleFirstLeftDepth,
    VehicleFirstLeftWidth,
    VehicleFirstLeftVariantBase,
    VehicleFirstLeftHeight,
    VehicleFirstRightDepth,
    VehicleFirstRightWidth,
    VehicleFirstRightVariantBase,
    VehicleFirstRightHeight,
    VehicleFirstEffectVariant,
    TruckDustLeftVariantBase,
    TruckDustLeftHeight,
    TruckDustRightVariantBase,
    TruckDustRightHeight,
    /// `0043ceb0` final-break sixteen fragment selectors.
    CarFinalBreakFragment,
    /// `0043d8c0` code-13 jeep destruction fragment selector.
    JeepFinalBreakFragment,
    TrafficPositiveWrapPosition,
    TrafficPositiveWrapModel,
    TrafficPositiveWrapSpeed,
    TrafficNegativeWrapPosition,
    TrafficNegativeWrapModel,
    TrafficNegativeWrapSpeed,
    /// `0043c860` chooses each broken metal-box fragment model.
    BoxBreakFragment,
    /// `0043c860` chooses the broken model-0x260 health item.
    BoxBreakItem,
    /// `0043daa0` model-0x40 final destruction fragment selector.
    VehicleFinalBreakFragment,
    CarFragmentAngle,
    CarFragmentField12,
    CarFragmentField14,
    CarFragmentField18,
    CarFragmentField20,
    /// `0040ed70` glass pieces from a breakable held bottle.
    GlassFragmentAngle,
    GlassFragmentSpeed,
    GlassFragmentVertical,
    /// Five nested draws inside `0040f2b0`, whose angle and speed differ
    /// from car `0040f1f0` fragments.
    JeepFragmentAngle,
    JeepFragmentField12,
    JeepFragmentField14,
    JeepFragmentSpeed,
    JeepFragmentSpeedRegular,
    JeepFragmentField20,
}

/// Wall-gate callback height/X/model draws, first burst then second burst.
pub const WALL_GATE_DRAW_SITES:[u32;6]=[0x0043f2bc,0x0043f2ca,0x0043f2df,0x0043f303,0x0043f311,0x0043f326];

/// Original inline model/angle/spin/speed/vertical RNG return sites, in burst order.
pub const BUS_BREAKUP_DRAW_SITES: [[u32;6];5] = [
    [0x40c75c,0x40c777,0x40c798,0x40c7a3,0x40c7ae,0x40c7bd],
    [0x40c867,0x40c882,0x40c89f,0x40c8aa,0x40c8b5,0x40c8c4],
    [0x40c96e,0x40c989,0x40c9a6,0x40c9b1,0x40c9bc,0x40c9cb],
    [0x40ca79,0x40ca94,0x40cab5,0x40cac0,0x40cacb,0x40cada],
    [0x40cb88,0x40cba3,0x40cbc4,0x40cbcf,0x40cbda,0x40cbe9],
];

impl DrawSource {
    /// `EIP` after the `call 00453610` instruction in the original PC binary.
    /// This is diagnostic provenance, not a runtime dependency of game rules.
    pub fn pc_return_site(self) -> Option<u32> {
        use DrawSource::*;
        Some(match self {
            IslandRandom(site) | BusBreakupRandom(site) | WallGateRandom(site) | ChargeTrailRandom(site) => site,
            ScriptedPartHeading => 0x0040f3b1,
            StageGroundItemRotation => return None,
            SceneAnimatedPhase => 0x0040_9ea4,
            SceneFragmentPhase => 0x0040_a211,
            SceneLargeSmokePhase => 0x0040_9fc1,
            HydrantOffsetZ => 0x0041_d35c,
            HydrantOffsetX => 0x0041_d378,
            HydrantPhase => 0x0040_f148,
            HydrantDriftX => 0x0041_d014,
            HydrantDriftZ => 0x0041_d023,
            PlayerStepSound => 0x0045_08c0,
            PlayerShotEffectAngle => 0x0041_17d7,
            PlayerShotEffectLifetime => 0x0041_17f5,
            PlayerShotEffectSpeed => 0x0041_1804,
            PlayerJumpCallbackSound => 0x0040_8faf,
            PlayerJumpFlaggedCallbackSound => 0x0040_907f,
            KickObjectItemAngle => 0x0043_c35e,
            ActorReactionSoundPitch => 0x0040_8ee1,
            EnemyStepSound => 0x0043_3e18,
            EnemyContactSoundJoint1 => 0x0043_3a30,
            EnemyContactSoundJoint2 => 0x0043_3aa0,
            EnemyContactSoundA => 0x0043_3b0a,
            EnemyContactSoundB => 0x0043_3b74,
            EnemyContactSoundJoint5 => 0x0043_3bde,
            EnemyContactSoundJoint6 => 0x0043_3c48,
            EnemyContactSoundJoint7 => 0x0043_3cb2,
            EnemyContactSoundJoint8 => 0x0043_3d1c,
            EnemyContactSoundJoint9 => 0x0043_3d86,
            EnemyHeldContactVoice => 0x0043_3dc5,
            EnemyPickupItemVariant => 0x0043_46b2,
            EnemyFallRecoveryVariant => 0x0043_4cf0,
            EnemyAttackChance => 0x0043_5475,
            EnemyAttackCategoryOneVariant => 0x0043_54ef,
            MeleeEntryChoice => 0x0042_ab7c,
            MeleeFollowupChoice => 0x0042_abb0,
            RearHitReactionChoice => 0x0042_b44f,
            FrontHitReactionChoice => 0x0042_b46b,
            HeldActorReactionChoice => 0x0043_ae74,
            Event400VoiceJoint0 => 0x0045_06c2,
            Event400VoiceJoint1 => 0x0045_06fa,
            CorpseDropModelChoice => 0x0043_387d,
            CorpseDropModelChoicePair => 0x0043_386e,
            ImpactSoundVariant => 0x0040_8cd4,
            ImpactSoundPitch => 0x0040_8ce6,
            ImpactSoundVolume => 0x0040_8cf6,
            DeathSoundVolume => 0x0040_8d32,
            DeathSoundVariant => 0x0040_8e04,
            DeathSoundPitch => 0x0040_8e11,
            WideParticleAngle => 0x0040_ea40,
            WideParticleLifetime => 0x0040_ea5c,
            WideParticleMagnitude => 0x0040_ea6b,
            NarrowParticleAngle => 0x0040_eadb,
            NarrowParticleLifetime => 0x0040_eaf5,
            NarrowParticleMagnitude => 0x0040_eb04,
            ActorWideParticleAngle => 0x0040_eb8b,
            ActorWideParticleLifetime => 0x0040_eba7,
            ActorWideParticleMagnitude => 0x0040_ebb6,
            ActorNarrowParticleAngle => 0x0040_ec46,
            ActorNarrowParticleLifetime => 0x0040_ec61,
            ActorNarrowParticleMagnitude => 0x0040_ec70,
            ProjectileNarrowParticleAngle => 0x0040_fa3f,
            ProjectileNarrowParticleLifetime => 0x0040_fa5a,
            ProjectileNarrowParticleMagnitude => 0x0040_fa69,
            ProjectileWideParticleAngle => 0x0040_fafc,
            ProjectileWideParticleLifetime => 0x0040_fb14,
            ProjectileWideParticleMagnitude => 0x0040_fb23,
            ProjectileReactionChoice => 0x0040_fb75,
            ActorSeparationReaction => 0x0043_8cf6,
            CarParticleAngle => 0x0040_eefb,
            CarParticleLifetime => 0x0040_ef15,
            CarParticleMagnitude => 0x0040_ef28,
            CarTransitionLowerX => 0x0043_d151,
            CarTransitionLowerZ => 0x0043_d15f,
            CarTransitionUpperX => 0x0043_d1c8,
            CarTransitionUpperZ => 0x0043_d1d6,
            CarTransitionEffectVariant => 0x0040_f10a,
            GateDebrisX => 0x0040_bec5,
            GateDebrisZ => 0x0040_bede,
            CarBodyUpdateLeftDepth => 0x0040_c16b,
            CarBodyUpdateLeftWidth => 0x0040_c18d,
            CarBodyUpdateLeftVariantBase => 0x0040_c1ac,
            CarBodyUpdateLeftHeight => 0x0040_c1bc,
            CarBodyUpdateRightDepth => 0x0040_c1de,
            CarBodyUpdateRightWidth => 0x0040_c1f8,
            CarBodyUpdateRightVariantBase => 0x0040_c215,
            CarBodyUpdateRightHeight => 0x0040_c225,
            VehicleFirstLeftDepth => 0x0043_dd05,
            VehicleFirstLeftWidth => 0x0043_dd23,
            VehicleFirstLeftVariantBase => 0x0043_dd42,
            VehicleFirstLeftHeight => 0x0043_dd55,
            VehicleFirstRightDepth => 0x0043_dd7c,
            VehicleFirstRightWidth => 0x0043_dd92,
            VehicleFirstRightVariantBase => 0x0043_ddaf,
            VehicleFirstRightHeight => 0x0043_ddc2,
            VehicleFirstEffectVariant => 0x0040_f165,
            TruckDustLeftVariantBase => 0x0040_6878,
            TruckDustLeftHeight => 0x0040_688b,
            TruckDustRightVariantBase => 0x0040_68f1,
            TruckDustRightHeight => 0x0040_6904,
            CarFinalBreakFragment => 0x0043_cf98,
            JeepFinalBreakFragment => 0x0043_d9ed,
            TrafficPositiveWrapPosition => 0x0040_d703,
            TrafficPositiveWrapModel => 0x0040_d71a,
            TrafficPositiveWrapSpeed => 0x0040_d72d,
            TrafficNegativeWrapPosition => 0x0040_d7a8,
            TrafficNegativeWrapModel => 0x0040_d7bd,
            TrafficNegativeWrapSpeed => 0x0040_d7d0,
            BoxBreakFragment => 0x0043_c98c,
            BoxBreakItem => 0x0043_c9b7,
            VehicleFinalBreakFragment => 0x0043_db79,
            CarFragmentAngle => 0x0040_f219,
            CarFragmentField12 => 0x0040_f242,
            CarFragmentField14 => 0x0040_f24d,
            CarFragmentField18 => 0x0040_f258,
            CarFragmentField20 => 0x0040_f267,
            GlassFragmentAngle => 0x0040_edb0,
            GlassFragmentSpeed => 0x0040_edcc,
            GlassFragmentVertical => 0x0040_eddd,
            JeepFragmentAngle => 0x0040_f2dd,
            JeepFragmentField12 => 0x0040_f316,
            JeepFragmentField14 => 0x0040_f321,
            JeepFragmentSpeed => 0x0040_f33c,
            JeepFragmentSpeedRegular => 0x0040_f34b,
            JeepFragmentField20 => 0x0040_f35a,
        })
    }

    /// Map an observed PC call site to the corresponding draw request.
    /// `00408cd4` is a shared sound-variant instruction: the surrounding
    /// callback determines the actor's role, so retain its neutral name.
    pub fn from_pc_return_site(site: u32) -> Option<Self> {
        use DrawSource::*;
        if BUS_BREAKUP_DRAW_SITES.iter().flatten().any(|value| *value == site)
            || site == 0x0040ccd3 {
            return Some(BusBreakupRandom(site));
        }
        if WALL_GATE_DRAW_SITES.contains(&site) { return Some(WallGateRandom(site)); }
        if matches!(site,0x0041cd7d|0x0041cd8e|0x0041cd98|0x0041cf2f) { return Some(ChargeTrailRandom(site)); }
        Some(match site {
            0x0040f3b1 => ScriptedPartHeading,
            0x0040_9ea4 => SceneAnimatedPhase,
            0x0040_a211 => SceneFragmentPhase,
            0x0040_9fc1 => SceneLargeSmokePhase,
            0x0041_d35c => HydrantOffsetZ,
            0x0041_d378 => HydrantOffsetX,
            0x0040_f148 => HydrantPhase,
            0x0041_d014 => HydrantDriftX,
            0x0041_d023 => HydrantDriftZ,
            0x0045_08c0 => PlayerStepSound,
            0x0041_17d7 => PlayerShotEffectAngle,
            0x0041_17f5 => PlayerShotEffectLifetime,
            0x0041_1804 => PlayerShotEffectSpeed,
            0x0040_8faf => PlayerJumpCallbackSound,
            0x0040_907f => PlayerJumpFlaggedCallbackSound,
            0x0043_c35e => KickObjectItemAngle,
            0x0040_8ee1 => ActorReactionSoundPitch,
            0x0043_3e18 => EnemyStepSound,
            0x0043_3a30 => EnemyContactSoundJoint1,
            0x0043_3aa0 => EnemyContactSoundJoint2,
            0x0043_3b0a => EnemyContactSoundA,
            0x0043_3b74 => EnemyContactSoundB,
            0x0043_3bde => EnemyContactSoundJoint5,
            0x0043_3c48 => EnemyContactSoundJoint6,
            0x0043_3cb2 => EnemyContactSoundJoint7,
            0x0043_3d1c => EnemyContactSoundJoint8,
            0x0043_3d86 => EnemyContactSoundJoint9,
            0x0043_3dc5 => EnemyHeldContactVoice,
            0x0043_5475 => EnemyAttackChance,
            0x0043_54ef => EnemyAttackCategoryOneVariant,
            0x0042_ab7c => MeleeEntryChoice,
            0x0042_abb0 => MeleeFollowupChoice,
            0x0042_b44f => RearHitReactionChoice,
            0x0042_b46b => FrontHitReactionChoice,
            0x0043_ae74 => HeldActorReactionChoice,
            0x0045_06c2 => Event400VoiceJoint0,
            0x0045_06fa => Event400VoiceJoint1,
            0x0043_387d => CorpseDropModelChoice,
            0x0043_386e => CorpseDropModelChoicePair,
            0x0040_8cd4 => ImpactSoundVariant,
            0x0040_8ce6 => ImpactSoundPitch,
            0x0040_8cf6 => ImpactSoundVolume,
            0x0040_8d32 => DeathSoundVolume,
            0x0040_8e04 => DeathSoundVariant,
            0x0040_8e11 => DeathSoundPitch,
            0x0040_ea40 => WideParticleAngle,
            0x0040_ea5c => WideParticleLifetime,
            0x0040_ea6b => WideParticleMagnitude,
            0x0040_eadb => NarrowParticleAngle,
            0x0040_eaf5 => NarrowParticleLifetime,
            0x0040_eb04 => NarrowParticleMagnitude,
            0x0040_eb8b => ActorWideParticleAngle,
            0x0040_eba7 => ActorWideParticleLifetime,
            0x0040_ebb6 => ActorWideParticleMagnitude,
            0x0040_ec46 => ActorNarrowParticleAngle,
            0x0040_ec61 => ActorNarrowParticleLifetime,
            0x0040_ec70 => ActorNarrowParticleMagnitude,
            0x0040_fa3f => ProjectileNarrowParticleAngle,
            0x0040_fa5a => ProjectileNarrowParticleLifetime,
            0x0040_fa69 => ProjectileNarrowParticleMagnitude,
            0x0040_fafc => ProjectileWideParticleAngle,
            0x0040_fb14 => ProjectileWideParticleLifetime,
            0x0040_fb23 => ProjectileWideParticleMagnitude,
            0x0040_fb75 => ProjectileReactionChoice,
            0x0043_8cf6 => ActorSeparationReaction,
            0x0040_eefb => CarParticleAngle,
            0x0040_ef15 => CarParticleLifetime,
            0x0040_ef28 => CarParticleMagnitude,
            0x0043_d151 => CarTransitionLowerX,
            0x0043_d15f => CarTransitionLowerZ,
            0x0043_d1c8 => CarTransitionUpperX,
            0x0043_d1d6 => CarTransitionUpperZ,
            0x0040_f10a => CarTransitionEffectVariant,
            0x0040_bec5 => GateDebrisX,
            0x0040_bede => GateDebrisZ,
            0x0040_c16b => CarBodyUpdateLeftDepth,
            0x0040_c18d => CarBodyUpdateLeftWidth,
            0x0040_c1ac => CarBodyUpdateLeftVariantBase,
            0x0040_c1bc => CarBodyUpdateLeftHeight,
            0x0040_c1de => CarBodyUpdateRightDepth,
            0x0040_c1f8 => CarBodyUpdateRightWidth,
            0x0040_c215 => CarBodyUpdateRightVariantBase,
            0x0040_c225 => CarBodyUpdateRightHeight,
            0x0043_dd05 => VehicleFirstLeftDepth,
            0x0043_dd23 => VehicleFirstLeftWidth,
            0x0043_dd42 => VehicleFirstLeftVariantBase,
            0x0043_dd55 => VehicleFirstLeftHeight,
            0x0043_dd7c => VehicleFirstRightDepth,
            0x0043_dd92 => VehicleFirstRightWidth,
            0x0043_ddaf => VehicleFirstRightVariantBase,
            0x0043_ddc2 => VehicleFirstRightHeight,
            0x0040_f165 => VehicleFirstEffectVariant,
            0x0040_6878 => TruckDustLeftVariantBase,
            0x0040_688b => TruckDustLeftHeight,
            0x0040_68f1 => TruckDustRightVariantBase,
            0x0040_6904 => TruckDustRightHeight,
            0x0043_cf98 => CarFinalBreakFragment,
            0x0043_d9ed => JeepFinalBreakFragment,
            0x0040_d703 => TrafficPositiveWrapPosition,
            0x0040_d71a => TrafficPositiveWrapModel,
            0x0040_d72d => TrafficPositiveWrapSpeed,
            0x0040_d7a8 => TrafficNegativeWrapPosition,
            0x0040_d7bd => TrafficNegativeWrapModel,
            0x0040_d7d0 => TrafficNegativeWrapSpeed,
            0x0043_c98c => BoxBreakFragment,
            0x0043_c9b7 => BoxBreakItem,
            0x0043_db79 => VehicleFinalBreakFragment,
            0x0040_f219 => CarFragmentAngle,
            0x0040_f242 => CarFragmentField12,
            0x0040_f24d => CarFragmentField14,
            0x0040_f258 => CarFragmentField18,
            0x0040_f267 => CarFragmentField20,
            0x0040_edb0 => GlassFragmentAngle,
            0x0040_edcc => GlassFragmentSpeed,
            0x0040_eddd => GlassFragmentVertical,
            0x0040_f2dd => JeepFragmentAngle,
            0x0040_f316 => JeepFragmentField12,
            0x0040_f321 => JeepFragmentField14,
            0x0040_f33c => JeepFragmentSpeed,
            0x0040_f34b => JeepFragmentSpeedRegular,
            0x0040_f35a => JeepFragmentField20,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RandomDraw {
    pub frame: Option<u32>,
    pub source: DrawSource,
    pub state_before: u32,
    pub word: u32,
    pub state_after: u32,
}

#[derive(Clone, Debug)]
pub struct PcRngStream {
    rng: PcRng,
    frame: Option<u32>,
    draws: Vec<RandomDraw>,
}

/// Draw at the branch that executes PC `00453610`. Gameplay code names the
/// reason; the implementation owns either the live generator or a bounded
/// original-PC word slice used by a comparison probe.
pub trait RandomWordSource {
    fn draw(&mut self, source: DrawSource) -> Result<u32, String>;
}

pub struct ObservedDrawWords<'a> {
    words: &'a [u32],
    consumed: usize,
}

impl<'a> ObservedDrawWords<'a> {
    pub fn new(words: &'a [u32]) -> Self {
        Self { words, consumed: 0 }
    }
    pub fn consumed(&self) -> usize {
        self.consumed
    }
}

impl RandomWordSource for ObservedDrawWords<'_> {
    fn draw(&mut self, source: DrawSource) -> Result<u32, String> {
        let word = *self.words.get(self.consumed).ok_or_else(|| {
            format!(
                "PC comparison lacks RNG word for {source:?} at index {}",
                self.consumed
            )
        })?;
        self.consumed += 1;
        Ok(word)
    }
}

/// Legacy comparison slices omit footstep words because the oracle already
/// removes them from the combat input. Native runtime uses `PcRngStream`
/// directly and consumes those steps in the same shared state.
pub struct ObservedCombatWords<'a>(ObservedDrawWords<'a>);

impl<'a> ObservedCombatWords<'a> {
    pub fn new(words: &'a [u32]) -> Self {
        Self(ObservedDrawWords::new(words))
    }
    pub fn consumed(&self) -> usize {
        self.0.consumed()
    }
}

impl RandomWordSource for ObservedCombatWords<'_> {
    fn draw(&mut self, source: DrawSource) -> Result<u32, String> {
        if matches!(
            source,
            DrawSource::PlayerStepSound | DrawSource::PlayerJumpCallbackSound
                | DrawSource::PlayerJumpFlaggedCallbackSound
                | DrawSource::EnemyStepSound
        ) {
            Ok(0)
        } else {
            self.0.draw(source)
        }
    }
}

impl RandomWordSource for PcRngStream {
    fn draw(&mut self, source: DrawSource) -> Result<u32, String> {
        Ok(self.next_word(source))
    }
}

impl PcRngStream {
    pub fn new(seed: u32) -> Self {
        Self {
            rng: PcRng::new(seed),
            frame: None,
            draws: Vec::new(),
        }
    }

    /// Reproduce the controlled non-demo oracle's stage setup. `00431ba0`
    /// uses four consecutive `00453610` words for four ground items. This
    /// yields the observed frame-zero state `0xe7847115` from PE seed 1.
    pub fn after_stage11_ground_items() -> (Self, [u16; 4]) {
        let mut stream = Self::new(1);
        let words =
            std::array::from_fn(|_| stream.next_word(DrawSource::StageGroundItemRotation) as u16);
        (stream, words)
    }

    pub fn begin_frame(&mut self, frame: u32) -> Result<(), String> {
        if self.frame.is_some_and(|previous| frame <= previous) {
            return Err(format!("PC RNG frame {frame} follows {:?}", self.frame));
        }
        self.frame = Some(frame);
        Ok(())
    }

    pub fn next_word(&mut self, source: DrawSource) -> u32 {
        let state_before = self.rng.state();
        let word = self.rng.next_word();
        self.draws.push(RandomDraw {
            frame: self.frame,
            source,
            state_before,
            word,
            state_after: self.rng.state(),
        });
        word
    }

    pub fn state(&self) -> u32 {
        self.rng.state()
    }
    pub fn draws(&self) -> &[RandomDraw] {
        &self.draws
    }
    /// Drain at a frame boundary to keep runtime storage bounded while
    /// retaining an exact log when comparing with the PC executable.
    pub fn take_draws(&mut self) -> Vec<RandomDraw> {
        std::mem::take(&mut self.draws)
    }
}
