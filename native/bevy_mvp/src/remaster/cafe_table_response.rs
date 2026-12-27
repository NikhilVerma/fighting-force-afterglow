//!43FA00/421030 café-table response on canonical expanded scene rows.
//!The linked1D9 is a scene child from41C330, never a WorldItems allocation.
use fighting_force_pc_core::{pc_scene_static_initializer::SourceSceneObject,pc_collision_math};
use super::world_items::WorldItems;
use crate::{game_audio::SoundCueQueue,world_collision::FixedPoint};
#[derive(Clone,Copy)]pub(super) struct Striker{pub slot:u8,pub position:FixedPoint}
///The dispatcher already owns the valid selected maprecord. A null actor is
///source's ordinary no-op, including noimpact/audio/table writes.
pub(super) fn hit(rows:&mut[SourceSceneObject],table:usize,point:[i32;4],actor:Option<Striker>,exe:&[u8],camera:i16,
    items:&mut WorldItems,sounds:&mut SoundCueQueue)->Result<i32,String>{
    let Some(actor)=actor else{return Ok(0)};
    if actor.slot>=8{return Err("table striker outside source actor slots".into())}
    let row=rows.get_mut(table).ok_or("canonical café table row missing")?;
    items.spawn_impact_flash(0x361,[point[0],point[1],point[2]],camera)?;
    sounds.push(0x86,0x506,0x1900);sounds.push(if point[3]==0{0x22}else{0x17},if point[3]==0{0xff}else{0xc0},0x1800);
    let angle=pc_collision_math::angle_and_distance(exe,row.position.x>>16,row.position.z>>16,actor.position.x>>16,actor.position.z>>16)?.angle_index as u16;
    let sector=angle.wrapping_add(0x100)&0x7ff;
    row.initializer.at_18=0x60;row.initializer.at_1a=if sector<0x200||(0x400..0x600).contains(&sector){1}else{0};
    row.initializer.at_16=if sector<0x400{0x3ff}else{0x7ff};row.initializer.at_1c=0x2000;
    let child=row.initializer.at_1e;
    if child!=-1{
        let child=usize::try_from(child).map_err(|_|"negative café child scene index")?;
        if child==table{return Err("café table links its own scene row".into())}
        let row=rows.get_mut(child).ok_or("linked café child row missing")?;
        row.initializer.at_1a=1;row.initializer.at_18=12;
        //43FB3F short+20, then43FB93 short+22; preserve untouchedhalf at
        //each write rather than clobbering unrelatedpackedstate prematurely.
        row.initializer.at_20=(row.initializer.at_20&!0xffff)|i32::from(0xfff8u16);
        row.orientation.yaw=sector.wrapping_add(0x300).wrapping_mul(0x20);
        row.initializer.at_1c=i16::from(actor.slot);row.initializer.at_1e=0;
        row.initializer.at_20=(row.initializer.at_20&0xffff)|0x0001_0000;
        rows[table].initializer.at_1e=-1;
    }
    Ok(0)
}
///421030: only positive amplitude advances; orientations remain untouched once
///it reaches0. Phase/acceleration are source signedshort owners, not new clocks.
pub(super) fn advance(row:&mut SourceSceneObject,exe:&[u8])->Result<(),String>{
    let amplitude=row.initializer.at_18;if amplitude<=0{return Ok(())}
    let phase=row.initializer.at_16;let value=(pc_collision_math::sin(exe,phase as usize)?.wrapping_mul(i32::from(amplitude))>>12)as u16;
    if row.initializer.at_1a==0{row.orientation.pitch=0;row.orientation.roll=value}else{row.orientation.pitch=value;row.orientation.roll=0}
    let acceleration=row.initializer.at_1c;row.initializer.at_1c=acceleration.wrapping_add(0x1ff);
    row.initializer.at_16=phase.wrapping_add(acceleration>>7)&0x7ff;row.initializer.at_18=amplitude.wrapping_sub(2);Ok(())
}

