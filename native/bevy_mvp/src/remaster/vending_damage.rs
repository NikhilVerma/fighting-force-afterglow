//! PC0043E800 machine damage: drinks, information kiosk and fountain. Content selects collision response 17;
//! the same item, effect and audio services are shared with ordinary combat.
use super::{Prop, world_items::WorldItems,
    world_effects::WorldEffects};
use crate::{car_breakout::BreakoutPickupSpawn, enemy_combat::CombatDirector, game_audio::SoundCueQueue};
use fighting_force_pc_core::pc_object_interactions::vending_can_heading;

/// Returns false for other code-17 machines whose branches are not translated
/// here. Never apply drink-machine rules to an unknown fixture model.
pub(super) fn hit(prop: &mut Prop, contact: [i32; 3], attacker_heading: i16, projectile_contact: bool,
    bonus: &mut i16, exe: &[u8], camera: i16, items: &mut WorldItems,
    effects: &mut WorldEffects, combat: &mut CombatDirector,
    sounds: &mut SoundCueQueue) -> Result<bool, String> {
    hit_optional_actor(prop,contact,Some((attacker_heading,bonus)),projectile_contact,exe,camera,items,effects,combat,sounds)
}
///The source permits a null attacker: heading0 and no bonus writes. The old
///API above remains the compatibility path for callers with an actual actor.
pub(super) fn hit_optional_actor(prop:&mut Prop,contact:[i32;3],mut actor:Option<(i16,&mut i16)>,projectile_contact:bool,
    exe:&[u8],camera:i16,items:&mut WorldItems,effects:&mut WorldEffects,combat:&mut CombatDirector,sounds:&mut SoundCueQueue)->Result<bool,String>{
    if !matches!(prop.model_id,0x282..=0x286|0x289|0x2a0..=0x2a2){return Ok(false)}
    if matches!(prop.model_id,0x286|0x2a2){return Ok(true)}
    let original_model=prop.model_id;
    let attacker_heading=actor.as_ref().map_or(0,|(heading,_)|*heading);
    prop.impact_ticks = 0x10;
    items.spawn_impact_flash(0x361, contact, camera)?;
    for _ in 0..8 { effects.prop_hit_particle(contact, attacker_heading, combat)?; }
    sounds.push(if projectile_contact { 0x17 } else { 0x22 }, if projectile_contact { 0xc0 } else { 0xff }, 0x1800);
    sounds.push(0x86, 0x60, 0x1800);
    //Prop.health is the native normalized map counter+1. Source decrements
    //a signed SHORT and tests the wrapped result, including−32768→32767.
    let counter=i16::try_from(prop.health.checked_sub(1).ok_or("machine counter normalization overflow")?)
        .map_err(|_|"machine physical counter exceeds source signed short")?.wrapping_sub(1);
    prop.health=i32::from(counter)+1;
    if counter>=0{return Ok(true)}
    let pitch = (combat.shared_random_word() & 0x1ff) as i32 + 0x1a00;
    sounds.push(0x73, 0xa0, pitch);
    prop.model_id += 1;
    let counter=counter.wrapping_add(2).wrapping_add(if original_model==0x2a0{2}else{0});
    prop.health=i32::from(counter)+1;
    let x = prop.source_position.x;
    let z = prop.source_position.z;
    if original_model==0x289{
        if let Some((_,bonus))=actor.as_mut(){**bonus=(**bonus).wrapping_add(1);}
        prop.model_id=0x286;
        fragments(effects,combat,exe,[x,-0x40_0000,z])?;
        let heading=((combat.shared_random_word()&0x1fff)as i16).wrapping_add(0xb000u16 as i16);
        let uses=fighting_force_pc_core::pc_stage_initial_state::item_default_use_count(0x20f);
        let slot=items.spawn_bouncing_pickup(BreakoutPickupSpawn{model_id:0x20f,position:[x,-0x70_0000,z],heading,
            use_count:uses as i16,source_field_18:0,source_field_20:0,source_field_22:1});
        let speed=(combat.shared_random_word()&0xf)as i16+0x40;
        let vertical=(combat.shared_random_word()&0xf)as i16+0x60;
        if let Some(slot)=slot{items.set_pickup_launch(slot,speed,vertical);}
        //Source writes this before the shared286 branch overwrites itF0;
        //the fourth caller draw still belongs to the shared RNG timeline.
        prop.smoke_ticks=((combat.shared_random_word()&0x3ff)+0x300)as i16;
    }
    if matches!(prop.model_id,0x286|0x2a2){
        if let Some((_,bonus))=actor.as_mut(){**bonus=(**bonus).wrapping_add(1);}
        prop.impact_ticks = 0;
        prop.smoke_ticks = 0xf0;
        fragments(effects, combat, exe, [x, -0x40_0000, z])?;
        for _ in 0..0x20 {
            let dx = (combat.shared_random_word() & 0x7f) as i32 - 0x40;
            let dz = (combat.shared_random_word() & 0x7f) as i32 - 0x40;
            let dy = (combat.shared_random_word() & 0x7f) as i32 - 0x40;
            effects.machine_smoke([x.wrapping_add(dx << 16), (-0xa0 - dy) << 16,
                z.wrapping_add(dz << 16)], combat)?;
        }
        // Source 00431290 initializes this final falling panel from its item
        // model defaults. Use that same table rather than a tuned lifetime.
        let heading = ((combat.shared_random_word() & 0x1fff) as i16).wrapping_add(0xb000u16 as i16);
        let uses = fighting_force_pc_core::pc_stage_initial_state::item_default_use_count(0x1eb);
        let slot = items.spawn_bouncing_pickup(BreakoutPickupSpawn {
            model_id: 0x1eb, position: [x, -0x50_0000, z], heading,
            use_count: uses as i16, source_field_18: 0, source_field_20: 0, source_field_22: 1,
        });
        // These draws belong to the caller and happen even if the item pool
        // is full; only the original's out-of-bounds writes are discarded.
        let speed = (combat.shared_random_word() & 0xf) as i16 + 0x46;
        let vertical = (combat.shared_random_word() & 0xf) as i16 + 0x60;
        if let Some(slot) = slot { items.set_pickup_launch(slot, speed, vertical); }
        return Ok(true);
    }
    if prop.model_id == 0x285 {
        fragments(effects, combat, exe, [x, -0x80_0000, z])?;
    } else if matches!(prop.model_id, 0x283 | 0x284) {
        for _ in 0..(prop.model_id - 0x282) {
            // 00431160 allocates before its two caller RNG draws. A full
            // pool still consumes both words and advances the heading cursor.
            let slot = items.spawn_bouncing_pickup(BreakoutPickupSpawn {
                model_id: 0x200, position: [x, -0x50_0000, z], heading: camera,
                use_count: 0, source_field_18: 0, source_field_20: 0, source_field_22: 1,
            });
            let speed = (combat.shared_random_word() & 0xf) as i16 + 0x30;
            let vertical = (combat.shared_random_word() & 0xf) as i16 + 0x40;
            let heading = vending_can_heading(exe, items.vending_spray_cursor)?;
            items.vending_spray_cursor = (items.vending_spray_cursor + 1) & 3;
            if let Some(slot) = slot {
                items.set_pickup_launch(slot, speed, vertical);
                items.set_pickup_heading(slot, heading);
            }
        }
    }
    for _ in 0..0x10 {
        let dz = (combat.shared_random_word() & 0x7f) as i32 - 0x40;
        let dy = (combat.shared_random_word() & 0x7f) as i32 - 0x40;
        effects.machine_smoke([x.wrapping_sub(0x60_0000), (-0xa0 - dy) << 16,
            z.wrapping_add(dz << 16)], combat)?;
        let dx = (combat.shared_random_word() & 0x7f) as i32 - 0x40;
        let dy = (combat.shared_random_word() & 0x7f) as i32 - 0x40;
        effects.machine_smoke([x.wrapping_add(dx << 16), (-0xa0 - dy) << 16,
            z.wrapping_add(0x60_0000)], combat)?;
    }
    Ok(true)
}
fn fragments(effects: &mut WorldEffects, combat: &mut CombatDirector,
    exe: &[u8], position: [i32; 3]) -> Result<(), String> {
    for _ in 0..2 {
        for side in [0x180, 0x280] {
            let model = 0x38a + (combat.shared_random_word() & 3) as i32;
            effects.fixture_directed_fragment(exe, model, position, side, combat)?;
        }
    }
    Ok(())
}


