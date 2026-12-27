//! Explicit count2 life interval only; never installed in the Solo schedule.
//! One448A80 then complete44E9FB prefixes in actor order on the same World.
use super::*;
use crate::player_life::{CooperativeLifeOutcome, CooperativeLifePlan, CooperativeLifeRequest};

///Explicit entities from an admitted paired attempt publisher. No player-count
///or character-bank inference, and no resource that silently enables a session.
pub(crate) struct PairedLifeActors { entities: [Entity; 2] }
impl PairedLifeActors {
    pub(crate) fn new(world: &World, entities: [Entity; 2]) -> Result<Self, String> {
        if entities[0] == entities[1] {return Err("paired life entities must differ".into())}
        let actors=Self{entities};actors.validate(world)?;Ok(actors)
    }
    pub(crate) fn entities(&self)->[Entity;2]{self.entities}
    pub(crate) fn validate(&self, world: &World) -> Result<(), String> {
        for (index, &entity) in self.entities.iter().enumerate() {
            if world.get::<Player>(entity).is_none()
                || world.get::<ActorSlot>(entity)!=Some(&ActorSlot(index as u8)) {
                return Err(format!("paired life actor{index} identity missing or stale"));
            }
            let character=world.get::<CharacterId>(entity).ok_or("paired life character absent")?;
            let kind=character.player_source_kind().ok_or("paired life character is not playable")?;
            let selection=[
                fighting_force_pc_core::pc_player_character::PcPlayerCharacter::Hawk,
                fighting_force_pc_core::pc_player_character::PcPlayerCharacter::Mace,
                fighting_force_pc_core::pc_player_character::PcPlayerCharacter::Smasher,
                fighting_force_pc_core::pc_player_character::PcPlayerCharacter::Alana,
            ].get(usize::try_from(kind).map_err(|_|"paired life negative player kind")?)
                .copied().ok_or("paired life player kind outside supported selections")?;
            if crate::player_configuration::PlayerConfiguration::from_selection(selection)?.character()!=*character {
                return Err("paired life selected character mismatch".into());
            }
            if world.get::<Fighter>(entity).is_none(){return Err("paired life Fighter absent".into())}
        }
        for present in world.iter_entities().filter(|row|row.contains::<Player>()) {
            if !self.entities.contains(&present.id()) {return Err("paired life has an unadmitted Player entity".into())}
        }
        if world.get_resource::<PlayerLives>().is_none()
            ||world.get_resource::<PlayerRunTerminal>().is_none()
            ||world.get_resource::<PlayerGrapple>().is_none()
            ||world.get_resource::<StageRun>().is_none(){return Err("paired life canonical resource absent".into())}
        Ok(())
    }
}

///The paired HUD and source438950 services are explicit required capabilities.
///Validation must be read-only. apply executes synchronously against the same
///World and may affect the next actor; no result is silently discarded.
///PlaySpareLifeSounds is handled by the actual SoundCueQueue below, not apply.
pub(crate) trait PairedLifeServices {
    fn validate(&self, world:&World, actor:Entity, request:CooperativeLifeRequest)->Result<(),String>;
    fn apply(&mut self, world:&mut World, actor:Entity, request:CooperativeLifeRequest)->Result<(),String>;
}
///Real unsupported boundary until a caller supplies both paired services.
///Living/final-life/age-only intervals need neither capability and can run.
pub(crate) struct NoPairedRespawnServices;
impl PairedLifeServices for NoPairedRespawnServices {
    fn validate(&self,_:&World,_:Entity,request:CooperativeLifeRequest)->Result<(),String>{
        Err(format!("paired respawn service unsupported: {request:?}"))
    }
    fn apply(&mut self,_:&mut World,_:Entity,request:CooperativeLifeRequest)->Result<(),String>{
        Err(format!("paired respawn service unsupported: {request:?}"))
    }
}
#[derive(Debug)]
pub(crate) struct PairedLifeIntervalOutcome {
    pub outer_exit_requested:bool,
    pub already_terminal:bool,
    pub callbacks:[Option<CooperativeLifeOutcome>;2],
}
fn plan(world:&World,owner:PlayerSlot,entity:Entity)->Result<Option<CooperativeLifePlan>,String>{
    let health=world.get::<Fighter>(entity).ok_or("paired life Fighter vanished")?.health;
    //Incoming78 deliberately does NOT gate cooperative life.44E9FB precedes
    //the electrical and incoming-held branches; outgoing7A is independent.
    let outgoing=world.resource::<PlayerGrapple>().links(ActorSlot(owner.index()as u8)).holding;
    world.resource::<PlayerLives>().plan_cooperative_life(owner,health,outgoing)
}
fn validate_requests(world:&World,entity:Entity,plan:&CooperativeLifePlan,services:&impl PairedLifeServices)->Result<(),String>{
    for request in plan.requests(){
        if request==CooperativeLifeRequest::PlaySpareLifeSounds {
            if world.get_resource::<SoundCueQueue>().is_none(){return Err("paired spare-life SoundCueQueue absent".into())}
        }else{services.validate(world,entity,request)?;}
    }Ok(())
}

///Initial missing capabilities fail before any host/link/life write. Once a
///validated service runs, it may change P1: revalidation errors then preserve
///the already committed outer/P0 work. This interval is NOT an atomic frame.
pub(crate) fn advance(world:&mut World,actors:&PairedLifeActors,services:&mut impl PairedLifeServices)
    ->Result<PairedLifeIntervalOutcome,String>{
    actors.validate(world)?;
    let mut result=PairedLifeIntervalOutcome{outer_exit_requested:false,already_terminal:false,callbacks:[None;2]};
    if world.resource::<PlayerRunTerminal>().emitted(){result.already_terminal=true;return Ok(result)}
    //Preflight all currently required services before ANY shared host/link/life
    //mutation. Plans are not saved: P1 is reread after P0's actual services.
    for (index,&entity) in actors.entities.iter().enumerate(){
        if let Some(plan)=plan(world,PlayerSlot::new(index as u8)?,entity)? {
            validate_requests(world,entity,&plan,services)?;
        }
    }
    let tick=world.resource::<StageRun>().ticks.checked_add(1).ok_or("paired life tick overflow")?;
    result.outer_exit_requested=world.resource_scope(|world,mut terminal:Mut<PlayerRunTerminal>|{
        terminal.advance_cooperative(world.resource::<PlayerLives>())
    });
    //441216 consumes the shared exit request AFTER actor/world callbacks.
    //Do not skip this interval just because448A80 crossed the threshold.
    for(index,_)in actors.entities.iter().enumerate(){
        result.callbacks[index]=advance_actor(world,actors,PlayerSlot::new(index as u8)?,services)?;
    }
    Ok(result)
}

///One44E9FB row. The complete callback caller runs electrical/control before
///asking for the next row, so P1 observes P0's synchronous shared-world writes.
pub(crate) fn advance_actor(world:&mut World,actors:&PairedLifeActors,owner:PlayerSlot,services:&mut impl PairedLifeServices)
    ->Result<Option<CooperativeLifeOutcome>,String>{
    let entity=actors.entities[owner.index()];
    let tick=world.resource::<StageRun>().ticks.checked_add(1).ok_or("paired life tick overflow")?;
        //Service0 may synchronously alter actor1's HP/life. Never precompute
        //or clone its life result before actor0 has completely finished.
        actors.validate(world)?;
        let Some(plan)=plan(world,owner,entity)?else{return Ok(None)};
        validate_requests(world,entity,&plan,services)?;
        let write=plan.release_outgoing_pair(|holder,victim|{
            let mut grapple=world.resource_mut::<PlayerGrapple>();
            if grapple.links(ActorSlot(holder.index()as u8)).holding!=Some(victim){
                return Err("paired outgoing link changed before release".into());
            }
            grapple.clear_victim_link(victim);grapple.clear_active_for(holder);Ok(())
        })?;
        let outcome=world.resource_scope(|world,mut lives:Mut<PlayerLives>|{
            let mut fighter=world.get_mut::<Fighter>(entity).ok_or("paired life Fighter vanished before commit")?;
            lives.commit_cooperative_life_at(write,&mut fighter.health,tick)
        })?;
        if outcome.remove_actor {
            if let Some(mut visible)=world.get_mut::<Visibility>(entity){*visible=Visibility::Hidden;}
        }
        for request in outcome.requests(){
            match request {
                CooperativeLifeRequest::PlaySpareLifeSounds=>{
                    let mut sounds=world.resource_mut::<SoundCueQueue>();
                    for pitch in [0x1c00,0x1b00,0x1a00]{sounds.push(0x2f,0xff,pitch);}
                }
                _=>services.apply(world,entity,request)?,
            }
        }
    Ok(Some(outcome))
}
pub(crate) fn preflight(world:&World,actors:&PairedLifeActors,services:&impl PairedLifeServices)->Result<(),String>{
    actors.validate(world)?;
    for(index,entity)in actors.entities.into_iter().enumerate(){
        if let Some(plan)=plan(world,PlayerSlot::new(index as u8)?,entity)?{validate_requests(world,entity,&plan,services)?;}
    }Ok(())
}
pub(crate) fn advance_outer(world:&mut World)->bool{
    world.resource_scope(|world,mut terminal:Mut<PlayerRunTerminal>|terminal.advance_cooperative(world.resource::<PlayerLives>()))
}


