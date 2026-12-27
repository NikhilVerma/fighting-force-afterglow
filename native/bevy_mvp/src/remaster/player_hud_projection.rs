//!449AD0 reads the current player's own actor fields and indexed life/score.
//!This is borrowed input projection, not a second HUD clock or guessed layout.
use crate::{content::CharacterId,game::{ActorSlot,Fighter,PlayerSlot,TargetSelection,PlayerTargetSelections},
    game::world_items::{PlayerEquipment,WorldItems},player_life::PlayerLives,
    source_hud::{HeldAmmoHud,HeldItemHud}};
use fighting_force_pc_core::pc_player_character::PcPlayerCharacter;

///Configured source membership, never inferred from HP or entity count.
#[derive(Clone,Copy,Debug)]
pub(crate) enum HudParticipants { Solo, Pair }

#[derive(Clone,Copy,Debug)]
pub(crate) struct PlayerHudInput {
    pub owner:PlayerSlot,
    pub character:PcPlayerCharacter,
    pub health:i16,
    pub displayed_health:i16,
    pub maximum_health:i16,
    pub lives:i32,
    pub score:i32,
    pub target:TargetSelection,
    ///Actual hand identities. Keep them distinct even when AMMO overlaps.
    pub held:HeldAmmoHud,
    ///449AD0 campaign-mode visibility; does not hide another living player.
    pub campaign_visible:bool,
}
impl PlayerHudInput {
    ///Actual449AD0 hand/model gates. P1 excludes1F9 in its right-hand path;
    ///a mirrored P0 predicate would change that original source behavior.
    pub(crate) fn ammo(self)->HeldAmmoHud {
        let right=self.held.right.filter(|item|matches!(item.model_id,0x203|0x1fa|0x1f3..=0x1f7)
            ||(self.owner==PlayerSlot::FIRST&&item.model_id==0x1f9));
        let left=self.held.left.filter(|item|matches!(item.model_id,0x203|0x1f8));
        HeldAmmoHud{right,left}
    }
}

pub(crate) fn project_player(participants:HudParticipants,owner:PlayerSlot,actor:ActorSlot,character:CharacterId,
    fighter:&Fighter,equipment:&PlayerEquipment,displayed_health:i16,items:&WorldItems,
    lives:&PlayerLives,targets:&PlayerTargetSelections)->Result<PlayerHudInput,String>{
    if actor.0 as usize!=owner.index(){return Err("HUD owner differs from actual actor slot".into())}
    let kind=character.player_source_kind().ok_or("HUD actor has no selected player identity")?;
    let character=PcPlayerCharacter::from_index(kind as usize)?;
    let item=|slot:Option<usize>|slot.and_then(|index|items.slots.get(index))
        .filter(|item|item.model_id>=0).map(|item|HeldItemHud{model_id:item.model_id,uses:item.use_count});
    let life=lives.get(owner);
    Ok(PlayerHudInput{owner,character,
        health:fighter.health.clamp(i16::MIN as i32,i16::MAX as i32)as i16,
        displayed_health,maximum_health:fighter.maximum_health.clamp(0,i16::MAX as i32)as i16,
        lives:life.remaining,score:life.score,target:*targets.get(owner),
        held:HeldAmmoHud{right:item(equipment.right),left:item(equipment.left)},
        campaign_visible:(owner==PlayerSlot::FIRST||matches!(participants,HudParticipants::Pair))
            &&!life.actor_removed()&&fighter.health>0})
}


