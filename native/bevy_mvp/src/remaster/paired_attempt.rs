//! Detached count2 attempt transaction. Does not install a session or run a callback.
use crate::{content::{CharacterId,MotionProfile},damage::FighterStats,
    game::{PlayerIntents,PlayerSlot,PlayerPosesBeforeUpdate,PlayerPoseBeforeUpdate},modern_controls::PlayerModernInputMemories,
    player_configuration::PlayerConfiguration,player_life::{PlayerLives,PlayerRunTerminal},
    player_motion::SecondaryPlayerMotion,
    world_collision::FixedPoint};
use super::PreparedPairedPlayerContent;
use fighting_force_pc_core::pc_player_startup::{self,PlayerStartLayout,StagePlayerPose};

#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CarriedPlayerEntry {
    pub displayed_health:i16,pub health:i16,pub remaining:i32,pub score:i32,pub next_life_score:i32,
    ///43FE90/440A40 preserve world Y in count2; explicit even for a dead row.
    pub y_fixed:i32,
    pub contact_grace:u16,
}
#[derive(Clone,Copy,Debug)]
pub(crate) enum PairEntry { Fresh, Carry([CarriedPlayerEntry;2]) }
#[derive(Clone,Copy,Debug)]
pub(crate) struct PreparedPairActor {
    pub owner:PlayerSlot,pub character:CharacterId,pub stats:FighterStats,
    pub displayed_health:i16,pub health:i16,pub maximum_health:i16,pub position:FixedPoint,pub y_fixed:i32,
    pub heading_index:i16,pub yaw:i16,pub bonus_tokens:i16,pub contact_grace:u16,
    ///43FE90/440A40 startup receipt. Not an alternative runtime action owner.
    pub initial_action:i32,pub next_frame:i32,pub death_age:u8,
}
/// Owns all fallible results before a caller can publish any part of the attempt.
/// Content includes real pages/dependency receipts; do not discard them on install.
pub(crate) struct PreparedPairedAttempt {
    pub content:PreparedPairedPlayerContent,
    pub layout:PlayerStartLayout,
    pub actors:[PreparedPairActor;2],
    pub equipment:[crate::game::world_items::PlayerEquipment;2],
    pub lives:PlayerLives,pub terminal:PlayerRunTerminal,
    pub intents:PlayerIntents,pub prior:PlayerPosesBeforeUpdate,
    pub modern:PlayerModernInputMemories,
    pub source_input_latches:[[u8;6];2],pub source_cleared_words:[i32;6],
}
pub(crate) struct PairedAttemptParts {
    pub characters:crate::character_visual::CharacterAssets,pub primary:MotionProfile,
    pub secondary:SecondaryPlayerMotion,pub damage:crate::damage::DamageRules,
    pub identity:super::PairedPlayerContentIdentity,
    pub pages:fighting_force_pc_core::pc_campaign_texture_pages::CampaignTexturePages,
    pub page_sources:crate::content_receipts::ReceiptSnapshot,
    pub content_sources:crate::content_receipts::ReceiptSnapshot,
    pub layout:PlayerStartLayout,pub actors:[PreparedPairActor;2],
    pub equipment:[crate::game::world_items::PlayerEquipment;2],
    pub lives:PlayerLives,pub terminal:PlayerRunTerminal,pub intents:PlayerIntents,
    pub prior:PlayerPosesBeforeUpdate,pub modern:PlayerModernInputMemories,
    pub source_input_latches:[[u8;6];2],pub source_cleared_words:[i32;6],
}
impl PreparedPairedAttempt {
    /// source_pose MUST come from the stage entry tables captured by41A590;
    /// do not reconstruct it from Bevy world coordinates or a midpoint camera.
    pub(crate) fn prepare(content:PreparedPairedPlayerContent,source_pose:StagePlayerPose,entry:PairEntry)
        ->Result<Self,String>{
        let selected=content.identity.selected();
        let configurations=selected.map(PlayerConfiguration::from_selection);
        let [first,second]=configurations;let configurations=[first?,second?];
        //Validate selected/stage/ordered bank identity before deriving owners.
        for index in 0..2 {
            if content.motions[index].player_character()!=selected[index]{return Err("paired attempt motion/selection mismatch".into())}
        }
        //The shared constructor also checks distinct selections and residency identity.
        //Do not move a bank out yet: prepare must return the complete owned transaction.
        if selected[0]==selected[1]{return Err("paired attempt duplicate selection".into())}
        let layout=pc_player_startup::player_start_layout(content.characters.executable(),2,source_pose)?;
        let placements=layout.placements.as_slice();
        let entries=match entry {
            //42EC10 new-game counters; player configuration owns source4406D0 HP.
            PairEntry::Fresh=>configurations.map(|config|CarriedPlayerEntry{ displayed_health:380,contact_grace:0,
                health:config.entry_health(crate::player_configuration::PlayerEntryHealth::FreshGame) as i16,
                remaining:2,score:0,next_life_score:100_000,y_fixed:0}),
            PairEntry::Carry(entries)=>entries,
        };
        let actors=std::array::from_fn(|index|{
            let placement=placements[index];let config=configurations[index];let seed=entries[index];
            PreparedPairActor{ displayed_health:seed.displayed_health,contact_grace:seed.contact_grace,owner:PlayerSlot::new(index as u8).expect("fixed player index"),character:config.character(),stats:config.stats(),
                health:seed.health,maximum_health:config.maximum_health() as i16,
                position:FixedPoint{x:placement.x_fixed,z:placement.z_fixed},
                y_fixed:placement.y_reset_fixed.unwrap_or(seed.y_fixed),heading_index:layout.heading_index,
                yaw:layout.heading_index.wrapping_mul(32),bonus_tokens:0,initial_action:0x45,next_frame:-1,
                death_age:if seed.health>0{0}else{0x3e}}
        });
        let lives=PlayerLives::paired_stage_entry(entries.map(|e|e.remaining),entries.map(|e|e.score),
            entries.map(|e|e.next_life_score),entries.map(|e|e.health));
        let mut prior=PlayerPosesBeforeUpdate::default();
        for actor in &actors {*prior.get_mut(actor.owner)=PlayerPoseBeforeUpdate{
            position:actor.position.world(),heading:actor.heading_index as u16,carried_lateral:0};}
        Ok(Self{content,layout,actors,lives,terminal:PlayerRunTerminal::default(),intents:PlayerIntents::default(),
            prior,equipment:std::array::from_fn(|_|crate::game::world_items::PlayerEquipment::default()),modern:PlayerModernInputMemories::default(),source_input_latches:[[0;6];2],source_cleared_words:[0;6]})
    }
    /// Finish all fallible content validation BEFORE a World publisher receives parts.
    /// No global primary-resource swap; return one primary and a scoped secondary owner.
    pub(crate) fn into_parts(self)->Result<PairedAttemptParts,String>{
        let Self{content,layout,actors,equipment,lives,terminal,intents,prior,modern,source_input_latches,source_cleared_words}=self;
        let PreparedPairedPlayerContent{characters,motions:[primary,second],damage,identity,pages,page_sources,content_sources}=content;
        let secondary=SecondaryPlayerMotion::from_prepared_pair(&identity,&primary,second)
            .map_err(|error|format!("paired attempt motion publication: {error:?}"))?;
        Ok(PairedAttemptParts{characters,primary,secondary,damage,identity,pages,page_sources,content_sources,
            layout,actors,equipment,lives,terminal,intents,prior,modern,source_input_latches,source_cleared_words})
    }
}


