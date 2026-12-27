//!A passive callback on the actual sparse/canonical scene row. The source
//!model-height table and shared source tick are inputs, never another clock.
use super::*;
use fighting_force_pc_core::{pc_background_scene_motion as source,pc_scene_static_initializer::SourceSceneObject};
pub(crate) fn callback(model:i32)->Result<Option<source::Callback>,String>{
 Ok(fighting_force_pc_core::pc_item_update_registry::callback_address(model)?.and_then(source::Callback::from_address))
}
pub(crate) fn advance(row:&mut SourceSceneObject,tick:i32,exe:&[u8])->Result<(),String>{
 let callback=callback(row.model_id)?.ok_or("scene row has no passive background callback")?;
 let model=i16::try_from(row.model_id).map_err(|_|"background model exceeds source short")?;
 let height=fighting_force_pc_core::pc_model_initial_height::PC_INITIAL_HEIGHTS.height(model).ok_or("background model-height binding absent")?;
 source::advance(row,callback,tick,height,|index|fighting_force_pc_core::pc_collision_math::sin(exe,index))
}
pub(crate) fn advance_canonical(world:&mut World,slot:usize)->Result<(),String>{
 let tick=world.resource::<StageRun>().ticks.wrapping_add(1)as i32;
 world.resource_scope(|_,mut objects:Mut<crate::scripted_object_runtime::SequenceObjects>|{
  let exe=objects.executable_arc();let row=objects.ordered_rows_mut().get_mut(slot).ok_or("background canonical cell absent")?;advance(row,tick,&exe)
 })
}


