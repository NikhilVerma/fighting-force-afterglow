//! Stage71 shared cryogenic chamber opening. Source11DC0,41DB70,
//!40CFE0,40D190,4364D0. Scene rows, actor layouts and channel+1 encoding
//!remain compatibility boundaries; callers own live pool/update order.
use crate::pc_collision_math;
use crate::pc_stage_control::PlayerGate;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct CryoOpening{pub amount:i32}
impl Default for CryoOpening{fn default()->Self{Self{amount:0x270}}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Chamber{
    pub position:[i32;2],pub primary_voice:Option<i32>,pub secondary_voice:Option<i32>,pub retired:bool,
}
impl Chamber{pub fn new(position:[i32;2])->Self{Self{position,primary_voice:None,secondary_voice:None,retired:false}}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Control{ReleaseBarrier,LeftChamber,RightChamber}
///Mandatory synchronous source services. The same host owns gameplay RNG and
///the111-record effect pool; emitters must not get independent random streams.
pub trait ChamberHost{
    fn random_word(&mut self)->u32;
    fn allocate_steam(&mut self,position:[i32;3])->Result<(),String>;
    fn play(&mut self,sample:i32,volume:i32,pitch:i32)->Result<i32,String>;
    fn stop(&mut self,handle:i32)->Result<(),String>;
    fn set_control(&mut self,control:Control,value:i16)->Result<(),String>;
    fn unlock_script(&mut self)->Result<(),String>;
}
///Native handles carry the value passed to42670. Only this source boundary
///reproduces42600's AX+1 signed-short storage, including failed/odd returns.
fn voice(result:i32)->Option<i32>{let stored=result.wrapping_add(1) as i16;
    (stored!=0).then_some(i32::from(stored)-1)}
pub fn activate(opening:&mut CryoOpening,phase:&mut i32,players:&PlayerGate,
    host:&mut impl ChamberHost)->Result<bool,String>{
    if *phase>=3||!players.crossed_z(0x04300000){return Ok(false)}
    *phase=3;host.set_control(Control::ReleaseBarrier,3)?;opening.amount=0x25f;Ok(true)
}
///Call once for EACH live1B1 row in original static-pool order. Two actual
///chambers share opening; do not coalesce their decrements or RNG decisions.
pub fn advance(exe:&[u8],opening:&mut CryoOpening,chamber:&mut Chamber,
    host:&mut impl ChamberHost)->Result<(),String>{
    if chamber.retired{return Err("retired cryo chamber must not receive40CFE0".into())}
    if opening.amount< -0x26e {
        if let Some(handle)=chamber.primary_voice{host.stop(handle)?;}
        if let Some(handle)=chamber.secondary_voice{host.stop(handle)?;}
        opening.amount= -0x270;chamber.retired=true;return Ok(())
    }
    if opening.amount&!1==0{host.unlock_script()?;}
    else if opening.amount&!1== -150{
        host.set_control(Control::LeftChamber,0)?;host.set_control(Control::RightChamber,0)?;
    }
    //All3 words are drawn BEFORE scanning the pool, even when it is full.
    if host.random_word()&3==0{
        let angle=(host.random_word()&0x7ff) as usize;let radius=(host.random_word()&0x7f) as i32;
        let radius=radius+(radius>>3);
        let x=pc_collision_math::sin(exe,angle)?.wrapping_mul(radius).wrapping_add(chamber.position[0]);
        let z=pc_collision_math::cos(exe,angle)?.wrapping_mul(radius).wrapping_add(chamber.position[1]);
        host.allocate_steam([x,-0x100000,z])?;
    }
    if opening.amount<0x270{
        opening.amount=opening.amount.wrapping_sub(2);
        if chamber.primary_voice.is_none(){chamber.primary_voice=voice(host.play(0x9b,0x4f,0x1800)?);}
        if matches!(opening.amount,0|1){
            if let Some(handle)=chamber.primary_voice{host.stop(handle)?;}
            chamber.primary_voice=voice(host.play(0xee,0x5f,0x1700)?);
            chamber.secondary_voice=voice(host.play(0xee,0x6f,0x1720)?);
        }
    }Ok(())
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Steam{pub y:i32,pub speed:i16,pub age:i16,pub retired:bool}
pub fn advance_steam(opening:CryoOpening,steam:&mut Steam,mut random:impl FnMut()->u32){
    if steam.age==0{steam.speed=(random()&7) as i16+8;}
    steam.y=steam.y.wrapping_sub(i32::from(steam.speed).wrapping_shl(14));
    steam.speed=steam.speed.wrapping_add(1);
    if steam.y<opening.amount.wrapping_neg().wrapping_shl(16){steam.retired=true;}
    steam.age=steam.age.wrapping_add(1);
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum DormantStep{Continue,RestartCurrent,Wake{grace:u16}}
///4364D0 raw11E: wake through the ordinary default-action request, or restart
///the same exhausted action through437A60. The caller retains real counters.
pub fn dormant_step(opening:CryoOpening,finished:bool)->DormantStep{
    if opening.amount<17{DormantStep::Wake{grace:60}}
    else if finished{DormantStep::RestartCurrent}else{DormantStep::Continue}
}

///Original31BA0 retains the last matching ordered map record for each control.
///These are map-record identities, not object-placement or collider indices.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct ChamberControls{pub release_barrier:usize,pub left_chamber:usize,pub right_chamber:usize}
impl ChamberControls{
    pub fn from_map(map:&crate::pc_level_data::StageMap)->Result<Self,String>{
        let(mut release,mut left,mut right)=(None,None,None);
        for(index,row)in map.collision_records.iter().enumerate(){match row.type_code{
            18|21|31=>release=Some(index),27|33=>left=Some(index),28|34=>right=Some(index),_=>{}}}
        Ok(Self{release_barrier:release.ok_or("cryo release barrier map binding missing")?,
            left_chamber:left.ok_or("left cryo map binding missing")?,right_chamber:right.ok_or("right cryo map binding missing")?})
    }
    pub fn record(self,control:Control)->usize{match control{Control::ReleaseBarrier=>self.release_barrier,
        Control::LeftChamber=>self.left_chamber,Control::RightChamber=>self.right_chamber}}
}
///11DC0 adds one new1B1 row for each1AD/1AF placement and resets the SAME
///opening state. The caller appends it immediately, not after all placements.
pub fn append_chamber(model:i32,position:[i32;2],opening:&mut CryoOpening)->Option<Chamber>{
    if !matches!(model,0x1ad|0x1af){return None}
    opening.amount=0x270;Some(Chamber::new(position))
}


