//! Native services for the shared PC collision-code-21 explosive callback.
use super::{world_effects::WorldEffects, world_items::WorldItems};
use crate::{enemy_combat::CombatDirector, game_audio::SoundCueQueue};
use fighting_force_pc_core::pc_explosive_prop::{
    self, ExplosiveCollision, ExplosiveObject, ExplosiveOutcome, ExplosiveRuntime, ExplosiveWorld,
};

struct Host<'a> {
    exe: &'a [u8],
    camera: i16,
    items: &'a mut WorldItems,
    effects: &'a mut WorldEffects,
    combat: &'a mut CombatDirector,
    sounds: &'a mut SoundCueQueue,
}
impl ExplosiveRuntime for Host<'_> {
    type Error = String;
    fn impact(&mut self, model: i32, point: [i32; 3]) -> Result<(), String> {
        self.items.spawn_impact_flash(model, point, self.camera)?;
        Ok(())
    }
    fn sound(&mut self, id: i32, volume: i32, pitch: i32) -> Result<(), String> {
        self.sounds.push(id, volume, pitch);
        Ok(())
    }
    fn blast(&mut self, model: i32, point: [i32; 3]) -> Result<(), String> {
        self.effects.prop_break_effect(model, point);
        Ok(())
    }
    fn fragment_choice(&mut self) -> Result<u32, String> {
        Ok(self.combat.shared_random_word())
    }
    fn fragment(&mut self, model: i32, point: [i32; 3]) -> Result<(), String> {
        self.effects
            .prop_fragment(self.exe, model, point, self.combat)
    }
    fn particle(&mut self, point: [i32; 3], heading: i16) -> Result<(), String> {
        self.effects.prop_hit_particle(point, heading, self.combat)
    }
}

pub fn apply(
    collision: &mut ExplosiveCollision,
    object: &mut ExplosiveObject,
    contact: [i32; 4],
    attacker: Option<(&mut i16, i16)>,
    world: &mut ExplosiveWorld,
    exe: &[u8],
    camera: i16,
    items: &mut WorldItems,
    effects: &mut WorldEffects,
    combat: &mut CombatDirector,
    sounds: &mut SoundCueQueue,
) -> Result<ExplosiveOutcome, String> {
    pc_explosive_prop::hit(
        Some(collision),
        Some(object),
        contact,
        attacker,
        world,
        &mut Host {
            exe,
            camera,
            items,
            effects,
            combat,
            sounds,
        },
    )
}

/// Publish the shared callback's state to the normal native prop/stage owners.
/// Projectile callers that force the hit counter first must publish that source
/// counter to prop.health before invoking this helper.
pub fn apply_to_prop(
    prop: &mut crate::game::Prop,
    contact: [i32; 4],
    attacker: Option<(&mut i16, i16)>,
    run: &mut crate::stage_flow::StageRun,
    exe: &[u8],
    camera: i16,
    items: &mut WorldItems,
    effects: &mut WorldEffects,
    combat: &mut CombatDirector,
    sounds: &mut SoundCueQueue,
) -> Result<ExplosiveOutcome, String> {
    let mut collision = ExplosiveCollision {
        hits_minus_one: (prop.health - 1) as i16,
        collision_code: i16::from(prop.collision_code),
    };
    let mut object = ExplosiveObject {
        model: prop.model_id,
        position: [
            prop.source_position.x,
            prop.bounce_y_fixed,
            prop.source_position.z,
        ],
    };
    let mut world = ExplosiveWorld {
        effect_frames: run.prop_effect_frames,
        shake: run.prop_shake,
        script_locked: run.scripted_sequence.state.script_locked,
    };
    let result = apply(
        &mut collision,
        &mut object,
        contact,
        attacker,
        &mut world,
        exe,
        camera,
        items,
        effects,
        combat,
        sounds,
    )?;
    prop.health = i32::from(collision.hits_minus_one) + 1;
    prop.collision_code = collision.collision_code as i8;
    prop.model_id = object.model;
    run.prop_effect_frames = world.effect_frames;
    run.prop_shake = world.shake;
    run.scripted_sequence.state.script_locked = world.script_locked;
    Ok(result)
}
