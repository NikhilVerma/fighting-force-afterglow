//! PC object-response8 (0043f590): hit feedback and a capped TOKEN.MOD (0x202) drop.
//! The compatibility module name is historical; this is a subway token,
//! not a drink. SODACAN/SODACAN2 are distinct models0x200/0x201.
//! The fixture does not lose health or change model in the source callback.
use super::{world_items::WorldItems,world_effects::WorldEffects};
use crate::world_collision::FixedPoint;
use crate::{car_breakout::BreakoutPickupSpawn,enemy_combat::CombatDirector,game_audio::SoundCueQueue};

pub(super) fn hit(position:FixedPoint,point:[i32;3],projectile_sound:bool,camera:i16,
    items:&mut WorldItems,effects:&mut WorldEffects,combat:&mut CombatDirector,
    sounds:&mut SoundCueQueue)->Result<(),String> {
    items.spawn_impact_flash(0x361,point,camera)?;
    for _ in 0..8 { effects.prop_hit_particle(point,0x200,combat)?; }
    sounds.push(if projectile_sound {0x17}else{0x22},
        if projectile_sound {0xc0}else{0xff},0x1800);
    if items.slots.iter().filter(|item|item.model_id==0x202).count()>=4 {return Ok(());}
    let slot=items.spawn_bouncing_pickup(BreakoutPickupSpawn {
        model_id:0x202,position:[position.x,-0x80_0000,
            position.z.wrapping_sub(0x20_0000)],heading:camera,
        use_count:0,source_field_18:0,source_field_20:0,source_field_22:1,
    });
    // 00431160 is followed by all three caller draws even when full.
    let speed=(combat.shared_random_word()&0xf) as i16+0x30;
    let vertical=(combat.shared_random_word()&0xf) as i16+0x40;
    let heading=((combat.shared_random_word()&0xfff) as i16).wrapping_add(0xb800u16 as i16);
    if let Some(slot)=slot {
        items.set_pickup_launch(slot,speed,vertical);
        items.set_pickup_heading(slot,heading);
    }
    Ok(())
}



