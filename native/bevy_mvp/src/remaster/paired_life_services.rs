//!Live44EA93→440B80→438950 services for the explicit count2 callback.
use super::*;
use crate::player_life::CooperativeLifeRequest;
use paired_life_interval::{PairedLifeActors,PairedLifeServices};
#[derive(Default)]
pub(crate) struct NativePairedLifeServices;
fn owner(world:&World,actor:Entity,expected:PlayerSlot)->Result<(),String>{
    let session=world.get_resource::<player_session::SessionPlayers>().ok_or("paired respawn session absent")?;
    if session.count()!=2||session.entities().get(expected.index())!=Some(&actor){return Err("paired respawn actor differs from admitted session".into())}
    session.validate(world)?;
    if world.get::<ActorSlot>(actor)!=Some(&ActorSlot(expected.index()as u8))||world.get::<Player>(actor).is_none(){return Err("paired respawn actual player identity mismatch".into())}
    Ok(())
}
impl PairedLifeServices for NativePairedLifeServices {
    fn validate(&self,world:&World,actor:Entity,request:CooperativeLifeRequest)->Result<(),String>{
        match request {
            CooperativeLifeRequest::RefreshScoreHud(slot)=>{
                owner(world,actor,slot)?;
                let hud=world.get_resource::<crate::presentation::SourceHudState>().ok_or("paired respawn HUD absent")?;
                if hud.displayed_health_for(slot).is_none(){return Err("paired respawn HUD row absent".into())}
                let lives=world.get_resource::<PlayerLives>().ok_or("paired respawn lives absent")?;
                fighting_force_pc_core::pc_hud_score::format_score(lives.get(slot).score)?;
                Ok(())
            }
            CooperativeLifeRequest::SeparateActorFromFreshPass(slot)=>{
                owner(world,actor,slot)?;
                ordered_movement_host::validate_separation_actor_now(world,actor)
            }
            //The life interval owns these three queue writes in source order.
            CooperativeLifeRequest::PlaySpareLifeSounds=>world.get_resource::<SoundCueQueue>().map(|_|()).ok_or("paired respawn sound queue absent".into()),
        }
    }
    fn apply(&mut self,world:&mut World,actor:Entity,request:CooperativeLifeRequest)->Result<(),String>{
        self.validate(world,actor,request)?;
        match request {
            CooperativeLifeRequest::RefreshScoreHud(slot)=>world.resource_mut::<crate::presentation::SourceHudState>().refresh_score_for(slot),
            CooperativeLifeRequest::SeparateActorFromFreshPass(_)=>ordered_movement_host::try_separate_actor_now(world,actor),
            CooperativeLifeRequest::PlaySpareLifeSounds=>Err("spare-life sounds must remain owned by the life interval".into()),
        }
    }
}
impl player_callback::paired::PairedCallbackServices for NativePairedLifeServices{}
///Full bounded interval convenience. The registered frame uses the prepared
///entry directly so outer life and geometry are not executed twice.
pub(crate) fn advance_callback(world:&mut World,state:&mut player_callback::paired::PairedCallbackState,actors:&PairedLifeActors)
    ->Result<player_callback::paired::PairedCallbackOutcome,String>{
    player_callback::paired::advance(world,state,actors,&mut NativePairedLifeServices)
}

