//! Source43DF80/code1 FIREBOX→FIREBOX2. The actor is optional; no progression
//! global or collision gate is changed. Every owner is borrowed directly.
use super::breakable_panel_response::{PanelRecord,PanelScene,Services};
use crate::car_breakout::BreakoutPickupSpawn;
use fighting_force_pc_core::{pc_scene_static_initializer::SourceSceneObject,pc_stage_initial_state::item_default_use_count};
pub(super) trait FireboxScene:PanelScene{fn increment_model(&mut self);}
impl FireboxScene for SourceSceneObject{fn increment_model(&mut self){self.model_id=self.model_id.wrapping_add(1);}}
pub(super) fn hit(mut record:impl PanelRecord,scene:&mut impl FireboxScene,
    point:[i32;3],bonus:Option<&mut i16>,s:Services<'_>)->Result<i32,String>{
    s.items.spawn_impact_flash(0x361,point,s.camera)?;
    if record.decrement_counter()>=0{return Ok(1)}
    if let Some(bonus)=bonus{*bonus=bonus.wrapping_add(1);}
    s.sounds.push(0x72,0xff,0x1800);
    let[x,y,z]=scene.position();scene.increment_model();
    //31290 returns−1 on full. Preserve later fragments while avoiding the
    //original out-of-bounds writes to the nonexistent returned item.
    s.items.spawn_bouncing_pickup(BreakoutPickupSpawn{model_id:0x1ec,position:[x,y,z],heading:0,
        use_count:i16::from(item_default_use_count(0x1ec)),source_field_18:0x40,source_field_20:0,source_field_22:0});
    for dy in[-0x200000,0,0x200000]{for dx in[-0x180000,0,0x180000]{
        s.effects.firebox_fragment([x.wrapping_add(dx),y.wrapping_add(dy),z.wrapping_sub(0x100000)],0,s.combat);
    }}
    Ok(1)
}


