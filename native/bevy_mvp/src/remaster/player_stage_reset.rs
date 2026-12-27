//!440A40's per-owner input/link reset. Placement and camera keep their owners.
use super::*;
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct ResetInputsAndLinks<'w>{
    intents:ResMut<'w,PlayerIntents>,
    grapple:ResMut<'w,PlayerGrapple>,
}
impl ResetInputsAndLinks<'_>{
    ///Only explicit, prevalidated session owners. A source outgoing clear is
    ///unilateral: the old victim's incoming attachment and playback survive.
    pub(crate) fn apply(&mut self,owners:&[PlayerSlot]){
        for &owner in owners{
            clear_held_action_input(self.intents.get_mut(owner));
            self.grapple.detach_holder_to_retained_for(owner);
        }
    }
}

