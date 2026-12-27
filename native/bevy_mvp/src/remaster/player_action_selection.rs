//! Player action requests share one request-history owner (PC44E320).
//! This does not select/advance an animation or allocate another action cursor.
use super::actor_carry_state::ActorCarryState;

/// Record the normalized action observed by THIS request before equipment
/// aliases or a refusal. Call once per real request, never once per frame.
/// The caller applies `Some` through its existing action/clock owner.
pub(super) fn request(
    carry: &mut ActorCarryState,
    current_raw: i32,
    requested: i32,
    left_model: Option<i32>,
    right_model: Option<i32>,
    has_slot_47: bool,
) -> Option<i32> {
    let (previous, selected) =
        fighting_force_pc_core::pc_player_animation_choice::choose_movement_slot(
            current_raw, requested, left_model, right_model, has_slot_47,
        );
    carry.previous_player_action = previous;
    if selected.is_some_and(|action|action!=0x41){carry.ground_jump=None;}
    selected
}

/// A completed AttackClip remains the selected source action until its
/// follow-up request. Fighter.attack becoming None is not an idle selection.
/// Read existing gameplay owners; never reconstruct this from a render frame.
///Solo compatibility wrapper; selected character does not imply player owner.
pub(super) fn current_for_request(
    character:super::CharacterId,fighter:&super::Fighter,stride:&super::PlayerStride,
    equipment:&super::PlayerEquipment,grapple:&super::PlayerGrapple,
    art:&super::CharacterAssets,items:&super::WorldItems,
)->Result<i32,String>{
    current_for_request_for_owner(super::PlayerSlot::FIRST,character,fighter,stride,equipment,grapple,art,items)
}
///Resolve the selected source row, including only THIS holder's outgoing link.
///Action priority and completed-request history remain unchanged.
pub(super) fn current_for_request_for_owner(
    owner:super::PlayerSlot,character:super::CharacterId,fighter:&super::Fighter,stride:&super::PlayerStride,
    equipment:&super::PlayerEquipment,grapple:&super::PlayerGrapple,
    art:&super::CharacterAssets,items:&super::WorldItems,
)->Result<i32,String>{
    let another_action=fighter.attack.is_some()||equipment.animation.is_some()||equipment.held_action.is_some()||equipment.wrench.is_some()
        ||stride.reaction.is_some()||stride.jump.is_some()||stride.turn_frame.is_some();
    if !another_action && let Some(completed)=stride.completed_attack {
        return match completed {
            super::AttackClip::SourceSlot(slot)|super::AttackClip::SelectedHold(slot)=>Ok(i32::from(slot)),
            super::AttackClip::Named(name)=>art.held_victim_action_slot_for(character,name),
        }
    }
    super::player_held_victim_action_for_owner(owner,character,fighter,stride,equipment,grapple,art,items)
}

/// The RUN-secondary branch consumes retained request history AFTER its
/// optional same-callback STAND request; current RUN alone is insufficient.
pub(super) fn running_secondary_allowed(carry: &ActorCarryState) -> bool {
    carry.previous_player_action == 0x57
}

/// A same-callback request view, discarded when the controller returns.
/// It has no frame/root/timer and never owns a persisted action. Multiple
/// requests observe the preceding request's selected raw action in order.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(super) struct ResolvedRequest { pub from:i32, pub to:i32 }
pub(super) struct PlayerActionSelection { raw:i32, resolved:Option<ResolvedRequest>,admitted:bool }
impl PlayerActionSelection {
    pub(super) fn new(raw:i32)->Self {Self{raw,resolved:None,admitted:false}}
    pub(super) fn admitted(raw:i32,admitted:bool)->Self{Self{raw,resolved:None,admitted}}
    pub(super) fn raw(&self)->i32 {self.raw}
    ///Alias/heavy-model permission only, NOT37A60 protected-action/decoder
    ///admission. The caller owns that check and actual semantic publication.
    pub(super) fn resolved_request(&self)->Option<ResolvedRequest>{self.resolved}
    pub(super) fn request(&mut self,carry:&mut ActorCarryState,requested:i32,
        equipment:&super::PlayerEquipment,items:&super::WorldItems,motion:&super::MotionProfile)->Option<i32> {
        self.request_from(carry,self.raw,requested,equipment,items,motion)
    }
    pub(super) fn request_with_completion(&mut self,carry:&mut ActorCarryState,completion:&mut super::player_action_completion::PlayerActionCompletion,
        requested:i32,equipment:&super::PlayerEquipment,items:&super::WorldItems,motion:&super::MotionProfile)->Option<i32>{
        let selected=self.request(carry,requested,equipment,items,motion);
        if selected.is_some()&&self.admitted{super::player_action_completion::selection_accepted(completion);}
        selected
    }
    pub(super) fn request_from_with_completion(&mut self,carry:&mut ActorCarryState,completion:&mut super::player_action_completion::PlayerActionCompletion,
        current:i32,requested:i32,equipment:&super::PlayerEquipment,items:&super::WorldItems,motion:&super::MotionProfile)->Option<i32>{
        let selected=self.request_from(carry,current,requested,equipment,items,motion);
        if selected.is_some()&&self.admitted{super::player_action_completion::selection_accepted(completion);}
        selected
    }
    ///44F35B writes a source movement entry before calling44E320. Supply
    ///that exact current action; do not infer it from a prior rendered frame.
    pub(super) fn request_from(&mut self,carry:&mut ActorCarryState,current:i32,requested:i32,
        equipment:&super::PlayerEquipment,items:&super::WorldItems,motion:&super::MotionProfile)->Option<i32> {
        self.raw=current;
        let left=equipment.left.and_then(|slot|items.slots.get(slot)).map(|item|item.model_id);
        let right=equipment.right.and_then(|slot|items.slots.get(slot)).map(|item|item.model_id);
        let selected=request(carry,current,requested,left,right,motion.has_player_slot(0x47));
        if let Some(raw)=selected{self.raw=raw;self.resolved=Some(ResolvedRequest{from:current,to:raw});}
        selected
    }
}






