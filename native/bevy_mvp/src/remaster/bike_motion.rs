//! Shared rider-bike motion recovered from PC actor callback 00435cc0.
//! Bevy owns the actor relationship and collision; this type owns only the
//! bike's heading/speed/link state. Body and scripted playback own position/action.

use super::{enemy_steering, motion_math::MotionMath, world_collision::FixedPoint};
use bevy::prelude::*;



#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BikeAction {
    Riding,
    Turning,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RiderAction {
    LeanIntoTurn,
    RecoverFromTurn,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BikeTick {
    pub position: FixedPoint,
    pub heading: u16,
    pub action: BikeAction,
    pub rider_action: Option<RiderAction>,
    pub destroy: bool,
}

///Controller output never invents a selection for a non-steering source action.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct SourceBikeTick{pub position:FixedPoint,pub heading:u16,pub selected_action:Option<u16>,pub rider_action:Option<RiderAction>,pub destroy:bool}








///Controller state without a second actor position, phase or animation clock.
///The current Body position and actual playback phase are required inputs.
#[derive(Clone,Copy,Debug,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BikeKinematics{heading:u16,speed:i32,linked:bool}
impl BikeKinematics{
    ///Source40AC60 turns the existing actor without changing its speed/link.
    pub fn set_source_heading(&mut self,heading:u16){self.heading=heading;}
    pub fn new(heading:u16)->Self{Self{heading:heading&0x7ff,speed:0,linked:true}}
    pub fn heading(&self)->u16{self.heading}
    pub fn speed(&self)->i32{self.speed}
    pub fn linked(&self)->bool{self.linked}
    pub fn unlink(&mut self){self.linked=false;}
    /// 435CC0 translates first, then 42BBB0 chooses from the new position.
    /// Preview that coordinate without advancing steering or animation clocks.
    pub(crate) fn moved_position(&self, current: FixedPoint, math: &MotionMath) -> FixedPoint {
        let (sine, cosine) = math.sine_cosine(self.heading);
        FixedPoint {
            x: current.x.wrapping_add(sine.wrapping_mul(self.speed)),
            z: current.z.wrapping_sub(cosine.wrapping_mul(self.speed)),
        }
    }
    ///435CC0 moves/audio/seat tail for ALL raw slots. Only115/116 steer.
    pub fn advance_source_action(&mut self,current:FixedPoint,raw:i32,math:&MotionMath,player:FixedPoint,finished:bool)->SourceBikeTick{
        let phase=match raw{0x115=>Some(BikeAction::Riding),0x116=>Some(BikeAction::Turning),_=>None};
        if let Some(phase)=phase{
            let tick=self.advance_from(current,phase,math,player,finished);
            let selected_action=if tick.action!=phase||finished{Some(if tick.action==BikeAction::Turning{0x116}else{0x115})}else{None};
            return SourceBikeTick{position:tick.position,heading:tick.heading,selected_action,rider_action:tick.rider_action,destroy:tick.destroy}
        }
        SourceBikeTick{position:self.moved_position(current,math),
            heading:self.heading,selected_action:None,rider_action:None,destroy:!self.linked}
    }
    pub fn advance_from(&mut self,current:FixedPoint,action:BikeAction,math:&MotionMath,
        player:FixedPoint,turn_clip_finished:bool)->BikeTick{
        let(sine,cosine)=math.sine_cosine(self.heading);
        let moved = self.moved_position(current, math);
        let target=enemy_steering::bearing_source((moved.x>>16,moved.z>>16),(player.x>>16,player.z>>16));
        advance_kinematics(current,&mut self.heading,&mut self.speed,action,self.linked,sine,cosine,target,turn_clip_finished)
    }
}
fn advance_kinematics(mut position:FixedPoint,heading:&mut u16,speed:&mut i32,mut action:BikeAction,
    linked:bool,sine:i32,cosine:i32,target:u16,turn_clip_finished:bool)->BikeTick{
        position.x = position.x.wrapping_add(sine.wrapping_mul(*speed));
        position.z = position.z
            .wrapping_sub(cosine.wrapping_mul(*speed));
        let mut rider_action = None;
        if !linked {
            return BikeTick {
                position: position,
                heading: *heading,
                action: action,
                rider_action,
                destroy: true,
            };
        }

        match action {
            BikeAction::Turning => {
                if *speed > 0 {
                    *speed -= 4;
                }
                if turn_clip_finished {
                    *speed = -*speed;
                    *heading ^= 0x400;
                    action = BikeAction::Riding;
                    rider_action = Some(RiderAction::RecoverFromTurn);
                }
            }
            BikeAction::Riding => {
                if *speed < 0 {
                    *speed += 4;
                } else if *speed < 0x60 {
                    *speed += 1;
                }
                let error = (target as i16).wrapping_sub((*heading << 5) as i16);
                if error < -0x4000 || error > 0x4000 {
                    action = BikeAction::Turning;
                    rider_action = Some(RiderAction::LeanIntoTurn);
                } else if error < -0x100 {
                    *heading = (*heading).wrapping_sub(8) & 0x7ff;
                } else {
                    *heading =
                        (*heading).wrapping_add((error.min(0x100) >> 5) as u16) & 0x7ff;
                }
            }
        }
        BikeTick {
            position: position,
            heading: *heading,
            action: action,
            rider_action,
            destroy: false,
        }
}


