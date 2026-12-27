//! Impact feedback with a bounded particle pool and shared gameplay RNG.
//! The particle parameters can be rendered by Bevy without exposing PC records.
use bevy::prelude::*;

const MAX_PARTICLES: usize = 111;

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticleKind {
    Narrow,
    Wide,
    CarDebris,
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImpactParticle {
    pub kind: ParticleKind,
    pub angle: u16,
    pub lifetime: u16,
    pub magnitude: u16,
}

#[derive(Resource, Default, Clone)]
pub struct ImpactEffects {
    pub particles: Vec<ImpactParticle>,
}

impl ImpactEffects {
    fn emit(&mut self, kind: ParticleKind, heading: u16, draw: &mut impl FnMut() -> u32) {
        if self.particles.len() == MAX_PARTICLES {
            return;
        }
        let angle_word = draw();
        let life_word = draw();
        let magnitude_word = draw();
        let (angle, lifetime, magnitude) = match kind {
            ParticleKind::Narrow => (
                ((angle_word & 0x1ff) as u16)
                    .wrapping_add(heading)
                    .wrapping_add(0x300)
                    & 0x7ff,
                ((life_word & 0xf) + 0xc) as u16,
                ((magnitude_word & 0xf) + 0x20) as u16,
            ),
            ParticleKind::Wide => (
                ((angle_word as u16 & 0xff).wrapping_sub(0x80)).wrapping_add(heading) & 0x7ff,
                ((life_word & 0x1f) + 0x10) as u16,
                ((magnitude_word & 0x1f) + 0x40) as u16,
            ),
            ParticleKind::CarDebris => (
                ((angle_word & 0x1ff) as u16).wrapping_add(heading).wrapping_add(0x300) & 0x7ff,
                (((life_word & 0x1f) + 0x10) >> 1) as u16,
                (((magnitude_word & 0x1f) + 0x40) >> 1) as u16,
            ),
        };
        self.particles.push(ImpactParticle {
            kind,
            angle,
            lifetime,
            magnitude,
        });
    }

    /// PC 00408be0 emits sound feedback, then four narrow and four wide
    /// particles. 0042b060 draws a reaction choice only for an ordinary hit;
    /// 00433780 then takes one contact-sound word. A full pool skips that
    /// particle's draws.
    pub fn player_hit(
        &mut self,
        heading: u16,
        choose_reaction: bool,
        mut draw: impl FnMut() -> u32,
    ) -> Option<u32> {
        let _pitch = draw();
        let _volume = draw();
        for kind in [ParticleKind::Narrow, ParticleKind::Wide] {
            for _ in 0..4 {
                self.emit(kind, heading, &mut draw);
            }
        }
        let reaction_word = choose_reaction.then(&mut draw);
        let _contact_sound = draw();
        reaction_word
    }

    /// PC 00439a60's ordinary actor contact: three 00408be0 sound draws,
    /// four 0040ebe0 particles, then twelve 0040eb30 particles.
    pub fn enemy_hit(&mut self, heading: u16, mut draw: impl FnMut() -> u32) {
        for _ in 0..3 {
            let _ = draw();
        }
        for _ in 0..4 {
            self.emit(ParticleKind::Narrow, heading, &mut draw);
        }
        for _ in 0..12 {
            self.emit(ParticleKind::Wide, heading, &mut draw);
        }
    }

    /// PC 0043a8f0 model-0x1dd actor impact: three target sound draws,
    /// eight narrow particles, then 32 wide particles. The caller handles
    /// reaction and voice draws after this pool-dependent prefix.
    pub fn held_bat_hit(&mut self, heading: u16, mut draw: impl FnMut() -> u32) {
        for _ in 0..3 {
            let _ = draw();
        }
        for _ in 0..8 {
            self.emit(ParticleKind::Narrow, heading, &mut draw);
        }
        for _ in 0..32 {
            self.emit(ParticleKind::Wide, heading, &mut draw);
        }
    }

    /// PC 0040f7f0 emits the 4+12 projectile particles before 00408be0's
    /// three sound draws. Reaction selection follows this prefix.
    pub fn pistol_actor_hit(&mut self, heading: u16, mut draw: impl FnMut() -> u32) {
        for _ in 0..4 {
            self.emit(ParticleKind::Narrow, heading, &mut draw);
        }
        for _ in 0..12 {
            self.emit(ParticleKind::Wide, heading, &mut draw);
        }
        for _ in 0..3 {
            let _ = draw();
        }
    }

    /// PC `0043ceb0` makes eight `0040eeb0` allocation requests before
    /// decrementing the code-10 car's collision hit counter.
    pub fn car_body_hit(&mut self, heading: u16, mut draw: impl FnMut() -> u32) {
        for _ in 0..8 {
            self.emit(ParticleKind::CarDebris, heading, &mut draw);
        }
    }

    pub fn finish_tick(&mut self) {
        for particle in &mut self.particles {
            particle.lifetime -= 1;
        }
        self.particles.retain(|particle| particle.lifetime > 0);
    }
}



#[path = "impact_effects_checkpoint.rs"]
mod checkpoint;
