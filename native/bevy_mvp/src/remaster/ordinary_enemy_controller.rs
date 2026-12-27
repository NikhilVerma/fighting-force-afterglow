//! Shared ordinary enemy update from PC00433780. The host borrows actual ECS
//! owners; this module never stores an actor, animation cursor or event queue.
//! Type48's engine/thruster prefix belongs to its typed caller before this
//! boundary. Living kind53 regeneration is an explicit hook below, after death
//! gates.436490 decrements rider grace before entering this controller.

/// Every mutating service completes before returning. In particular, hits and
/// animation callbacks may select this same actor and reset its live counter.
pub(crate) trait Host {
    type Error;
    fn death_age(&self)->i8;
    fn set_death_age(&mut self,age:i8);
    fn retire(&mut self)->Result<(),Self::Error>;
    fn health(&self)->i32;
    /// Includes source holding-link clear followed by438EF0 exactly once.
    fn begin_death(&mut self)->Result<(),Self::Error>;
    /// Source kind53 heals on tick&3==0 only while alive, before grace.
    /// Other kinds take the actual nonmatching source branch.
    fn regenerate_living(&mut self)->Result<(),Self::Error>;
    fn grace_remaining(&self)->i16;
    fn grace(&mut self)->Result<(),Self::Error>;
    fn held_victim(&mut self)->Result<(),Self::Error>;
    fn events(&self)->u16;
    fn clear_contacts(&mut self);
    fn joint_hit(&mut self,joint:u8)->Result<bool,Self::Error>;
    /// Actor-typed source contact sound, only after a successful joint hit.
    fn contact_voice(&mut self)->Result<(),Self::Error>;
    fn secondary_hit(&mut self)->Result<bool,Self::Error>;
    fn secondary_voice(&mut self)->Result<(),Self::Error>;
    /// Dispatch the LIVE action's initialized1000 callback, not an entry copy.
    fn animation_event(&mut self)->Result<(),Self::Error>;
    /// Increment canonical SourceActionPlayback.field54 after the callback.
    /// A nested selection can have reset it; never restore an entry value.
    fn increment_event_count(&mut self);
    fn footstep(&mut self)->Result<(),Self::Error>;
    fn defend(&mut self)->Result<bool,Self::Error>;
    /// Dispatch the LIVE action's actual ordinary callback synchronously.
    fn dispatch_action(&mut self)->Result<(),Self::Error>;
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Step { Dead,Grace,DefensiveResponse,Action }
fn event<H:Host>(host:&mut H)->Result<(),H::Error>{
    host.animation_event()?;
    host.increment_event_count();
    Ok(())
}
/// Original order, including the corpse1000 callback after retirement and the
/// single event snapshot used throughout the living contact/event scan.
pub(crate) fn before_held<H:Host>(host:&mut H)->Result<Option<Step>,H::Error>{
    let age=host.death_age();
    if age!=0 {
        let age=age.wrapping_add(1);host.set_death_age(age);
        if age>60 {host.retire()?;}
        if host.events()&0x1000!=0 {event(host)?;}
        return Ok(Some(Step::Dead))
    }
    if host.health()<1 {host.begin_death()?;return Ok(Some(Step::Dead))}
    host.regenerate_living()?;
    if host.grace_remaining()>0 {host.grace()?;return Ok(Some(Step::Grace))}
    Ok(None)
}
///Resume only after the same-stack held placement has completed.
pub(crate) fn after_held<H:Host>(host:&mut H)->Result<Step,H::Error>{
    let events=host.events();
    if events&0x800!=0 {host.clear_contacts();}
    for joint in 1..=9 {
        if events&(1<<(joint-1))!=0&&host.joint_hit(joint)? {host.contact_voice()?;}
    }
    if events&0x400!=0&&host.secondary_hit()? {host.secondary_voice()?;}
    if events&0x1000!=0 {event(host)?;}
    if events&0x4000!=0 {host.footstep()?;}
    if host.defend()? {return Ok(Step::DefensiveResponse)}
    host.dispatch_action()?;
    Ok(Step::Action)
}

///Legacy single-borrow composition; canonical exclusive entry uses the same
///two halves with its real map callback between them.
pub(crate) fn advance<H:Host>(host:&mut H)->Result<Step,H::Error>{
 if let Some(step)=before_held(host)?{return Ok(step)}
 host.held_victim()?;after_held(host)
}


