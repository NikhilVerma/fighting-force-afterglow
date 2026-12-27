//! Response20 uses shared combat services; PC record layouts stay in the core.
use super::{Prop, StageRun, world_items::WorldItems, world_effects::WorldEffects};
use crate::{enemy_combat::CombatDirector, game_audio::SoundCueQueue};
use fighting_force_pc_core::pc_wall_gate::{self, Collision, Gate, Effects, Runtime};

struct Host<'a> {
    exe: &'a [u8], camera: i16, items: &'a mut WorldItems,
    effects: &'a mut WorldEffects, combat: &'a mut CombatDirector,
    sounds: &'a mut SoundCueQueue,
}
impl Runtime for Host<'_> {
    type Error = String;
    fn impact(&mut self, model: i32, point: [i32; 3]) -> Result<(), String> {
        self.items.spawn_impact_flash(model, point, self.camera)?; Ok(())
    }
    fn sound(&mut self, id: i32, volume: i32, pitch: i32) -> Result<(), String> {
        self.sounds.push(id, volume, pitch); Ok(())
    }
    fn random_word(&mut self) -> Result<u32, String> { Ok(self.combat.shared_random_word()) }
    fn fragment(&mut self, model: i32, point: [i32; 3], heading: i16) -> Result<(), String> {
        self.effects.fixture_directed_fragment(self.exe, model, point, heading, self.combat)
    }
    fn part(&mut self, model: i32, point: [i32; 3], heading: i16) -> Result<(), String> {
        self.items.spawn_loose_part(model, point, heading)?; Ok(())
    }
}

/// Projectile callers pass their already-adjusted counter and no attacker.
/// Melee and thrown-item callers retain the actor's break bonus.
pub(super) fn hit(prop: &mut Prop, hits_minus_one: i16, point: [i32; 3],
    bonus: Option<&mut i16>, run: &mut StageRun, exe: &[u8], camera: i16,
    items: &mut WorldItems, effects: &mut WorldEffects,
    combat: &mut CombatDirector, sounds: &mut SoundCueQueue,
) -> Result<bool, String> {
    let mut collision = Collision { hits_minus_one, code: i16::from(prop.collision_code) };
    let mut gate = Gate { model: prop.model_id,
        position: [prop.source_position.x, prop.bounce_y_fixed, prop.source_position.z],
        impact_timer: prop.impact_ticks, timer_1a: prop.smoke_ticks };
    let mut feedback = Effects { frames: run.prop_effect_frames, shake: run.prop_shake };
    let accepted = pc_wall_gate::hit(Some(&mut collision), Some(&mut gate), Some(point), bonus,
        &mut feedback, &mut Host { exe, camera, items, effects, combat, sounds })?;
    prop.model_id = gate.model; prop.impact_ticks = gate.impact_timer;
    prop.smoke_ticks = gate.timer_1a; prop.collision_code = collision.code as i8;
    prop.health = i32::from(collision.hits_minus_one) + 1;
    run.prop_effect_frames = feedback.frames; run.prop_shake = feedback.shake;
    Ok(accepted)
}


