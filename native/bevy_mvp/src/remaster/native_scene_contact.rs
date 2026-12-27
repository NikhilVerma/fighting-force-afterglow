//! Physical callbacks on the actual expanded scene row. Record counters/gates
//! are independent owners:37CE0 passes a record AND its linked object pointer.
use super::super::{world_items::WorldItems, world_effects::WorldEffects};
use crate::{enemy_combat::CombatDirector,game_audio::SoundCueQueue,world_collision::FixedPoint};
use fighting_force_pc_core::{pc_collision_math,pc_scene_static_initializer::SourceSceneObject};

/// Borrow the selected record's actual+0C gate, not a linked Prop's gate.
/// These callbacks never read/write+10; future counter-based callbacks must
/// add an actual counter owner rather than fabricate a counter copy.
pub(super) struct ContactRecord<'a> {
    pub gate: &'a mut i16,
}
pub(super) struct SceneContactServices<'a> {
    pub exe: &'a [u8],
    pub camera:i16,
    pub items:&'a mut WorldItems,
    pub effects:&'a mut WorldEffects,
    pub combat:&'a mut CombatDirector,
    pub sounds:&'a mut SoundCueQueue,
}
#[derive(Clone,Copy)]
pub(super) struct Striker {
    pub slot:u8,
    pub position:FixedPoint,
    pub heading:u16,
}

/// Source43F590 and43F900 do not mutate record counter/gate. The caller
/// supplies their actual owners so an unrelated Prop cannot become a proxy.
/// `code` is captured from the live selected record before callback dispatch.
pub(super) fn dispatch(
    code:i8,
    scene:&mut SourceSceneObject,
    _record:ContactRecord<'_>,
    point:[i32;4],
    striker:Striker,
    services:SceneContactServices<'_>,
)->Result<i32,String>{
    match code {
        0|2|3=>Ok(0),
        8=>{
            super::super::bottle_dispenser::hit(
                FixedPoint{x:scene.position.x,z:scene.position.z},
                [point[0],point[1],point[2]],point[3]!=0,services.camera,
                services.items,services.effects,services.combat,services.sounds)?;
            Ok(2)
        }
        23=>{
            if striker.slot>=8{return Err("scene contact striker exceeds source actor slots".into())}
            //43F900:361 belongs to the64-row item pool, not111-row effects.
            services.items.spawn_impact_flash(0x361,[point[0],point[1],point[2]],services.camera)?;
            services.sounds.push(if point[3]==0{0x22}else{0x17},if point[3]==0{0xff}else{0xc0},0x1800);
            services.sounds.push(0xe9,0xff,0x1800);
            //Publish directly to the canonical row, in source write order.
            scene.initializer.at_18=40;
            scene.initializer.at_1c=i16::from(striker.slot);
            let angle=pc_collision_math::angle_and_distance(services.exe,
                striker.position.x>>16,striker.position.z>>16,
                scene.position.x>>16,scene.position.z>>16)?.angle_index as i16;
            //The source writes a SHORT+20, preserving the upper halfword.
            scene.initializer.at_20=(scene.initializer.at_20&!0xffff)|i32::from(angle as u16);
            scene.initializer.at_16=angle.wrapping_sub(striker.heading as i16).wrapping_mul(4).clamp(-512,512);
            Ok(0)
        }
        _=>Err(format!("canonical scene physical callback{code} not joined")),
    }
}



///Whole canonical pool boundary for callbacks such as24 that unlink/mutate a
///second expanded scene row. One-row callbacks keep their existing API.
pub(super) fn dispatch_rows(code:i8,rows:&mut[SourceSceneObject],slot:usize,record:ContactRecord<'_>,point:[i32;4],striker:Striker,
    services:SceneContactServices<'_>)->Result<i32,String>{
    if code==24{return super::super::cafe_table_response::hit(rows,slot,point,
        Some(super::super::cafe_table_response::Striker{slot:striker.slot,position:striker.position}),
        services.exe,services.camera,services.items,services.sounds)}
    let row=rows.get_mut(slot).ok_or("canonical scene callback row missing")?;
    dispatch(code,row,record,point,striker,services)
}
