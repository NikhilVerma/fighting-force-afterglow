//!43C240: selected-player cached-joint contact against canonical wall screens.
use super::*;
use crate::game::{scene_update_order::{SceneOwner,SceneUpdateOrder},static_scene_rows::StaticSceneRows};
use fighting_force_pc_core::{pc_kick_object_effect as source,pc_registered_model_lookup::RegisteredModels};
#[derive(SystemParam)]
pub(crate) struct SceneInputs<'w>{
    order:Option<Res<'w,SceneUpdateOrder>>,
    rows:Option<ResMut<'w,StaticSceneRows>>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Impact{pub scene_slot:usize,pub item_slot:usize,pub heading_word:u32}
impl SceneInputs<'_>{
    pub(super) fn may_have_screen(&self,stage:&crate::stage_catalog::StageId)->Result<bool,String>{
        //Canonical live rows take precedence over registration metadata.
        if self.rows.is_some(){return Ok(true)}
        let registry=RegisteredModels::from_stage(stage.as_str())?;
        Ok([source::WallScreen::First,source::WallScreen::Second].into_iter().any(|kind|registry.record(kind.model()).is_some()))
    }
    pub(super) fn hit(&mut self,stage:&crate::stage_catalog::StageId,point:[i32;3],run:&mut StageRun,
        items:&mut WorldItems,effects:&mut WorldEffects,combat:&mut CombatDirector,sounds:&mut SoundCueQueue)
        ->Result<Option<Impact>,String>{
        // A host without scene rows can skip this only on a map that
        // registers neither screen. Live hosts scan their actual rows first.
        if !self.may_have_screen(stage)? {
            return Ok(None);
        }
        let order=self.order.as_deref().ok_or("KICK4 scene-order owner absent")?;
        let rows=self.rows.as_deref_mut().ok_or("KICK4 sparse scene owner absent")?;
        if order.stage()!=stage||rows.stage()!=stage{return Err("KICK4 scene/stage identity mismatch".into())}
        rows.validate(order)?;
        //Every authored248/249 is a sparse static row. A differently bound
        //producer must supply its actual owner, never a copied proxy row.
        for binding in order.bindings().iter().take(order.len()){
            if rows.initial_row(binding.slot.index()).is_some_and(|row|source::WallScreen::from_model(row.model_id).is_some())
                &&!matches!(binding.owner,Some(SceneOwner::StaticRow{row})if row==binding.slot){
                return Err("KICK4 authored screen has a different mutable owner".into())
            }
        }
        let plan=rows.rows().filter(|(slot,_)|order.is_live(*slot)).find_map(|(slot,row)|{
            let kind=source::WallScreen::from_model(row.model_id)?;
            let position=[row.position.x,row.position.y,row.position.z];
            source::within_reach(position,point).then_some((slot,kind,position))
        });
        let Some((slot,kind,position))=plan else{return Ok(None)};
        //Complete fallible source-content/owner/capacity admission before this
        //operation writes sound/effects/scene state or consumes shared RNG.
        let registry = RegisteredModels::from_stage(stage.as_str())?;
        if registry.record(source::FRAGMENT_MODEL as i16).is_none(){return Err("KICK4 INFOSCRN asset not registered in actual stage".into())}
        if fighting_force_pc_core::pc_item_update_registry::needs_specific_callback(source::FRAGMENT_MODEL)?{
            return Err("KICK4 fragment lacks its actual generic free-item callback".into())
        }
        if !items.has_free_slot(){return Err("KICK4 fragment: normal item allocator has no free slot; original overflow is not admitted".into())}
        let row=rows.row_mut(slot).ok_or("KICK4 selected scene row disappeared")?;
        sounds.push_request(source::BREAK_SOUND);
        effects.prop_break_effect(source::BREAK_EFFECT,position);
        run.prop_effect_frames=source::EFFECT_FRAMES; //C6D2AC; preserve C6BEA0 prop_shake.
        let item_slot=items.spawn_bouncing_pickup(crate::car_breakout::BreakoutPickupSpawn{
            model_id:source::FRAGMENT_MODEL,position,heading:0,
            use_count:i16::from(fighting_force_pc_core::pc_stage_initial_state::item_default_use_count(source::FRAGMENT_MODEL as i16)),
            source_field_18:source::FRAGMENT_SPEED,source_field_20:source::FRAGMENT_RISE,source_field_22:0,
        }).ok_or("KICK4 preflighted item allocation failed")?;
        row.orientation.yaw=kind.broken_heading();
        let heading_word=combat.shared_random_word();
        let heading=source::fragment_heading(heading_word);
        let item=&mut items.slots[item_slot];item.heading=heading;
        if let Some(motion)=item.free_motion.as_mut(){motion.set_heading(heading);}
        if let Some(spawn)=item.source_spawn.as_mut(){spawn.heading=heading;}
        row.model_id=source::REMOVED_SCREEN_MODEL;
        Ok(Some(Impact{scene_slot:slot,item_slot,heading_word}))
    }
}

