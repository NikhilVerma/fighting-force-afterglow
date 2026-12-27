//!4378B0 actor-region callbacks. Runtime callback type is record+8, not
//!physical collision control+12. File layouts and original addresses stay here.
use crate::pc_collision_math;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Callback{None,Light(u8),Rail{heading:u16,direction:u8},KeyGate}
pub fn callback(code:i16)->Result<Callback,String>{Ok(match code{
    0|1|6|13..=24|26..=35|37=>Callback::None,
    2..=5|11|12|36|38|39=>Callback::Light(code as u8),
    7=>Callback::Rail{heading:0x200,direction:4},8=>Callback::Rail{heading:0x600,direction:8},
    9=>Callback::Rail{heading:0,direction:1},10=>Callback::Rail{heading:0x400,direction:2},25=>Callback::KeyGate,
    _=>return Err(format!("4378B0 callback type{code} outside initialized table")),
})}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct OrientedObject{pub center:[i32;2],pub heading:u16}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Shape{
    Rectangle{min:[i32;2],max:[i32;2]},
    Oriented{half:[i32;2],object:Option<OrientedObject>},
    Circle{center:[i32;2],radius:i32},
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Region{NoCallback,Active{callback_type:i16,shape:Shape}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ScanOutcome{Complete,StoppedAtUnlinkedOriented(usize)}
pub trait RegionHost{
    fn record_count(&self)->usize;
    fn record(&self,index:usize)->Result<Region,String>;
    fn position(&self)->Result<[i32;2],String>;
    fn heading(&self)->Result<i16,String>;
    fn light(&mut self,rgb:[i8;3])->Result<(),String>;
    fn rail(&mut self,record:usize,heading:u16,direction:u8)->Result<(),String>;
    fn key_gate(&mut self,record:usize)->Result<(),String>;
}
pub fn facing(heading:i16,required:u16)->bool{match required{
    0=>heading>0x780||heading<0x80,0x200=>0x180<heading&&heading<0x280,
    0x400=>0x380<heading&&heading<0x480,0x600=>0x580<heading&&heading<0x680,_=>false,
}}
pub fn light_strength(exe:&[u8])->Result<i16,String>{
    let at=crate::pc_level_data::pe_offset(exe,0x46780c)?;
    Ok(i16::from_le_bytes(exe.get(at..at+2).ok_or("4378B0 light strength absent")?.try_into().unwrap()))
}
fn rgb(code:u8,shape:Shape,position:[i32;2],strength:i16)->Result<[i8;3],String>{
    let value=if code==11{
        let Shape::Rectangle{min,max}=shape else{return Err("40E640 requires authored rectangle".into())};
        let center=min[1].wrapping_add(max[1])>>1;let radius=max[1].wrapping_sub(center);
        if radius==0{return Err("40E640 zero-width region".into())}
        radius.wrapping_sub(position[1].wrapping_sub(center).wrapping_abs()).wrapping_mul(0x50)/radius
    }else{
        let Shape::Circle{center,radius}=shape else{return Err(format!("region lighting{code} requires authored circle"))};
        if radius==0{return Err("region lighting zero radius".into())}
        let distance=pc_collision_math::approximate_distance(position[0],position[1],center[0],center[1]);
        let scale=match code{2=>0x40,4=>0x80,5=>0x20,36=>i32::from(strength),_=>0x50};
        radius.wrapping_sub(distance).wrapping_mul(scale)/radius
    };
    let b=|x:i32|x as i8;
    Ok(match code{
        2=>[b(value-0x30),b(value-0x30),b((value>>2)-0x30)],
        3=>[b(-0x30-value.min(0x30));3],
        4=>[b(-value);3],5=>[b(value);3],11=>[b(-0x30-value.min(0x20));3],
        12=>[b(value-0x30);3],36=>[-0x40,b((value.wrapping_mul(0xc0)>>7)-0x40),-0x40],
        38=>[b((value>>1)-0x30),b(value-0x30),b((value>>1)-0x30)],
        39=>[b(value-0x30),b((value>>2)-0x30),b((value>>2)-0x30)],
        _=>return Err(format!("unknown lighting callback{code}")),
    })
}
///The actor containment position and record count are captured ONCE. Individual
///callbacks read actor state live; shape1's null link aborts the entire scan.
pub fn scan(exe:&[u8],host:&mut impl RegionHost)->Result<ScanOutcome,String>{
    let entry=host.position()?;let count=host.record_count();
    for index in 0..count{
        let Region::Active{callback_type,shape}=host.record(index)? else{continue};
        let callback=callback(callback_type)?;
        if callback==Callback::None{continue}
        let inside=match shape{
            Shape::Rectangle{min,max}=>min[0]<entry[0]&&entry[0]<max[0]&&min[1]<entry[1]&&entry[1]<max[1],
            Shape::Circle{center,radius}=>pc_collision_math::approximate_distance(entry[0],entry[1],center[0],center[1])<radius,
            Shape::Oriented{half,object}=>{
                let Some(object)=object else{return Ok(ScanOutcome::StoppedAtUnlinkedOriented(index))};
                let angle=usize::from(object.heading>>5)&0x7ff;let sin=pc_collision_math::sin(exe,angle)?;let cos=pc_collision_math::cos(exe,angle)?;
                let x=entry[0].wrapping_sub(object.center[0]);let z=entry[1].wrapping_sub(object.center[1]);
                let side=cos.wrapping_mul(x).wrapping_add(sin.wrapping_mul(z))>>15;
                let depth=cos.wrapping_mul(z).wrapping_sub(sin.wrapping_mul(x))>>15;
                -half[0]<side&&side<half[0]&&-half[1]<depth&&depth<half[1]
            }
        };
        if !inside{continue}
        match callback{
            Callback::None=>{},Callback::Light(code)=>host.light(rgb(code,shape,host.position()?,light_strength(exe)?)?)?,
            Callback::Rail{heading,direction}=>if facing(host.heading()?,heading){host.rail(index,heading,direction)?},
            Callback::KeyGate=>host.key_gate(index)?,
        }
    }
    Ok(ScanOutcome::Complete)
}
