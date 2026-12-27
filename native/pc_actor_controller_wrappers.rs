//!Actor12/14 wrappers installed by418F00. These are source-condition gates
//!around433780, not ordinary family aliases or new movement clocks.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Wrapper{Vamp,Zeng}
impl Wrapper{pub fn for_kind(kind:i16)->Option<Self>{match kind{12=>Some(Self::Vamp),14=>Some(Self::Zeng),_=>None}}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Selection{RequestDefault,Direct(u16)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Decision{pub delegate:bool,pub grace:Option<i16>,pub heading:Option<u16>,pub selection:Option<Selection>,pub retire:bool}
impl Decision{fn empty()->Self{Self{delegate:false,grace:None,heading:None,selection:None,retire:false}}}
pub fn advance(exe:&[u8],wrapper:Wrapper,stage_index:i32,tick:i32,position_fixed:[i32;2],heading:u16,action:i32,next_frame:i32)->Result<Decision,String>{
    let mut out=Decision::empty();
    if stage_index!=4||(wrapper==Wrapper::Vamp&&tick>=0x294){out.delegate=true;return Ok(out)}
    if wrapper==Wrapper::Vamp{
        if next_frame== -1{out.selection=Some(Selection::RequestDefault)}return Ok(out)
    }
    out.grace=Some(1);out.retire=tick==0x276;
    if tick<0x12d{if next_frame== -1{out.selection=Some(Selection::Direct(0x45))}return Ok(out)}
    let target_z=if tick<0x23b{0x12c0}else{0x1450};
    let x=position_fixed[0]>>16;let z=position_fixed[1]>>16;
    let distance=crate::pc_collision_math::approximate_distance(-0x80,target_z,x,z);
    if distance<0x101{if next_frame== -1{out.selection=Some(Selection::Direct(0x45))}return Ok(out)}
    let bearing=crate::pc_collision_math::enemy_angle_and_distance(exe,x,z,-0x80,target_z)?.angle_u16;
    let error=bearing.wrapping_sub(heading.wrapping_shl(5))as i16;
    let turn=(error.wrapping_add(2)>>2).clamp(-0x200,0x200);
    let heading=(((i32::from(heading)<<5)+i32::from(turn))>>5&0x7ff)as u16;out.heading=Some(heading);
    if next_frame!= -1&&action!=0x45{return Ok(out)}
    let slot=if (0x3c1..0x440).contains(&heading)&&distance>=0x201{Some(0x57)}else if heading<0x600{Some(0x52)}else if next_frame== -1{Some(0x45)}else{None};
    out.selection=slot.map(Selection::Direct);Ok(out)
}

///Animation ownership is available even while a wrapper suppresses433780.
pub fn has_ordinary_clock(kind:i16)->bool{
    crate::pc_ordinary_actor_family::family(kind).is_some()||Wrapper::for_kind(kind).is_some()
}
///The caller must run the wrapper first; ordinary consumers reject a Stage15
///Zeng or early Vamp rather than accidentally running a second controller.
pub fn delegates_ordinary(kind:i16,stage_index:i32,tick:i32)->bool{
    if crate::pc_ordinary_actor_family::family(kind).is_some(){return true}
    match Wrapper::for_kind(kind){Some(Wrapper::Vamp)=>stage_index!=4||tick>=0x294,Some(Wrapper::Zeng)=>stage_index!=4,None=>false}
}
///A loaded wrapper can reach434040 during this stage's lifetime. Vamp's
///Stage15 delay expires; Stage15 Zeng instead retires without ordinary AI.
pub fn requires_close_attack(kind:i16,stage_index:i32)->bool{
    match Wrapper::for_kind(kind){Some(Wrapper::Vamp)=>true,Some(Wrapper::Zeng)=>stage_index!=4,None=>false}
}
