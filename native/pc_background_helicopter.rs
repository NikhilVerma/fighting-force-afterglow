//! Background HELCOP callback00407880. Distinct from the409750 flight controller.
use crate::{pc_collision_math::sin,pc_scene_static_initializer::SourceSceneObject};
pub trait HelicopterAudio{
    fn play_loop(&mut self,sample:i32,volume:i32,pitch:i32)->Result<i32,String>;
    ///420CA0 spatialization then442740, at the PRE-movement pose.
    fn update_loop(&mut self,handle:i32,position:[i32;3])->Result<(),String>;
}
pub fn advance(exe:&[u8],row:&mut SourceSceneObject,player:[i32;2],audio:&mut impl HelicopterAudio)->Result<(),String>{
    if row.initializer.at_16==0{
        let returned=audio.play_loop(0xf4,0xff,0x1800)?;
        row.initializer.at_16=returned.wrapping_add(1) as i16;
    }else{audio.update_loop(i32::from(row.initializer.at_16)-1,[row.position.x,row.position.y,row.position.z])?;}
    match row.initializer.at_1e{
        1=>{
            row.position.y=0xfa240000u32 as i32;
            let angle=(i32::from(row.orientation.yaw as i16)+0x6000)>>5;
            row.position.x=player[0].wrapping_add(sin(exe,((angle+0x200)&0x7ff)as usize)?.wrapping_mul(25000));
            row.position.z=player[1].wrapping_add(sin(exe,(angle&0x7ff)as usize)?.wrapping_mul(25000));
            row.initializer.at_1c=row.initializer.at_1c.wrapping_add(0x100);
            row.orientation.yaw=row.orientation.yaw.wrapping_add(0x40);row.orientation.roll=0xf800;
            return Ok(());
        },
        2=>{
            row.position.y=0xfa240000u32 as i32;row.position.x=row.position.x.wrapping_add(0x780000);
            row.position.z=player[1].wrapping_add(0xfa00000);row.initializer.at_1c=row.initializer.at_1c.wrapping_add(0x100);
            row.orientation.pitch=0x400;row.orientation.yaw=0x4000;return Ok(());
        },_=>{}
    }
    let phase=row.initializer.at_1a;row.position.y=0xf4480000u32 as i32;row.initializer.at_18=200;
    if phase<2{
        if (row.orientation.roll as i16)<0{row.orientation.roll=row.orientation.roll.wrapping_add(0x400);}
        if (phase==0&&row.position.z< -0x9600000)||(phase==1&&row.position.z>0x3e800000){row.initializer.at_1a=2;}
    }else if phase==2{
        row.orientation.yaw=row.orientation.yaw.wrapping_add(0x100);
        if (row.orientation.roll as i16)> -0x1000{row.orientation.roll=row.orientation.roll.wrapping_sub(0x140);}
        let index=(row.orientation.yaw>>5)&0x7ff;
        if index==0{row.initializer.at_1a=0;}if index==0x400{row.initializer.at_1a=1;}
    }
    let angle=(i32::from(row.orientation.yaw as i16)>>5)&0x7ff;
    row.position.x=row.position.x.wrapping_add(sin(exe,angle as usize)?.wrapping_mul(200));
    row.position.z=row.position.z.wrapping_sub(sin(exe,((angle+0x200)&0x7ff)as usize)?.wrapping_mul(200));
    row.initializer.at_1c=row.initializer.at_1c.wrapping_add(0x100);Ok(())
}
