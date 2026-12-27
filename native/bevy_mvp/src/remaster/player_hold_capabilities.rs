//!Selected bank/action capability boundary. Choices do not run a deferred queue.
//!The eventual live adapter must execute operations immediately in listed order.
use crate::{
    character_visual::CharacterAssets,
    content::{CharacterId, MotionProfile},
};
use fighting_force_pc_core::pc_player_hold_choice::{
    self as source, Continuation, Operation, Participant,
};
#[derive(Debug)]
pub(crate) struct HoldingPlan {
    pub operations: Vec<Operation>,
    pub continuation: Continuation,
}
pub(crate) fn holding(
    art: &CharacterAssets,
    motion: &MotionProfile,
    character: CharacterId,
    input: source::Input,
    linked: bool,
) -> Result<HoldingPlan, String> {
    let kind = character
        .player_source_kind()
        .ok_or("holding actor is not a selected fighter")?;
    if motion.player_character().index() != kind as usize {
        return Err("selected fighter art/action motion profile identity differs".into());
    }
    let operations = source::holding(kind, input, linked)?;
    let continuation = source::continuation(&operations);
    //No alias from another fighter. Source-controlled null victim selection is a
    //separate shared incoming owner operation, not a reason to invent a victim clip.
    for action in operations
        .iter()
        .filter_map(|o| match o {
            Operation::Select(Participant::Holder, a) => Some(*a),
            _ => None,
        })
        .chain(continuation.holder_actions().iter().copied())
    {
        if !motion.has_player_slot(action) || art.bound_action_clip(character, action).is_none() {
            return Err(format!(
                "selected fighter {character:?} source action{action:x} is unbound"
            ));
        }
    }
    Ok(HoldingPlan {
        operations,
        continuation,
    })
}
///Guard existing Hawk-only live code before it indexes any missing held clip.
///An alternate plan must be handled by its own actual owner services first.
///This is an admission error, never an alternate action or a fallback selection.
pub(crate) fn require_hawk_live_adapter(character: CharacterId) -> Result<(), String> {
    if character == CharacterId::Hawk {
        Ok(())
    } else {
        Err(format!(
            "{character:?} selected hold plan requires its source continuation/placement live services"
        ))
    }
}


