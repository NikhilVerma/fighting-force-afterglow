//! Native campaign completion ordering from PC00441c60/00441720.
//! Scene rendering is a mandatory external service, not a completed no-op.
//! Scores are submitted through the existing PostGameFlow owner exactly once.

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CampaignDestination<T> {
    Stage(T),
    Finale,
}
impl<T> CampaignDestination<T> {
    /// Only the final numbered stage can turn an absent successor into finale.
    pub(crate) fn from_successor(index: usize, successor: Option<T>) -> Result<Self,String> {
        match (index,successor) {
            (24,None)=>Ok(Self::Finale),
            (24,Some(_))=>Err("final campaign stage unexpectedly has a successor".into()),
            (_,Some(stage))=>Ok(Self::Stage(stage)),
            (_,None)=>Err("nonfinal campaign stage has no successor".into()),
        }
    }
}

/// Source returns0 on input skip and1 at the authored scene endpoint. The
/// outcome also controls whether the following prison scene is entered.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum SceneOutcome { TimedOut, Skipped }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum NewspaperOutcome {
    /// Source confirm0x20 or natural newspaper endpoint: continue into prison.
    Continue,
    /// Source input0x1000: return from scene7 without entering its timeline.
    Cancel,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum FinaleRequest {
    IslandDestruction,
    NewspaperIntro,
    PrisonEpilogue,
    SubmitScores,
    ReturnToMenu,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Phase { Inactive, Island, Newspaper, Prison, Scores, Menu, Complete }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct FinaleFlow {
    phase:Phase,
    ///00441720 preserves this when scene7's early guards return. Only the
    ///normal scene endpoint clears it; an input skip writes it true.
    skipped:bool,
}
impl Default for FinaleFlow {
    fn default()->Self {Self{phase:Phase::Inactive,skipped:false}}
}
impl FinaleFlow {
    pub(crate) fn begin(&mut self)->Result<(),String>{
        if self.phase!=Phase::Inactive{return Err("finale already started".into())}
        self.phase=Phase::Island;Ok(())
    }
    ///Polling is idempotent. A host acknowledges only a genuinely completed
    ///service; assets missing or unsupported scenes must return errors instead.
    pub(crate) fn request(&self)->Option<FinaleRequest>{
        Some(match self.phase {
            Phase::Island=>FinaleRequest::IslandDestruction,
            Phase::Newspaper=>FinaleRequest::NewspaperIntro,
            Phase::Prison=>FinaleRequest::PrisonEpilogue,
            Phase::Scores=>FinaleRequest::SubmitScores,
            Phase::Menu=>FinaleRequest::ReturnToMenu,
            Phase::Inactive|Phase::Complete=>return None,
        })
    }
    pub(crate) fn skipped(&self)->bool{self.skipped}
    pub(crate) fn scene_finished(&mut self,outcome:SceneOutcome)->Result<(),String>{
        if !matches!(self.phase,Phase::Island|Phase::Prison){
            return Err("finale scene completion received outside a scene".into())
        }
        self.skipped=outcome==SceneOutcome::Skipped;
        self.phase=match self.phase {
            //441c60 still calls scene7;41720 skips it immediately if the
            //preceding scene set95237c. No newspaper are drawn in that case.
            Phase::Island if !self.skipped=>Phase::Newspaper,
            _=>Phase::Scores,
        };Ok(())
    }
    pub(crate) fn newspaper_finished(&mut self,outcome:NewspaperOutcome)->Result<(),String>{
        if self.phase!=Phase::Newspaper{return Err("finale newspaper not pending".into())}
        self.phase=match outcome{NewspaperOutcome::Continue=>Phase::Prison,NewspaperOutcome::Cancel=>Phase::Scores};
        //The cancel early-return does not assign95237c; do not invent a skip.
        Ok(())
    }
    ///Host runs PostGameFlow::begin_solo + present_tick until the actual final
    ///clear frame has been presented. This boundary neither ranks nor saves.
    pub(crate) fn scores_finished(&mut self)->Result<(),String>{
        if self.phase!=Phase::Scores{return Err("finale score service not pending".into())}
        self.phase=Phase::Menu;Ok(())
    }
    ///After successful menu handoff, acknowledge PostGameFlow's own handoff
    ///too. Do not restart gameplay or resubmit the score on repeated updates.
    pub(crate) fn menu_entered(&mut self)->Result<(),String>{
        if self.phase!=Phase::Menu{return Err("finale menu handoff not pending".into())}
        self.phase=Phase::Complete;Ok(())
    }
}



#[derive(Clone,Debug,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FlowSnapshot {pub request:String,pub skipped:bool}
impl FinaleFlow{
 pub(crate) fn semantic_snapshot(&self)->Result<FlowSnapshot,String>{let Self{phase:_,skipped:_}=self;let request=match self.request(){Some(FinaleRequest::IslandDestruction)=>"island",Some(FinaleRequest::NewspaperIntro)=>"paper",Some(FinaleRequest::PrisonEpilogue)=>"prison",Some(FinaleRequest::SubmitScores)=>"scores",Some(FinaleRequest::ReturnToMenu)=>"menu",None=>return Err("inactive/complete finale has no active checkpoint".into())};Ok(FlowSnapshot{request:request.into(),skipped:self.skipped})}
 pub(crate) fn restore_semantic(s:&FlowSnapshot)->Result<Self,String>{let phase=match s.request.as_str(){"island"=>Phase::Island,"paper"=>Phase::Newspaper,"prison"=>Phase::Prison,"scores"=>Phase::Scores,"menu"=>Phase::Menu,_=>return Err("unknown finale checkpoint phase".into())};if s.skipped&&matches!(phase,Phase::Island|Phase::Newspaper|Phase::Prison){return Err("invalid prior-skip phase in finale checkpoint".into())}Ok(Self{phase,skipped:s.skipped})}
}


