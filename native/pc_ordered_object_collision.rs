//! Adapter from final `00431ba0` static rows to the shared `004321e0` collider builder.

use crate::pc_object_collision::{
    initialized_object_collisions, InitializedCollisionPlacement, ObjectCollision,
};
use crate::pc_ordered_stage_map::OrderedMapInit;

/// Preserve final pool order, post-initializer model/pose, and MPD origin.
/// The shared builder refuses colliding rows with duplicate MPD prop IDs.
pub fn ordered_object_collisions(
    exe: &[u8],
    models_wad: &[u8],
    initialized: &OrderedMapInit,
    record_name: impl Fn(i16) -> Option<&'static str>,
) -> Result<Vec<ObjectCollision>, String> {
    if initialized.objects.len() != initialized.origins.len() {
        return Err("ordered object/origin lengths differ".into());
    }
    let placements = initialized
        .objects
        .iter()
        .zip(&initialized.origins)
        .enumerate()
        .map(|(slot, (object, origin))| {
            Ok(InitializedCollisionPlacement {
                source_mpd_offset: origin.mpd_offset,
                model_id: i16::try_from(object.model_id).map_err(|_| {
                    format!("ordered object model {} at slot {slot} exceeds i16", object.model_id)
                })?,
                x_fixed: object.position.x,
                z_fixed: object.position.z,
                heading_u16: object.orientation.yaw,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    initialized_object_collisions(exe, models_wad, placements, record_name)
}
