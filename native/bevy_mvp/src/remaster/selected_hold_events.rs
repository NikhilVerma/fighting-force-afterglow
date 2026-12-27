//!411530 selected holder B1 callback; the caller increments CURRENT count54.
use super::*;
fn remembered_kind(owner:PlayerSlot,inputs: &GrappleEnemyInputs<'_, '_>, player_kind: i16) -> Result<i16, String> {
    let slot = inputs
        .target
        .get(owner)
        .slot
        .ok_or("Alana throw event lost remembered victim74")?;
    if slot.0 == 0 {
        return Ok(player_kind);
    }
    if slot.0 >= 8 {
        return Err("remembered throw victim outside source slots".into());
    }
    if let Some((_, _, _, brain, ..)) = inputs.nearby.iter().find(|(id, ..)| **id == slot) {
        return Ok(brain.source_type);
    }
    if let Some((_, brain)) = inputs.identity_only.iter().find(|(id, _)| **id == slot) {
        return Ok(brain.source_type);
    }
    if let Some((_, actor)) = inputs.bike_identity.iter().find(|(id, _)| **id == slot) {
        return Ok(actor.source_identity().0);
    }
    //A genuinely vacant allocation has source type-1, not a synthetic actor.
    if !inputs.slots.occupied[usize::from(slot.0)] {
        return Ok(-1);
    }
    Err("allocated remembered throw victim has no canonical identity".into())
}
#[allow(clippy::too_many_arguments)]
pub(super) fn overhead(
    owner:PlayerSlot,
    kind: i16,
    count: i16,
    heading: u16,
    geometry: cached_actor_geometry::GeometryView<'_>,
    inputs: &GrappleEnemyInputs<'_, '_>,
    art: &CharacterAssets,
    camera: crate::camera_heading::CameraPose,
    items: &mut WorldItems,
    effects: &mut WorldEffects,
    combat: &mut CombatDirector,
    sounds: &mut SoundCueQueue,
) -> Result<(), String> {
    if !(0..=3).contains(&kind) {
        return Err("selected throw voice actor kind absent".into());
    }
    if count == 0 {
        let id = [0x34, 0x43, 0x52, 0x67][kind as usize];
        let pitch = 0x1800 - (combat.shared_random_word() & 255) as i32;
        sounds.push(id, 255, pitch);
        return Ok(());
    }
    if count != 1 || kind != 3 {
        return Ok(());
    }
    let point = geometry.joint(art, 4, camera)?;
    sounds.push(0x60, 255, 0x1800);
    items.spawn_impact_flash(0x361, point, camera.yaw)?;
    //411530 passes actor+38's11-bit heading directly.39440's full-angle argument
    //is a different caller contract; do not shift this shared allocator input.
    effects.reaction_blood(
        remembered_kind(owner,inputs, kind)?,
        point,
        heading,
        4,
        12,
        combat,
    )
}


///4119D0/action29: first KNEE2 contact burst, later0800 strong voice.
///The actor kind colors the burst; unlike411530 this is not victim-colored.
#[allow(clippy::too_many_arguments)]
pub(super) fn knee(
 kind:i16,flags:u16,heading:u16,geometry:cached_actor_geometry::GeometryView<'_>,
 art:&CharacterAssets,camera:crate::camera_heading::CameraPose,items:&mut WorldItems,
 effects:&mut WorldEffects,combat:&mut CombatDirector,sounds:&mut SoundCueQueue,
)->Result<(),String>{
 if flags&0x800!=0{
  let voice=fighting_force_pc_core::pc_combat_audio::actor_attack_voice(kind,true,combat.shared_random_word());
  sounds.push(voice.id as i32,voice.volume as i32,voice.pitch as i32);return Ok(());
 }
 let point=geometry.joint(art,8,camera)?;
 items.spawn_impact_flash(0x361,point,camera.yaw)?;
 effects.reaction_blood(kind,point,heading,4,12,combat)?;
 sounds.push(0x3c,255,0x1800);Ok(())
}
