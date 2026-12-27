//! PC `00408be0`, `0040ea00`, `0040ea90`, `0040eb30`, `0040ebe0`, `0040eeb0`,
//! `0040ae60`, `0040a0b0`, and `0043c0d0` impact side effects.
//!
//! These effects share the game's `00453610` stream with gameplay. The
//! particle records retain the original 36-byte layout at this boundary;
//! a renderer can translate them into its own vertex/effect representation.

use crate::pc_audio::SoundRequest;
use crate::pc_falling_effect::FallingEffect;
use crate::pc_level_data::pe_offset;
use crate::pc_rng::PcRng;
use crate::pc_rng_stream::{DrawSource, ObservedDrawWords, RandomWordSource};

pub const PARTICLE_RECORD_BYTES: usize = 36;
pub const PARTICLE_SLOTS: usize = 111;
const TRIG_ENTRIES: usize = 2048;
const SINE_VA: u32 = 0x0046_7f50;
const COSINE_VA: u32 = 0x0046_8350;

/// The two overlapping signed lookup windows used by PC `0040ae60`.
/// Keeping these with the effect runtime avoids passing individual angle
/// samples through gameplay code and preserves the original fixed-point math.
#[derive(Clone, Debug)]
pub struct ImpactParticleTables {
    sine: Vec<i16>,
    cosine: Vec<i16>,
}

impl ImpactParticleTables {
    ///Read-only immutable source identity for content-validated checkpoint loaders.
    pub fn source_words(&self) -> (&[i16], &[i16]) { (&self.sine, &self.cosine) }

    pub fn from_exe(exe: &[u8]) -> Result<Self, String> {
        fn load(exe: &[u8], base: u32) -> Result<Vec<i16>, String> {
            let at = pe_offset(exe, base)?;
            let bytes = exe
                .get(at..at + TRIG_ENTRIES * 2)
                .ok_or_else(|| format!("short PC trig table at {base:08x}"))?;
            Ok(bytes
                .chunks_exact(2)
                .map(|row| i16::from_le_bytes([row[0], row[1]]))
                .collect())
        }
        Ok(Self {
            sine: load(exe, SINE_VA)?,
            cosine: load(exe, COSINE_VA)?,
        })
    }

    /// The last displacement already applied by 0040ae60. Read the post-step
    /// vertical speed as-is. This is presentation data, so it must never
    /// integrate gravity again, advance the pool, or consult the RNG.
    pub fn last_displacement(&self, row: &[u8; PARTICLE_RECORD_BYTES]) -> Option<[i32; 3]> {
        let short = |i: usize| i16::from_le_bytes([row[i], row[i + 1]]);
        if !matches!(i32::from_le_bytes(row[..4].try_into().unwrap()), 0 | 1 | 6 | 7)
            || short(26) <= 0
        {
            return None;
        }
        let angle = usize::try_from(short(16)).ok()?;
        let speed = i32::from(short(24));
        Some([
            (i32::from(*self.sine.get(angle)?) * speed) >> 1,
            i32::from(short(32)) * -0x8000,
            -((i32::from(*self.cosine.get(angle)?) * speed) >> 1),
        ])
    }

    pub fn tick_slot_with_source(&self, pool: &mut ImpactParticlePool, slot: usize,
        source: &mut dyn RandomWordSource) -> Result<(usize, Vec<DrawSource>), String> {
        pool.tick_slot_with_source(slot, &self.sine, &self.cosine, Some(source))
    }

    pub fn tick(&self, pool: &mut ImpactParticlePool) -> Result<usize, String> {
        pool.tick_impact_particles(&self.sine, &self.cosine)
    }

    pub fn tick_with_source(
        &self,
        pool: &mut ImpactParticlePool,
        source: &mut dyn RandomWordSource,
    ) -> Result<(usize, Vec<DrawSource>), String> {
        pool.tick_impact_particles_with_source(&self.sine, &self.cosine, Some(source))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImpactParticleKind {
    Wide,   // 0040ea00
    Narrow, // 0040ea90
}

#[derive(Clone, Copy)]
enum ParticleSourceKind {
    Plain,
    Actor,
    Projectile,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImpactParticlePool {
    pub records: [[u8; PARTICLE_RECORD_BYTES]; PARTICLE_SLOTS],
}

impl ImpactParticlePool {
    pub fn empty() -> Self {
        let mut records = [[0; PARTICLE_RECORD_BYTES]; PARTICLE_SLOTS];
        for record in &mut records {
            record[..4].copy_from_slice(&(-1i32).to_le_bytes());
        }
        Self { records }
    }

    /// `0040ed70`: all three glass models use one allocation and RNG rule.
    /// A full pool consumes no words. The caller selects the model from the
    /// held item's source-model transition and calls this twelve times.
    pub fn spawn_glass_fragment(
        &mut self,
        model: i32,
        position: [i32; 3],
        heading: i16,
        source: &mut dyn RandomWordSource,
    ) -> Result<Option<usize>, String> {
        if !matches!(model, 0x257..=0x259) {
            return Err(format!("non-glass fragment model {model:#x}"));
        }
        let Some(slot) = self.records.iter().position(|row| i32::from_le_bytes(row[..4].try_into().unwrap()) == -1) else {
            return Ok(None);
        };
        let angle = source.draw(DrawSource::GlassFragmentAngle)?;
        let speed = source.draw(DrawSource::GlassFragmentSpeed)?;
        let vertical = source.draw(DrawSource::GlassFragmentVertical)?;
        let row = &mut self.records[slot];
        *row = [0; PARTICLE_RECORD_BYTES];
        row[..4].copy_from_slice(&model.to_le_bytes());
        for (axis, value) in position.into_iter().enumerate() {
            row[4 + axis * 4..8 + axis * 4].copy_from_slice(&value.to_le_bytes());
        }
        let angle = (i32::from(heading).wrapping_add((angle & 0xff) as i32).wrapping_sub(0x80) & 0x7ff) as i16;
        row[0x10..0x12].copy_from_slice(&angle.to_le_bytes());
        row[0x18..0x1a].copy_from_slice(&((speed & 0x3f) as i16 + 0x80).to_le_bytes());
        row[0x20..0x22].copy_from_slice(&(0x40i16 - (vertical & 0x3f) as i16).to_le_bytes());
        Ok(Some(slot))
    }

    /// Returns the first free record, or `None` when the PC scan is full.
    /// A full pool consumes no random values in either original function.
    pub fn spawn(
        &mut self,
        kind: ImpactParticleKind,
        position: [i32; 3],
        heading: i16,
        rng: &mut PcRng,
    ) -> Option<usize> {
        self.spawn_inner(kind, 0, position, heading, rng)
    }

    /// PC `0040eb30`/`0040ebe0`: same two particle profiles, with record
    /// type 1 only for actor type `0x35`.
    pub fn spawn_actor(
        &mut self,
        kind: ImpactParticleKind,
        actor_type: i16,
        position: [i32; 3],
        heading: i16,
        rng: &mut PcRng,
    ) -> Option<usize> {
        self.spawn_inner(kind, i32::from(actor_type == 0x35), position, heading, rng)
    }

    /// Same PC allocator with caller-supplied `00453610` returns. This lets
    /// a joined frame use one externally observed RNG stream until the frame
    /// session owns every original random call. A full pool consumes zero.
    pub fn spawn_actor_from_words(
        &mut self,
        kind: ImpactParticleKind,
        actor_type: i16,
        position: [i32; 3],
        heading: i16,
        words: &[u32],
    ) -> Result<(Option<usize>, usize), String> {
        let mut source = ObservedDrawWords::new(words);
        let index =
            self.spawn_actor_with_source(kind, actor_type, position, heading, &mut source)?;
        Ok((index, source.consumed()))
    }

    /// Allocate only after the PC free-slot scan succeeds, then request
    /// three words from the shared stream at this exact effect callback.
    pub fn spawn_actor_with_source(
        &mut self,
        kind: ImpactParticleKind,
        actor_type: i16,
        position: [i32; 3],
        heading: i16,
        source: &mut dyn RandomWordSource,
    ) -> Result<Option<usize>, String> {
        self.spawn_with_source_inner(
            kind,
            actor_type,
            ParticleSourceKind::Actor,
            position,
            heading,
            source,
        )
    }

    /// PC `0040ea00` / `0040ea90` plain particle branch used by a suit hit
    /// on Hawk, as distinct from the actor-aware `0040eb30` / `0040ebe0`.
    pub fn spawn_with_source(
        &mut self,
        kind: ImpactParticleKind,
        position: [i32; 3],
        heading: i16,
        source: &mut dyn RandomWordSource,
    ) -> Result<Option<usize>, String> {
        self.spawn_with_source_inner(
            kind,
            0,
            ParticleSourceKind::Plain,
            position,
            heading,
            source,
        )
    }

    /// Inline particle loops in PC `0040f7f0`. Their record layout is the
    /// same as actor effects, but their RNG return sites are distinct.
    pub fn spawn_projectile_with_source(
        &mut self,
        kind: ImpactParticleKind,
        actor_type: i16,
        position: [i32; 3],
        heading: i16,
        source: &mut dyn RandomWordSource,
    ) -> Result<Option<usize>, String> {
        self.spawn_with_source_inner(
            kind,
            actor_type,
            ParticleSourceKind::Projectile,
            position,
            heading,
            source,
        )
    }

    /// PC `0040eeb0`: car/object impact debris. Its type-6 record uses the
    /// shared pool but a distinct lifetime and magnitude from narrow sparks.
    pub fn spawn_car_with_source(
        &mut self,
        position: [i32; 3],
        heading: i16,
        source: &mut dyn RandomWordSource,
    ) -> Result<Option<usize>, String> {
        let Some(index) = self.free_slot() else {
            return Ok(None);
        };
        let angle_word = source.draw(DrawSource::CarParticleAngle)?;
        let lifetime_word = source.draw(DrawSource::CarParticleLifetime)?;
        let magnitude_word = source.draw(DrawSource::CarParticleMagnitude)?;
        let record = &mut self.records[index];
        *record = [0; PARTICLE_RECORD_BYTES];
        record[..4].copy_from_slice(&6i32.to_le_bytes());
        for (component, value) in position.into_iter().enumerate() {
            let at = 4 + component * 4;
            record[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        let angle = ((angle_word & 0x1ff) as i32)
            .wrapping_add(i32::from(heading))
            .wrapping_add(0x300) as u16
            & 0x7ff;
        let lifetime = (((lifetime_word & 0x1f) + 0x10) >> 1) as u16;
        let magnitude = (((magnitude_word & 0x1f) + 0x40) >> 1) as u16;
        record[16..18].copy_from_slice(&angle.to_le_bytes());
        record[24..26].copy_from_slice(&magnitude.to_le_bytes());
        record[32..34].copy_from_slice(&lifetime.to_le_bytes());
        Ok(Some(index))
    }

    fn spawn_with_source_inner(
        &mut self,
        kind: ImpactParticleKind,
        actor_type: i16,
        call_site: ParticleSourceKind,
        position: [i32; 3],
        heading: i16,
        source: &mut dyn RandomWordSource,
    ) -> Result<Option<usize>, String> {
        let Some(index) = self.free_slot() else {
            return Ok(None);
        };
        let draw_sources = match (kind, call_site) {
            (ImpactParticleKind::Narrow, ParticleSourceKind::Actor) => [
                DrawSource::ActorNarrowParticleAngle,
                DrawSource::ActorNarrowParticleLifetime,
                DrawSource::ActorNarrowParticleMagnitude,
            ],
            (ImpactParticleKind::Wide, ParticleSourceKind::Actor) => [
                DrawSource::ActorWideParticleAngle,
                DrawSource::ActorWideParticleLifetime,
                DrawSource::ActorWideParticleMagnitude,
            ],
            (ImpactParticleKind::Narrow, ParticleSourceKind::Plain) => [
                DrawSource::NarrowParticleAngle,
                DrawSource::NarrowParticleLifetime,
                DrawSource::NarrowParticleMagnitude,
            ],
            (ImpactParticleKind::Wide, ParticleSourceKind::Plain) => [
                DrawSource::WideParticleAngle,
                DrawSource::WideParticleLifetime,
                DrawSource::WideParticleMagnitude,
            ],
            (ImpactParticleKind::Narrow, ParticleSourceKind::Projectile) => [
                DrawSource::ProjectileNarrowParticleAngle,
                DrawSource::ProjectileNarrowParticleLifetime,
                DrawSource::ProjectileNarrowParticleMagnitude,
            ],
            (ImpactParticleKind::Wide, ParticleSourceKind::Projectile) => [
                DrawSource::ProjectileWideParticleAngle,
                DrawSource::ProjectileWideParticleLifetime,
                DrawSource::ProjectileWideParticleMagnitude,
            ],
        };
        let draws = [
            source.draw(draw_sources[0])?,
            source.draw(draw_sources[1])?,
            source.draw(draw_sources[2])?,
        ];
        self.write_spawn_record(
            index,
            kind,
            i32::from(actor_type == 0x35),
            position,
            heading,
            draws,
        );
        Ok(Some(index))
    }

    fn free_slot(&self) -> Option<usize> {
        self.records
            .iter()
            .position(|record| i32::from_le_bytes(record[..4].try_into().unwrap()) == -1)
    }

    fn spawn_inner(
        &mut self,
        kind: ImpactParticleKind,
        record_type: i32,
        position: [i32; 3],
        heading: i16,
        rng: &mut PcRng,
    ) -> Option<usize> {
        let index = self.free_slot()?;
        let draws = [rng.next_word(), rng.next_word(), rng.next_word()];
        self.write_spawn_record(index, kind, record_type, position, heading, draws);
        Some(index)
    }

    fn write_spawn_record(
        &mut self,
        index: usize,
        kind: ImpactParticleKind,
        record_type: i32,
        position: [i32; 3],
        heading: i16,
        [first, second, third]: [u32; 3],
    ) {
        let record = &mut self.records[index];
        *record = [0; PARTICLE_RECORD_BYTES];
        record[..4].copy_from_slice(&record_type.to_le_bytes());
        for (component, value) in position.into_iter().enumerate() {
            let at = 4 + component * 4;
            record[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        let (angle, life, magnitude) = match kind {
            ImpactParticleKind::Wide => (
                ((first & 0xff).wrapping_sub(0x80) as i32).wrapping_add(i32::from(heading)) as u16
                    & 0x7ff,
                ((second & 0x1f) + 0x10) as u16,
                ((third & 0x1f) + 0x40) as u16,
            ),
            ImpactParticleKind::Narrow => (
                ((first & 0x1ff) as i32)
                    .wrapping_add(i32::from(heading))
                    .wrapping_add(0x300) as u16
                    & 0x7ff,
                ((second & 0xf) + 0xc) as u16,
                ((third & 0xf) + 0x20) as u16,
            ),
        };
        record[16..18].copy_from_slice(&angle.to_le_bytes());
        record[24..26].copy_from_slice(&magnitude.to_le_bytes());
        record[26..28].copy_from_slice(&0u16.to_le_bytes());
        record[32..34].copy_from_slice(&life.to_le_bytes());
    }

    /// Run PC `0040ae60` for particle types 0, 1, 6, and 7,
    /// `0040d960` for vehicle fragments `0x386..0x389`,
    /// `0040da80` for wall fragments `0x38a..0x38d`, `0040a200`
    /// for their `0x25d` children, `0040a0b0` for `0x25b`,
    /// Actual registry-selected timed effects (37B:40A050;37C..F:40A070),
    /// `00409ff0`/`0040a020` for vehicle debris `0x366`/`0x367`,
    /// and `0040a1e0` for reaction flash `0x25e`. `00418f00` binds those
    /// dispatcher entries. The caller invokes this after each frame's
    /// actor and stage work, as in `00440d40`.
    pub fn tick_impact_particles(&mut self, sine: &[i16], cosine: &[i16]) -> Result<usize, String> {
        self.tick_impact_particles_with_source(sine, cosine, None)
            .map(|(freed, _)| freed)
    }

    pub fn tick_impact_particles_with_source(
        &mut self, sine: &[i16], cosine: &[i16],
        mut source: Option<&mut dyn RandomWordSource>,
    ) -> Result<(usize, Vec<DrawSource>), String> {
        let mut freed = 0;
        let mut draws = Vec::new();
        for slot in 0..self.records.len() {
            let result = match source.as_mut() {
                Some(source) => self.tick_slot_with_source(slot, sine, cosine, Some(&mut **source)),
                None => self.tick_slot_with_source(slot, sine, cosine, None),
            }?;
            freed += result.0;
            draws.extend(result.1);
        }
        Ok((freed, draws))
    }

    /// One original dispatcher slot. The live host interleaves actor-owned
    /// callbacks here, preserving allocations into later slots this tick.
    pub fn tick_slot_with_source(
        &mut self, slot: usize, sine: &[i16], cosine: &[i16],
        mut source: Option<&mut dyn RandomWordSource>,
    ) -> Result<(usize, Vec<DrawSource>), String> {
        if slot >= self.records.len() { return Err("effect slot outside pool".into()); }
        let mut freed = 0;
        let mut draw_sources = Vec::new();
        let kind = i32::from_le_bytes(self.records[slot][0..4].try_into().unwrap());
        if kind == -1 {return Ok((0,draw_sources));}
        let registered=crate::pc_effect_registry::update(kind)?;
        use crate::pc_effect_registry::{EffectUpdate,FragmentKind};
        if let Some(EffectUpdate::Timed{last_visible_age})=registered {
            let row=&mut self.records[slot];
            let age=i16::from_le_bytes(row[0x16..0x18].try_into().unwrap()).wrapping_add(1);
            row[0x16..0x18].copy_from_slice(&age.to_le_bytes());
            if age>last_visible_age{row[..4].copy_from_slice(&(-1i32).to_le_bytes());freed+=1;}
            return Ok((freed,draw_sources));
        }
        if kind == 0x25c { return Err("BLAST2 requires live owner/object callback dispatcher".into()); }
        if kind == crate::pc_hydrant::WATER_JET {
            let retired = crate::pc_hydrant::tick(&mut self.records[slot], |site| {
                draw_sources.push(site);
                source.as_deref_mut().ok_or("water jet needs the shared random stream")?.draw(site)
            })?;
            return Ok((usize::from(retired), draw_sources));
        }
        if matches!(kind,0x36a|0x370){
            freed+=usize::from(crate::pc_stage22_demolition::tick_effect(&mut self.records[slot])?);
            return Ok((freed,draw_sources));
        }
        if kind == 0x36d {
            let outcome = crate::pc_charge_trail::tick(&mut self.records, slot, |site| {
                let draw = DrawSource::from_pc_return_site(site)
                    .ok_or_else(||format!("unknown charge-trail RNG site {site:08x}"))?;
                draw_sources.push(draw);
                source.as_deref_mut().ok_or("charge trail ground motion needs source RNG")?.draw(draw)
            })?;
            freed += usize::from(outcome.retired);
            return Ok((freed, draw_sources));
        }
        if kind == 0x36e {
            // 004206c0 installs0041ce60. Retire at this slot's turn:
            // earlier fragments must not allocate into a future line slot.
            crate::pc_line_effect::retire_record(&mut self.records[slot]);
            freed += 1;
            return Ok((freed, draw_sources));
        }
        if kind == 0x36f {
            // 00418f00 -> c7865c binds HELCOP2's ground flash to
            // 0041d070. Preserve slot order before later allocations.
            if crate::pc_stage21_helicopter_strike::tick_ground_strike_effect(&mut self.records[slot]) {
                freed += 1;
            }
            return Ok((freed, draw_sources));
        }
        if matches!(registered,Some(EffectUpdate::Fragment(FragmentKind::Vehicle|FragmentKind::Wreck))) {
            // 00418f00 binds these four fragment models to 0040d960.
            // A child allocated in a later slot is visited in this same
            // 0043c0d0 pass, as the original index loop does.
            tick_scene_fragment(&mut self.records, slot, sine, cosine, if matches!(registered,Some(EffectUpdate::Fragment(FragmentKind::Wreck))){FragmentKind::Wreck}else{FragmentKind::Vehicle})?;
            return Ok((freed, draw_sources));
        }
        if registered==Some(EffectUpdate::Fragment(FragmentKind::Wall)) {
            // 00418f00 binds wall fragments to 0040da80, not 0040d960.
            if let Some(position) = tick_scene_fragment(
                &mut self.records, slot, sine, cosine, FragmentKind::Wall,
            )? {
                // 0040f090 draws only after successfully allocating smoke.
                if self.records.iter().any(|row| i32::from_le_bytes(row[..4].try_into().unwrap()) == -1) {
                    let random = source.as_deref_mut()
                        .ok_or("PC wall fragment smoke needs native RNG")?;
                    let (_, draws) = crate::pc_car_transition_effects::spawn_model_366(
                        position, &mut self.records, random,
                    )?;
                    draw_sources.extend(draws);
                }
            }
            return Ok((freed, draw_sources));
        }
        if registered==Some(EffectUpdate::Fragment(FragmentKind::Glass)) {
            //00418F00 binds247 and257..259 to the same0040B6E0.
            freed += usize::from(tick_glass_fragment(&mut self.records[slot], sine, cosine)?);
            return Ok((freed, draw_sources));
        }
        let record = &mut self.records[slot];
        if let Some(falling_kind)=crate::pc_effect_registry::update_address(kind)?
            .and_then(crate::pc_falling_effect::FallingKind::for_callback) {
            let age = i16::from_le_bytes(record[0x16..0x18].try_into().unwrap());
            let random_word = if age == 0 {
                let word = source
                    .as_deref_mut()
                    .ok_or("PC 0040a200 scene effect needs native RNG")?
                    .draw(if falling_kind==crate::pc_falling_effect::FallingKind::LargeSmoke{DrawSource::SceneLargeSmokePhase}else{DrawSource::SceneFragmentPhase})?;
                draw_sources.push(if falling_kind==crate::pc_falling_effect::FallingKind::LargeSmoke{DrawSource::SceneLargeSmokePhase}else{DrawSource::SceneFragmentPhase});
                Some(word)
            } else {
                None
            };
            let current = FallingEffect {
                age,
                phase: i16::from_le_bytes(record[0x1a..0x1c].try_into().unwrap()),
                y_fixed: i32::from_le_bytes(record[8..12].try_into().unwrap()),
            };
            let step = current.step_for_kind(falling_kind,random_word)?;
            record[0x16..0x18].copy_from_slice(&step.state.age.to_le_bytes());
            record[0x1a..0x1c].copy_from_slice(&step.state.phase.to_le_bytes());
            record[8..12].copy_from_slice(&step.state.y_fixed.to_le_bytes());
            if step.expired {
                record[0..4].copy_from_slice(&(-1i32).to_le_bytes());
                freed += 1;
            }
            return Ok((freed, draw_sources));
        }
        if matches!(kind, 0x366 | 0x367 | 0x368) {
            let age =
                i16::from_le_bytes(record[0x16..0x18].try_into().unwrap()).wrapping_add(1);
            record[0x16..0x18].copy_from_slice(&age.to_le_bytes());
            if age > if kind == 0x366 { 0x0d } else { 0x1b } {
                record[0..4].copy_from_slice(&(-1i32).to_le_bytes());
                freed += 1;
            }
            let fall =
                i16::from_le_bytes(record[0x1a..0x1c].try_into().unwrap()).wrapping_add(1);
            record[0x1a..0x1c].copy_from_slice(&fall.to_le_bytes());
            let y = i32::from_le_bytes(record[8..12].try_into().unwrap())
                .wrapping_add(i32::from(fall).wrapping_mul(-0x8000));
            record[8..12].copy_from_slice(&y.to_le_bytes());
            return Ok((freed, draw_sources));
        }
        if kind == 0x25e {
            let age =
                i16::from_le_bytes(record[0x16..0x18].try_into().unwrap()).wrapping_add(1);
            record[0x16..0x18].copy_from_slice(&age.to_le_bytes());
            if age > 7 {
                record[0..4].copy_from_slice(&(-1i32).to_le_bytes());
                freed += 1;
            }
            return Ok((freed, draw_sources));
        }
        if !matches!(kind, 0 | 1 | 6 | 7) {
            return Ok((freed, draw_sources));
        }
        let angle = u16::from_le_bytes(record[16..18].try_into().unwrap()) as usize;
        let (&sin, &cos) = sine
            .get(angle)
            .zip(cosine.get(angle))
            .ok_or_else(|| format!("missing PC trigonometric table entry {angle}"))?;
        let magnitude = i16::from_le_bytes(record[24..26].try_into().unwrap()) as i32;
        let x = i32::from_le_bytes(record[4..8].try_into().unwrap());
        let y = i32::from_le_bytes(record[8..12].try_into().unwrap());
        let z = i32::from_le_bytes(record[12..16].try_into().unwrap());
        let x = x.wrapping_add(((sin as i32).wrapping_mul(magnitude)) >> 1);
        let z = z.wrapping_sub(((cos as i32).wrapping_mul(magnitude)) >> 1);
        let mut vertical = i16::from_le_bytes(record[32..34].try_into().unwrap());
        if vertical > -0x100 {
            vertical = vertical.wrapping_sub(2);
            record[32..34].copy_from_slice(&vertical.to_le_bytes());
        }
        let y = y.wrapping_sub((vertical as i32).wrapping_mul(0x8000));
        record[4..8].copy_from_slice(&x.to_le_bytes());
        record[8..12].copy_from_slice(&y.to_le_bytes());
        record[12..16].copy_from_slice(&z.to_le_bytes());
        if y > 0 {
            record[0..4].copy_from_slice(&(-1i32).to_le_bytes());
            freed += 1;
        }
        let age = i16::from_le_bytes(record[26..28].try_into().unwrap());
        if age < 0x3f {
            record[26..28].copy_from_slice(&age.wrapping_add(1).to_le_bytes());
        }
        Ok((freed, draw_sources))
    }
}

/// `0040b6e0`: three updates of age delay motion, then the glass falls
/// until its fixed-point Y crosses the ground plane.
fn tick_glass_fragment(
    row: &mut [u8; PARTICLE_RECORD_BYTES],
    sine: &[i16],
    cosine: &[i16],
) -> Result<bool, String> {
    let age = i16::from_le_bytes(row[0x1a..0x1c].try_into().unwrap());
    let mut freed = false;
    if age > 2 {
        let angle = u16::from_le_bytes(row[0x10..0x12].try_into().unwrap()) as usize;
        let (&sin, &cos) = sine.get(angle).zip(cosine.get(angle))
            .ok_or("PC glass fragment angle outside trig table")?;
        let speed = i16::from_le_bytes(row[0x18..0x1a].try_into().unwrap());
        let x = i32::from_le_bytes(row[4..8].try_into().unwrap())
            .wrapping_add((i32::from(sin).wrapping_mul(i32::from(speed))) >> 1);
        let z = i32::from_le_bytes(row[12..16].try_into().unwrap())
            .wrapping_sub((i32::from(cos).wrapping_mul(i32::from(speed))) >> 1);
        let vertical = i16::from_le_bytes(row[0x20..0x22].try_into().unwrap());
        let vertical = if vertical > -0x100 { vertical.wrapping_sub(6) } else { vertical };
        let y = i32::from_le_bytes(row[8..12].try_into().unwrap())
            .wrapping_add(i32::from(vertical).wrapping_mul(-0x8000));
        let roll = i16::from_le_bytes(row[0x12..0x14].try_into().unwrap()).wrapping_add(0x460);
        let pitch = i16::from_le_bytes(row[0x14..0x16].try_into().unwrap()).wrapping_add(0x720);
        row[4..8].copy_from_slice(&x.to_le_bytes());
        row[8..12].copy_from_slice(&y.to_le_bytes());
        row[12..16].copy_from_slice(&z.to_le_bytes());
        row[0x12..0x14].copy_from_slice(&roll.to_le_bytes());
        row[0x14..0x16].copy_from_slice(&pitch.to_le_bytes());
        row[0x18..0x1a].copy_from_slice(&speed.wrapping_sub(4).to_le_bytes());
        row[0x20..0x22].copy_from_slice(&vertical.to_le_bytes());
        if y > 0 {
            row[..4].copy_from_slice(&(-1i32).to_le_bytes());
            freed = true;
        }
    }
    row[0x1a..0x1c].copy_from_slice(&age.wrapping_add(1).to_le_bytes());
    Ok(freed)
}

/// One 0040d960 scene-fragment callback. The callee can create a 0x25d
/// child in the same pool, which the caller may update later this frame.
fn tick_scene_fragment(
    pool: &mut [[u8; PARTICLE_RECORD_BYTES]; PARTICLE_SLOTS],
    slot: usize,
    sine: &[i16],
    cosine: &[i16],
    kind: crate::pc_effect_registry::FragmentKind,
) -> Result<Option<[i32; 3]>, String> {
    use crate::pc_effect_registry::FragmentKind;
    let wall=kind==FragmentKind::Wall;
    let wreck=kind==FragmentKind::Wreck;
    let row = &pool[slot];
    let angle = i16::from_le_bytes(row[0x10..0x12].try_into().unwrap()) as usize;
    let (sin, cos) = sine
        .get(angle)
        .zip(cosine.get(angle))
        .ok_or("PC scene fragment angle outside trig table")?;
    let speed = i16::from_le_bytes(row[0x18..0x1a].try_into().unwrap()) as i32;
    let x = i32::from_le_bytes(row[4..8].try_into().unwrap())
        .wrapping_sub((i32::from(*sin).wrapping_mul(speed)) >> if wall { 3 } else { 1 });
    let z = i32::from_le_bytes(row[12..16].try_into().unwrap())
        .wrapping_add((i32::from(*cos).wrapping_mul(speed)) >> if wall { 3 } else { 1 });
    let vertical = i16::from_le_bytes(row[0x20..0x22].try_into().unwrap()).wrapping_sub(if wreck{3}else{6});
    let y = i32::from_le_bytes(row[8..12].try_into().unwrap())
        .wrapping_add(i32::from(vertical).wrapping_mul(if wall { -0x2000 } else if wreck {-0x4000} else { -0x8000 }));
    let field12 = i16::from_le_bytes(row[0x12..0x14].try_into().unwrap()).wrapping_add(0x1180);
    let field14 = i16::from_le_bytes(row[0x14..0x16].try_into().unwrap()).wrapping_add(0x1c80);
    let age = i16::from_le_bytes(row[0x1a..0x1c].try_into().unwrap()).wrapping_add(1);
    let row = &mut pool[slot];
    row[4..8].copy_from_slice(&x.to_le_bytes());
    row[8..12].copy_from_slice(&y.to_le_bytes());
    row[12..16].copy_from_slice(&z.to_le_bytes());
    row[0x12..0x14].copy_from_slice(&field12.to_le_bytes());
    row[0x14..0x16].copy_from_slice(&field14.to_le_bytes());
    row[0x20..0x22].copy_from_slice(&vertical.to_le_bytes());
    if y > 0 {
        row[0..4].copy_from_slice(&(-1i32).to_le_bytes());
        crate::pc_car_final_effects::spawn_scene_model(pool, if wall { 0x37f } else { 0x37e }, [x, 0, z]);
    } else {
        row[0x1a..0x1c].copy_from_slice(&age.to_le_bytes());
        if age & 1 == 0 {
            if wall { return Ok(Some([x, y, z])); }
            crate::pc_car_final_effects::spawn_scene_model(pool, 0x25d, [x, y, z]);
        }
    }
    Ok(None)
}

/// PC `00408be0` actor reaction sound choice. Even a fixed sound ID draws
/// twice for pitch and volume. The `00442600` request itself is returned to
/// the audio subsystem instead of played here.
pub fn actor_impact_sound(actor_type: i16, rng: &mut PcRng) -> SoundRequest {
    let sound = crate::pc_combat_audio::actor_impact_sound(actor_type, || rng.next_word());
    SoundRequest { id: sound.id, volume: sound.volume, pitch: sound.pitch }
}








