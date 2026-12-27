//! Stage71 elevator model195, PC0041DBB0. Static-pool callback order belongs
//! to the caller: the actual row precedes the two appended cryo chambers.
use crate::pc_stage_control::PlayerGate;
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum ElevatorPhase {#[default]Waiting,RisingPastGate,RisingToStop,WaitingForExit}
impl ElevatorPhase {
    pub fn source_value(self)->i16 {match self {Self::Waiting=>0,Self::RisingPastGate=>1,Self::RisingToStop=>2,Self::WaitingForExit=>3}}
    pub fn from_source(value:i16)->Result<Self,String>{match value{0=>Ok(Self::Waiting),1=>Ok(Self::RisingPastGate),2=>Ok(Self::RisingToStop),3=>Ok(Self::WaitingForExit),_=>Err(format!("unsupported elevator phase{value}"))}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Elevator {
    pub phase:ElevatorPhase,
    ///Signed short static row+18; always add before comparison.
    pub height_units:i16,
    ///Actual static row+8. Preserve the loaded value until a rise callback.
    pub y:i32,
    ///Source replaces model195 with37 after its final crossing.
    pub retired:bool,
}
impl Elevator {pub fn new(y:i32)->Self{Self{phase:ElevatorPhase::Waiting,height_units:0,y,retired:false}}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum ElevatorControl {Floor,Crossing}
///Real map/control and sound owners are mandatory, synchronous services.
///Phase/lock references must be the SAME owners seen by following chambers.
pub trait ElevatorHost {
    fn set_control(&mut self,control:ElevatorControl,value:i16)->Result<(),String>;
    fn play(&mut self,sample:i32,volume:i32,pitch:i32)->Result<(),String>;
}
pub fn advance(elevator:&mut Elevator,stage_phase:&mut i32,script_locked:&mut bool,
    players:&PlayerGate,host:&mut impl ElevatorHost)->Result<(),String> {
    if elevator.retired{return Err("retired elevator must no longer receive41DBB0".into());}
    if !*script_locked&&*stage_phase==0{return Ok(());}
    if *stage_phase==0&&!players.crossed_z(0xf7650000u32 as i32){return Ok(());}
    match elevator.phase {
        ElevatorPhase::Waiting=>{
            host.set_control(ElevatorControl::Floor,3)?;
            *stage_phase=1;elevator.phase=ElevatorPhase::RisingPastGate;
            host.play(0xf5,0xff,0x1800)?;host.play(0xf6,0xff,0x1800)?;
            *script_locked=false;
        }
        ElevatorPhase::RisingPastGate=>{
            elevator.height_units=elevator.height_units.wrapping_add(8);
            if elevator.height_units>0x140 {
                host.set_control(ElevatorControl::Crossing,0)?;
                elevator.phase=ElevatorPhase::RisingToStop;
            }
            elevator.y=i32::from(elevator.height_units).wrapping_neg().wrapping_shl(16);
        }
        ElevatorPhase::RisingToStop=>{
            elevator.height_units=elevator.height_units.wrapping_add(8);
            if elevator.height_units>0x300 {
                elevator.height_units=0x300;elevator.phase=ElevatorPhase::WaitingForExit;
            }
            elevator.y=i32::from(elevator.height_units).wrapping_neg().wrapping_shl(16);
        }
        ElevatorPhase::WaitingForExit=>if players.crossed_z(0xfa300000u32 as i32) {
            host.set_control(ElevatorControl::Crossing,3)?;
            *stage_phase=2;elevator.retired=true;
        }
    }
    Ok(())
}
