//!Explicit internal pair HUD admission. No public session or second input joins.
use super::*;
use super::player_hud_projection::{project_player,HudParticipants,PlayerHudInput};
use crate::game::{PlayerSlot,PlayerTargetSelections};
use crate::source_hud::HudSide;

///The caller supplies the actual two displayed-health words at its entry
///boundary. Current HP is not a substitute for carried source+44 state.
pub(crate) fn initialize_entry(world:&mut World,displayed:[i16;2]){
    let mut state=SourceHudState::new(displayed[0]);state.secondary_displayed=Some(displayed[1]);world.insert_resource(state);
}

pub(crate) fn install(world:&mut World,entities:[Entity;2],displayed:[i16;2])->Result<(),String>{
    if entities[0]==entities[1]{return Err("paired HUD duplicate actor".into())}
    let session=world.get_resource::<crate::game::player_session::SessionPlayers>().ok_or("paired HUD session membership absent")?;
    if session.entities()!=entities.as_slice(){return Err("paired HUD rows differ from explicit session".into())}
    let stage=world.get_resource::<StageBlueprint>().ok_or("paired HUD stage absent")?;
    let primary=world.get_resource::<crate::content::MotionProfile>().ok_or("paired HUD primary content absent")?;
    let secondary=world.get_resource::<crate::player_motion::SecondaryPlayerMotion>().ok_or("paired HUD secondary content absent")?;
    let lives=world.get_resource::<PlayerLives>().ok_or("paired HUD lives absent")?;
    let items=world.get_resource::<WorldItems>().ok_or("paired HUD item pool absent")?;
    let targets=world.get_resource::<PlayerTargetSelections>().ok_or("paired HUD target owners absent")?;
    for index in 0..2 {
        let row=world.get_entity(entities[index]).map_err(|_|"paired HUD entity missing")?;
        if !row.contains::<Player>(){return Err("paired HUD entity is not a player".into())}
        let slot=*row.get::<ActorSlot>().ok_or("paired HUD actor slot absent")?;
        let character=*row.get::<crate::content::CharacterId>().ok_or("paired HUD character absent")?;
        let owner=PlayerSlot::new(index as u8)?;
        crate::player_motion::motion_for_player(primary,Some(secondary),&stage.stage_id,owner,slot,character)
            .map_err(|error|format!("paired HUD selected content: {error:?}"))?;
        project_player(HudParticipants::Pair,owner,slot,character,row.get::<Fighter>().ok_or("paired HUD fighter absent")?,
            row.get::<PlayerEquipment>().ok_or("paired HUD equipment absent")?,displayed[index],items,lives,targets)?;
    }
    //All validation above is read-only. One existing P0 owner plus one P1 cell.
    initialize_entry(world,displayed);Ok(())
}

pub(super) fn step_health(displayed:i16,health:i32)->i16 {
    let target=health.clamp(i16::MIN as i32,i16::MAX as i32);
    (i32::from(displayed)+(target-i32::from(displayed)).clamp(-4,4))as i16
}
fn overlay(into:&mut[u8],source:&[u8]) {
    for(dst,src)in into.chunks_exact_mut(4).zip(source.chunks_exact(4)){
        if src[3]!=0{dst.copy_from_slice(src);}
    }
}

pub(super) fn render(roster:&crate::game::player_session::SessionPlayers,equipment:&HudEquipment<'_,'_>,lives:&PlayerLives,
    targets:&mut PlayerTargetSelections,art:&SourceHudArt,canvas:&mut HudCanvas<'_>,
    enemies:&Query<(&ActorSlot,&Fighter,&EnemyBrain,&HudName,&HudDisplayedHealth),With<Enemy>>)->Result<(),String>{
    let state=canvas.state.as_ref().ok_or("paired HUD displayed state absent")?;
    let displayed=[state.displayed_health,state.secondary_displayed.ok_or("paired HUD secondary displayed state absent")?];
    let image=canvas.image.as_ref().ok_or("paired HUD canvas absent")?.0.clone();
    let ammo_image=canvas.ammo_image.as_ref().ok_or("paired HUD ammo canvas absent")?.0.clone();
    if canvas.images.get(&image).is_none()||canvas.images.get(&ammo_image).is_none(){return Err("paired HUD image asset absent".into())}
    let project=|index:usize|->Result<PlayerHudInput,String>{
        let(_,slot,fighter,hands,character)=equipment.player.get(roster.entities()[index]).map_err(|_|"paired HUD live actor absent")?;
        project_player(HudParticipants::Pair,PlayerSlot::new(index as u8)?,*slot,*character,
            fighter,hands,displayed[index],&equipment.items,lives,targets)
    };
    let inputs=[project(0)?,project(1)?];
    let mut pixels=vec![0;HUD_WIDTH*HUD_HEIGHT*4];let mut ammo=vec![0;HUD_WIDTH*AMMO_HEIGHT*4];
    for(index,input)in inputs.iter().enumerate(){
        if !input.campaign_visible{continue}
        let selection=targets.get_mut(input.owner);
        let target=selection.slot.filter(|_|selection.remaining!=0).and_then(|wanted|{
            enemies.iter().find_map(|(slot,fighter,brain,name,displayed)|
                (*slot==wanted&&brain.source_type!=-1&&fighter.health>0).then(||TargetHudKey{
                    slot:slot.0,name:name.0.clone(),kind:brain.source_type,
                    health:fighter.health.clamp(0,i16::MAX as i32)as i16,displayed:displayed.0,
                    maximum:fighter.maximum_health.clamp(0,i16::MAX as i32)as i16}))
        });
        if selection.slot.is_some()&&selection.remaining!=0&&target.is_none(){selection.remaining=0;}
        let target=target.as_ref().map(|target|TargetHud{name:&target.name,kind:target.kind,health:target.health,
            displayed_health:target.displayed,maximum_health:target.maximum});
        let side=if index==0{HudSide::Primary}else{HudSide::Secondary};
        overlay(&mut pixels,&art.frame_for_side(side,input.character,input.health,input.displayed_health,input.maximum_health,
            input.lives,input.score,target.as_ref())?);
        equipment.recovery.indicator(input.owner, input.health, input.maximum_health).paint(&mut pixels, side);
        overlay(&mut ammo,&art.ammo_strip_for_side(side,input.held)?);
    }
    canvas.images.get_mut(&image).unwrap().data=Some(pixels);
    canvas.images.get_mut(&ammo_image).unwrap().data=Some(ammo);
    Ok(())
}


