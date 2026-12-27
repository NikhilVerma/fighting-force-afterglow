//!440BC0 campaign caption admission, independent of448A80 terminal counting.
use super::*;
use crate::game::{PlayerSlot,player_session::SessionPlayers};

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(super) enum GameplayCaption{None,GameOver}
impl GameplayCaption{
    ///Source count2 requires BOTH nonzero death ages. Remaining lives, HP,
    ///class retirement and the shared exit countdown do not replace this test.
    pub(super) fn for_session(session:Option<&SessionPlayers>,lives:&PlayerLives)->Self{
        let first=lives.get(PlayerSlot::FIRST).source_death_age()!=0;
        let all=if session.is_some_and(|s|s.count()==2){
            first&&lives.get(PlayerSlot::new(1).expect("fixed second owner")).source_death_age()!=0
        }else{first};
        if all{Self::GameOver}else{Self::None}
    }
}
///No clock here. Leaving gameplay retires this canvas; the score/retry host
///owns the subsequent phase. Pause retains the same gameplay caption.
pub(super) fn render(caption:GameplayCaption,phase:GamePhase,art:&SourceHudArt,art_changed:bool,canvas:&mut HudCanvas<'_>){
    let Some(state)=canvas.game_over.as_mut()else{return};
    let visible=matches!(phase,GamePhase::Playing|GamePhase::Paused)&&caption==GameplayCaption::GameOver;
    if art_changed||visible!=state.visible{
        let pixels=if visible{art.game_over_strip().expect("PC GAME OVER font assets")}
            else{vec![0;HUD_WIDTH*GAME_OVER_HEIGHT*4]};
        if let Some(mut image)=canvas.images.get_mut(&state.image){image.data=Some(pixels);state.visible=visible;}
    }
}


