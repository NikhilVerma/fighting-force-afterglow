//!420EF0 scene-bottle motion. The canonical scene row stays in SequenceObjects
//!until source actually creates its broken-bottle WorldItems pickup.
use fighting_force_pc_core::{pc_scene_static_initializer::SourceSceneObject,pc_collision_math};
use super::world_items::WorldItems;
use crate::{car_breakout::BreakoutPickupSpawn,game_audio::SoundCueQueue};
///`blocked` is437480's live map query (nonzero meansblocked). The two calls
///are conditional and ordered; the caller must not replace them with one
///precomputed collision result. No RNG is consumed by this callback.
pub(super) fn advance(row:&mut SourceSceneObject,exe:&[u8],mut blocked:impl FnMut([i32;2])->Result<bool,String>,
    items:&mut WorldItems,sounds:&mut SoundCueQueue)->Result<(),String>{
    let speed=row.initializer.at_18;
    if speed<=0{
        if row.initializer.at_1a==0{return Ok(())}
        let replacement=match row.model_id{0x1d9=>Some(0x1df),0x1da|0x1db=>Some(0x1e1),_=>None};
        if let Some(model)=replacement{items.spawn_bouncing_pickup(BreakoutPickupSpawn{model_id:model,
            position:[row.position.x,0,row.position.z],heading:row.orientation.yaw as i16,
            use_count:fighting_force_pc_core::pc_stage_initial_state::item_default_use_count(model as i16)as i16,
            source_field_18:0,source_field_20:0,source_field_22:0});}
        row.model_id=0x37;return Ok(())
    }
    let mut flags=(row.initializer.at_20>>16)as i16;
    if flags&1!=0&&!blocked([row.position.x,row.position.z])?{
        flags=flags.wrapping_sub(1);row.initializer.at_20=(row.initializer.at_20&0xffff)|((i32::from(flags as u16))<<16);
    }
    let angle=usize::from(row.orientation.yaw>>5)&0x7ff;
    let proposed=[row.position.x.wrapping_add(pc_collision_math::sin(exe,angle)?.wrapping_mul(i32::from(speed)).wrapping_mul(2)),
        row.position.z.wrapping_sub(pc_collision_math::cos(exe,angle)?.wrapping_mul(i32::from(speed)).wrapping_mul(2))];
    if flags!=0||!blocked(proposed)?{row.position.x=proposed[0];row.position.z=proposed[1];}
    let vertical=row.initializer.at_20 as i16;
    row.position.y=row.position.y.wrapping_add(i32::from(vertical)<<16);
    let next=vertical.wrapping_add(1);
    row.initializer.at_20=(row.initializer.at_20&!0xffff)|i32::from(next as u16);
    if row.position.y>0{
        if row.initializer.at_1e==0{sounds.push(0xdf,0xff,0x1800);}
        row.initializer.at_1e=row.initializer.at_1e.wrapping_add(1);
        row.initializer.at_18=speed>>2;row.position.y=0;
        let bounce=-(next>>1);
        row.initializer.at_20=(row.initializer.at_20&!0xffff)|i32::from(bounce as u16);
    }
    Ok(())
}

