//! Source event1000 reaction/throw ordering, independent of ECS borrowing.
//! Each host operation is synchronous; a failed operation stops at that point.
#[derive(Clone,Copy,Debug)]
pub(super) struct Event {pub action:u16,pub count:i16,pub flags:u32}
pub(super) trait Host {
    fn ground(&mut self)->Result<(),String>;
    fn drip(&mut self)->Result<(),String>;
    fn burst(&mut self,at_joint:bool,narrow:usize,wide:usize)->Result<(),String>;
    fn flash(&mut self)->Result<(),String>;
    fn sound(&mut self,id:i32,pitch:i32)->Result<(),String>;
    fn reaction_voice(&mut self)->Result<(),String>;
    fn impact_voice(&mut self)->Result<(),String>;
    fn throw_voice(&mut self)->Result<(),String>;
    fn damage(&mut self)->Result<(),String>;
    fn account(&mut self)->Result<(),String>;
    fn owner_kind(&mut self)->Result<i16,String>;
    fn feedback(&mut self,shake:Option<i32>,flash:Option<i32>)->Result<(),String>;
}
fn damage(h:&mut impl Host)->Result<(),String>{h.damage()?;h.account()}
fn landing(h:&mut impl Host,damage_after:bool)->Result<(),String>{
    h.ground()?;h.reaction_voice()?;if damage_after{damage(h)?;}Ok(())
}
///Only callbacks bound to actual Stage66 Jet event clips enter this boundary.
///No callback counter increment occurs here (433780 owns it after return).
pub(super) fn run(e:Event,h:&mut impl Host)->Result<(),String>{
    match e.action {
        0x93|0xb4=>{h.ground()?;damage(h)?;h.reaction_voice()?;damage(h)?;}
        0xb5|0xb6=>if e.count==0{landing(h,true)?}else{h.drip()?},
        0xb8=>landing(h,true)?,
        0xb7|0xbd=>{
            if e.count!=0 {h.drip()?;} else {
                if e.action==0xbd {
                    //Each iteration allocates narrow then wide, not two batches.
                    for _ in 0..12 {h.burst(false,1,1)?;}
                    h.feedback(Some(4),Some(8))?;h.sound(0x4f,0x1600)?;
                }
                damage(h)?;
            }
            if e.flags&0x800!=0 {landing(h,true)?;}
        }
        0xb9=>{
            if e.count!=0 {h.drip()?;} else {
                damage(h)?;h.sound(0x60,0x1800)?;h.flash()?;h.burst(true,4,12)?;
            }
            if e.flags&0x800!=0 {landing(h,false)?;}
        }
        0xba..=0xbc=>{
            if e.count!=0 {h.drip()?;} else {
                h.ground()?;
                if e.action==0xbb {
                    h.sound(0x24,0x1800)?;h.impact_voice()?;
                    h.feedback(Some(4),Some(16))?;h.burst(true,12,12)?;
                }
                h.reaction_voice()?;damage(h)?;
            }
        }
        0x8c..=0x8e=>{
            if e.count!=0 {h.drip()?;} else {
                if e.action!=0x8c {
                    h.feedback(Some(4),None)?;
                    let sound=if e.action==0x8e&&h.owner_kind()?==49{0xad}else{0x4f};
                    h.sound(sound,0x1800)?;h.flash()?;h.burst(true,4,12)?;
                }
                damage(h)?;
            }
            if e.flags&0x800!=0 {landing(h,false)?;}
        }
        0xb1=>if e.count==0 {h.throw_voice()?;}, //Jet48 cannot enter actor3's count1 branch
        other=>return Err(format!("no Jet reaction event callback for {other:x}")),
    }
    Ok(())
}


