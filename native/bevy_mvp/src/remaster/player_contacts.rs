//! Contact callback order from PC 0044e970. Event bits are authored ADT data.
pub const JOINT_ORDER: [u8; 9] = [1, 6, 7, 2, 3, 4, 5, 8, 9];
pub fn ordered_joints(events: u32) -> impl Iterator<Item = u8> {
    JOINT_ORDER.into_iter().filter(move |joint| events & (1 << (joint - 1)) != 0)
}

/// PC 00433780 checks ordinary NPC joints in numeric order, unlike Hawk.
pub fn enemy_ordered_joints(events: u32) -> impl Iterator<Item = u8> {
    (1u8..=9).filter(move |joint| events & (1 << (joint - 1)) != 0)
}

/// Contacts use one-based simulation frames; ADT pose sampling is zero-based.
pub fn contact_at(contacts: &[(u16, u8)], frame: u16, joint: Option<u8>) -> Option<u8> {
    contacts.iter().find(|(at, candidate)| *at == frame && joint.is_none_or(|j| j == *candidate))
        .map(|(_, joint)| *joint)
}
