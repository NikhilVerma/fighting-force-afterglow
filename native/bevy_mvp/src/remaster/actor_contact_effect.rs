//! Shared actor contact-effect state; Vulkan and Cryo use the same player owner.
use bevy::prelude::Component;
/// Player actor+e8/+9c and the contact-effect deadline at+b0. Health,
/// heading and selected action stay with their existing native owners.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ActorContactEffect {
    pub flags: u32,
    pub joint_mask: u32,
    pub until_tick: i32,
}

impl ActorContactEffect {
    ///0044e970 invokes0041c800 before the strict deadline test. An expired
    /// actor therefore emits once more on the clearing tick; deadline==now
    /// remains active. Suppression of the callee does not alter this order.
    pub(crate) fn advance<E>(
        &mut self,
        tick: i32,
        effect: impl FnOnce(u32, &mut u32) -> Result<(), E>,
    ) -> Result<bool, E> {
        if self.flags & 1 == 0 {
            return Ok(false);
        }
        effect(self.flags, &mut self.joint_mask)?;
        if self.until_tick < tick {
            self.flags &= !1;
        }
        Ok(true)
    }
}

