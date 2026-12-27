//! PC439A60 response AFTER damage/effects and before mounted/attacker accounting.
//! Caller supplies current action and actual bank capabilities; no actor memory.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Input {
    pub attacker_action:i32,
    pub victim_action:i32,
    pub victim_health:i16,
    pub hit_total:i16,
    pub held:bool,
    pub guarded:bool,
    pub rear:bool,
    pub dizzy_pair_bound:bool,
    ///Named content metadata from the actual animation table, not actor kind.
    pub held_punch_offset:i32,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Response {
    pub action:Option<i32>,
    pub clear_hit_total:bool,
    pub release_hands:bool,
    ///Multiply source signed sin/cos by this value, then add [sin*k,-cos*k].
    pub heading_offset:i32,
    pub starts_dizzy_hold:bool,
}
impl Response {
    fn select(action:i32)->Self{Self{action:Some(action),clear_hit_total:false,release_hands:false,heading_offset:0,starts_dizzy_hold:false}}
}
///439C62..439D6E: raw action matters only for the slide alias guard family.
pub fn guarded_contact(raw:i32,effective:i32)->bool{
    matches!(effective,0x95|0x97|0xe6|0xe7|0xe8|0x39|0x3b|0x3c)
        ||(raw==0x43&&matches!(effective,0xd0|0xd1|0xd2))
}
pub fn decide(i:Input)->Response {
    //Death precedes guard and surviving target rules.
    if i.victim_health<1 {
        return Response::select(match i.victim_action{0xfd|0x9c=>0x9c,0xfc|0x9b=>0x9b,_=>if i.rear{0x93}else{0x9a}})
    }
    if i.guarded{return Response{action:None,clear_hit_total:false,release_hands:false,heading_offset:0,starts_dizzy_hold:false}}
    if matches!(i.victim_action,0xfd|0x9c|0xfc|0x9b){
        let mut r=Response::select(if matches!(i.victim_action,0xfd|0x9c){0x9c}else{0x9b});r.clear_hit_total=true;return r
    }
    if matches!(i.victim_action,0x8d|0x8e){return Response{action:None,clear_hit_total:true,release_hands:false,heading_offset:0,starts_dizzy_hold:false}}
    if i.hit_total>=0x31||matches!(i.attacker_action,0x42|0x43){
        if !i.held{let mut r=Response::select(if i.rear{0x93}else{0x9a});r.release_hands=true;r.clear_hit_total=true;return r}
    }else if !i.held&&i.victim_health<0x20&&i.hit_total>1&&i.dizzy_pair_bound{
        let mut r=Response::select(if i.rear{0xea}else{0xeb});r.release_hands=true;r.starts_dizzy_hold=true;return r
    }
    if !i.rear{return Response::select(0x98)}
    let mut r=Response::select(match i.attacker_action{0x0b|0x28=>0x8b,0x0e=>0x91,0x0f=>0x92,0x14=>0x8f,0x15=>0x90,_=>0x85});
    r.heading_offset=match i.attacker_action{0x0b=>i.held_punch_offset,0x28=>-0x70,_=>0};r
}


