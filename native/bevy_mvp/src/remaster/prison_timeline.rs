//! PC00418b90's two-phase prison epilogue. Pure native output, no actor shadow.
use super::{cinematic_assets::{Cinematic,NativeCinematicAssets},cinematic_track::{CameraSample,ObjectSample}};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct CinematicObject {pub model:i32,pub pose:ObjectSample}
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct PrisonFrame {pub camera:CameraSample,pub objects:Vec<CinematicObject>}
pub(crate) fn frame(assets:&NativeCinematicAssets,tick:usize,prison:CinematicObject)->Result<PrisonFrame,String>{
    if assets.cinematic!=Cinematic::Prison{return Err("prison timeline requires actual C11 resources".into())}
    if tick>=600{return Err("prison timeline ended at authored tick600".into())}
    //00417490 fills these slots. 00418b90 samples objects from slots1..6, then moves slot7 to the camera.
    let &[opening_camera,helicopter_a,helicopter_b,light_a,light_b,light_c,light_d,closing_camera]=assets.cinematic.tracks()?
        else{return Err("prison timeline requires eight ordered C11/C12 tracks".into())};
    let track=|name:&str|assets.tracks.get(name).ok_or_else(||format!("missing cinematic track{name}"));
    let sample=|name:&str,index:usize|track(name)?.object(index);
    if tick<300{
        if prison.model!=0x1c3{return Err("prison opening requires original static PRISON01 object".into())}
        let camera=track(opening_camera)?.camera(tick,600)?;
        let mut objects=vec![prison];
        for (model,name) in [(0x356,helicopter_a),(0x356,helicopter_b),(0x1c4,light_a),
            (0x1c4,light_b),(0x1c4,light_c),(0x1c4,light_d)]{objects.push(CinematicObject{model,pose:sample(name,tick)?});}
        Ok(PrisonFrame{camera,objects})
    }else{
        let camera=track(closing_camera)?.camera(tick-300,600)?;
        Ok(PrisonFrame{camera,objects:vec![
            CinematicObject{model:0x1c1,pose:ObjectSample{position:[0;3],yaw:0,pitch:0,roll:0}},
            CinematicObject{model:0x1c5,pose:ObjectSample{position:[0xf00000,0x280000,0],yaw:0x2000,pitch:0,roll:0}}]})
    }
}


