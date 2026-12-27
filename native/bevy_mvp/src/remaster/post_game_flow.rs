//! Source441C60 code4→44D820→44D200→front-end handoff. Gameplay phase,
//! rendering and persistent file I/O stay with their existing native owners.
use fighting_force_pc_core::{pc_high_scores::{HighScores,NameEntry,ROW_BYTES},
    pc_score_name_entry::{ScoreNameEntry,ALPHABET},pc_high_score_view::{self,ScoreDrawCommand},
    pc_frontend_text::FrontendTextCatalog};

#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) enum PostGamePhase{
    Inactive,
    NameEntry{request:NameEntry,editor:ScoreNameEntry},
    NameHold{request:NameEntry,preview:[u8;4],name:[u8;4],remaining:u8},
    ClearHold{remaining:u8},
    ReturnToMenu,
}
///One actual in-memory score owner. The existing HighScoreStore loads/saves
///the original120-byte representation at host persistence boundaries.
#[derive(Clone,Debug)]
pub(crate) struct PostGameFlow{
    pub scores:HighScores,
    pub phase:PostGamePhase,
    pub next_score: Option<PendingScore>,
}

/// 44D820 inserts the second result only after the first editor returns.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PendingScore {
    pub pc_player: u8,
    pub score: u32,
    pub marker: u32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Scores {
    Solo(u32),
    Pair([u32; 2]),
}
impl From<u32> for Scores {
    fn from(score: u32) -> Self { Self::Solo(score) }
}
///Last source-visible semantic frame, independent of GPU/text draw caches.
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) enum PostGameDisplay {
    Clear,
    NameEntry{pc_player:u8,score:u32,preview_name:[u8;4]},
}
impl PostGameDisplay {
    pub(crate) fn draw(&self,exe:&[u8],language:&FrontendTextCatalog)->Result<Vec<ScoreDrawCommand>,String>{
        match self {
            Self::Clear=>Ok(vec![ScoreDrawCommand::Clear]),
            Self::NameEntry{pc_player,score,preview_name}=>pc_high_score_view::name_entry_frame(exe,language,*pc_player,*score,preview_name),
        }
    }
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct PostGameFrame{
    pub draw:Vec<ScoreDrawCommand>,
    pub display:PostGameDisplay,
    ///Only true AFTER the final source clear-hold frame has been presented.
    pub return_to_menu:bool,
}
impl PostGameFlow{
    pub(crate) fn new(scores:HighScores)->Self{Self{scores,phase:PostGamePhase::Inactive,next_score:None}}
    pub(crate) fn active(&self)->bool{!matches!(self.phase,PostGamePhase::Inactive|PostGamePhase::ReturnToMenu)}
    
    pub(crate) fn begin(&mut self, exe: &[u8], scores: Scores, marker: u32) -> Result<u32, String> {
        if self.phase != PostGamePhase::Inactive {
            return Err("post-game flow already started or awaiting menu acknowledgement".into());
        }
        let order = match scores {
            Scores::Solo(score) => HighScores::submission_order([score, 0], true),
            Scores::Pair(both) => HighScores::submission_order(both, false),
        };
        let [first, second] = order.map(|(pc_player, score)| PendingScore { pc_player, score, marker });
        self.next_score = (second.pc_player != u8::MAX).then_some(second);
        self.submit(exe, first)
    }
    fn submit(&mut self, exe: &[u8], mut candidate: PendingScore) -> Result<u32, String> {
        let placeholder = HighScores::original_placeholder(exe)?;
        loop {
            if let Some(request) = self.scores.submit(candidate.pc_player, candidate.score, candidate.marker, placeholder) {
                self.phase = PostGamePhase::NameEntry { request, editor: ScoreNameEntry::from_exe(exe)? };
                return Ok(candidate.score);
            }
            let Some(next) = self.next_score.take() else {
                self.phase = PostGamePhase::ClearHold { remaining: 9 };
                return Ok(candidate.score);
            };
            candidate = next;
        }
    }

    pub(crate) fn request(&self) -> Option<NameEntry> {
        match self.phase {
            PostGamePhase::NameEntry { request, .. } | PostGamePhase::NameHold { request, .. } => Some(request),
            _ => None,
        }
    }
    fn preview(editor:&ScoreNameEntry)->[u8;4]{
        let mut name=editor.name;name[editor.position]=ALPHABET[editor.selector as usize];
        if editor.position<3{name[editor.position+1]=0;}name
    }
    ///One original30Hz presented frame: draw current preview BEFORE input.
    ///The caller must present this frame before using return_to_menu.
    pub(crate) fn present_tick(&mut self,exe:&[u8],language:&FrontendTextCatalog,current_input:u32)
        ->Result<PostGameFrame,String>{
        let mut return_to_menu=false;
        let mut display=PostGameDisplay::Clear;
        let draw=match &mut self.phase{
            PostGamePhase::Inactive=>return Err("post-game tick outside a terminal session".into()),
            PostGamePhase::ReturnToMenu=>return Err("post-game terminal signal was already delivered".into()),
            PostGamePhase::NameEntry{request,editor}=>{
                let preview=Self::preview(editor);
                display=PostGameDisplay::NameEntry{pc_player:request.pc_player,score:request.score,preview_name:preview};
                let draw=pc_high_score_view::name_entry_frame(exe,language,request.pc_player,request.score,&preview)?;
                editor.tick(current_input);
                if editor.finished{
                    //44D200 edits a local name buffer;44D820 commits that
                    //name to the inserted table row only after the hold returns.
                    self.phase=PostGamePhase::NameHold{request:*request,preview,name:editor.name,remaining:8};
                }draw
            }
            PostGamePhase::NameHold{request,preview,name,remaining}=>{
                display=PostGameDisplay::NameEntry{pc_player:request.pc_player,score:request.score,preview_name:*preview};
                let draw=pc_high_score_view::name_entry_frame(exe,language,request.pc_player,request.score,preview)?;
                *remaining-=1;
                if *remaining==0{
                    let mut bytes=self.scores.bytes();let at=request.rank*ROW_BYTES+4;
                    bytes[at..at+4].copy_from_slice(name);self.scores=HighScores::from_bytes(&bytes)?;
                    if let Some(next) = self.next_score.take() {
                        self.submit(exe, next)?;
                    } else {
                        self.phase=PostGamePhase::ClearHold{remaining:9};
                    }
                }draw
            }
            PostGamePhase::ClearHold{remaining}=>{
                *remaining-=1;
                if *remaining==0{self.phase=PostGamePhase::ReturnToMenu;return_to_menu=true;}
                vec![ScoreDrawCommand::Clear]
            }
        };
        Ok(PostGameFrame{draw,display,return_to_menu})
    }
    ///The host acknowledges that the source clear frame was presented and
    ///switches to its real menu. Retry is a later user action, never automatic.
    pub(crate) fn acknowledge_menu_handoff(&mut self)->Result<(),String>{
        if self.phase!=PostGamePhase::ReturnToMenu{return Err("post-game menu handoff is premature".into())}
        self.phase=PostGamePhase::Inactive;Ok(())
    }
}


