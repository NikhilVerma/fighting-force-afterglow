//! Fixture damage services share the live item/effect pools and RNG.
use fighting_force_pc_core::pc_fixture_damage::{self,FixtureCollision,FixtureObject,FixtureWorld,FixtureRuntime,FragmentDraw};
use crate::{content::FixtureDefinition,enemy_combat::CombatDirector,game_audio::SoundCueQueue};
use super::{world_effects::WorldEffects,world_items::WorldItems};

struct Host<'a> {
    definition:&'a FixtureDefinition,exe:&'a [u8],camera:i16,
    items:&'a mut WorldItems,effects:&'a mut WorldEffects,
    combat:&'a mut CombatDirector,sounds:&'a mut SoundCueQueue,
}
impl FixtureRuntime for Host<'_> {
    type Error=String;
    fn impact(&mut self,model:i32,position:[i32;3])->Result<(),String> {
        self.items.spawn_impact_flash(model,position,self.camera)?;Ok(())
    }
    fn sound(&mut self,id:i32,volume:i32,pitch:i32)->Result<(),String> {
        self.sounds.push(id,volume,pitch);Ok(())
    }
    fn break_effect(&mut self,model:i32,position:[i32;3])->Result<(),String> {
        self.effects.prop_break_effect(model,position);Ok(())
    }
    fn draw(&mut self,_request:FragmentDraw)->Result<u32,String> {
        Ok(self.combat.shared_random_word())
    }
    fn standard_fragment(&mut self,model:i32,position:[i32;3])->Result<(),String> {
        self.effects.prop_fragment(self.exe,model,position,self.combat)
    }
    fn directed_fragment(&mut self,model:i32,position:[i32;3],side:i32)->Result<(),String> {
        self.effects.fixture_directed_fragment(self.exe,model,position,side as i16,self.combat)
    }
    fn rebuild_turnstile(&mut self,model:i32,anchor:[i16;2],_current:FixtureCollision)->Result<FixtureCollision,String> {
        let (prepared_anchor,replacement)=self.definition.replacement.as_ref().ok_or("fixture replacement was not loaded")?;
        if i32::from(replacement.model_reference)!=model || *prepared_anchor!=anchor {
            return Err("fixture moved outside its prepared source replacement".into());
        }
        Ok(*replacement)
    }
}

pub fn apply(collision:&mut FixtureCollision,object:&mut FixtureObject,contact:[i32;3],
    attacker_bonus:Option<&mut i16>,world:&mut FixtureWorld,definition:&FixtureDefinition,
    exe:&[u8],camera:i16,items:&mut WorldItems,effects:&mut WorldEffects,
    combat:&mut CombatDirector,sounds:&mut SoundCueQueue) -> Result<bool,String> {
    pc_fixture_damage::hit(Some(collision),Some(object),contact,attacker_bonus,world,
        &mut Host { definition,exe,camera,items,effects,combat,sounds })
}

/// Publish one fixture response through the shared gameplay and collision
/// owners. Melee supplies its actor bonus; projectile dispatch supplies None.
/// `hits_minus_one` is the value after the PC projectile pre-dispatch rule.
pub(super) fn apply_to_prop(
    prop: &mut super::Prop, hits_minus_one: i16, contact: [i32;3],
    attacker_bonus: Option<&mut i16>, run: &mut super::StageRun,
    definition: &FixtureDefinition, collision: &mut crate::world_collision::WorldCollision,
    camera: i16, items: &mut WorldItems, effects: &mut WorldEffects,
    combat: &mut CombatDirector, sounds: &mut SoundCueQueue,
) -> Result<bool,String> {
    let mut source=definition.initial;
    let bounds=prop.attack_shape.window_bounds(prop.collision_code)?;
    source.bounds=[bounds.min_x,bounds.max_x,bounds.min_z,bounds.max_z];
    source.hits_minus_one=hits_minus_one;
    source.code=i16::from(prop.collision_code);
    source.callback_index=collision.object_point_probe_selector(prop.collision_order)?;
    let mut object=FixtureObject {model:prop.model_id,
        position:[prop.source_position.x,prop.bounce_y_fixed,prop.source_position.z],
        impact_timer:prop.impact_ticks};
    let mut world=FixtureWorld {effect_flag:run.prop_effect_frames,shake:run.prop_shake};
    let accepted=apply(&mut source,&mut object,contact,attacker_bonus,&mut world,
        definition,collision.executable(),camera,items,effects,combat,sounds)?;
    collision.replace_object_rectangle(prop.collision_order,source.bounds,source.code)?;
    collision.set_object_point_probe_selector(prop.collision_order,source.callback_index)?;
    prop.model_id=object.model;prop.impact_ticks=object.impact_timer;
    prop.health=i32::from(source.hits_minus_one)+1;prop.collision_code=source.code as i8;
    let [min_x,max_x,min_z,max_z]=source.bounds;
    prop.attack_shape=crate::object_contact::ContactShape::Rectangle {
        min:[i32::from(min_x),i32::from(min_z)],max:[i32::from(max_x),i32::from(max_z)]};
    run.prop_effect_frames=world.effect_flag;run.prop_shake=world.shake;
    Ok(accepted)
}
