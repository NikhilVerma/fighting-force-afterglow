//! Borrowed source44E970 event2000 map service. No command/event queue crosses
//! this boundary: source4000 and object mutations are visible before return.
use super::*;
use fighting_force_pc_core::pc_collision::{self,RuntimeCollisionWorld,RuntimeShape};

pub(super) struct PlayerMap<'a,'w,'s>{
    pub owner:PlayerSlot,
    pub character:CharacterId,
    pub props:&'a mut Query<'w,'s,&'static mut Prop>,
    pub collision:&'a mut WorldCollision,
    pub run:&'a mut StageRun,
    pub stage:&'a StageBlueprint,
    pub sequence:Option<&'a mut crate::scripted_object_runtime::SequenceObjects>,
    pub fighter:&'a mut Fighter,
    pub body:&'a Body,
    pub stride:&'a PlayerStride,
    pub equipment:&'a PlayerEquipment,
    pub grapple:&'a PlayerGrapple,
    pub art:&'a CharacterAssets,
    pub contacts:&'a mut ActorContactHistory,
    pub items:&'a mut WorldItems,
    pub effects:&'a mut WorldEffects,
    pub combat:&'a mut CombatDirector,
    pub sounds:&'a mut SoundCueQueue,
    pub heading:u16,
    pub camera:i16,
}
impl RuntimeCollisionWorld for PlayerMap<'_,'_,'_>{
    fn record_count(&self)->usize{self.collision.source_collision_count()}
    fn record(&self,index:usize)->Result<RuntimeShape,String>{
        let gate=self.collision.object_order_for_record(index).and_then(|order|
            self.props.iter().find(|prop|prop.collision_order==order).map(|prop|prop.collision_code));
        self.collision.runtime_record(index,self.run.exit_barrier_open(),self.run.section==StageSection::GateOpened,gate)
    }
    fn fallback_position(&self)->Result<[i32;2],String>{Ok([self.body.source_position.x,self.body.source_position.z])}
    fn on_contact(&mut self,index:usize)->Result<(),String>{
        let action=player_held_victim_action_for_owner(self.owner,self.character,self.fighter,self.stride,self.equipment,self.grapple,self.art,self.items)?;
        if !matches!(action,0xb4..=0xbd|0x93|0x94|0x9a)||self.contacts.motion_object_contacted(){return Ok(())}
        let Some(target)=self.collision.callback_target(index)else{return Ok(())};
        let code=i8::try_from(self.record(index)?.collision_gate).map_err(|_|"movement callback code exceeds signedbyte")?;
        self.contacts.mark_motion_object_contact();
        if matches!(code,0|2|3){return Ok(())}
        let mut prop=self.props.iter_mut().find(|prop|target.matches_prop(prop))
            .ok_or_else(||format!("player event2000 map target{target:?} has no canonical callback owner"))?;
        let point=[prop.source_position.x,0x8001_0000u32 as i32,prop.source_position.z];
        let special=self.sequence.as_deref().is_some_and(|rows|rows.is_retained_truck(prop.source_mpd_offset));
        let fixture=self.stage.props.iter().find(|source|source.source_mpd_offset==prop.source_mpd_offset).and_then(|source|source.fixture.as_ref());
        let exe=self.collision.executable_handle();
        let stage_index=self.collision.stage_id().campaign_index().ok_or("player map stage index absent")? as i32;
        if code==9&&prop.model_id==0x310{
            if !matches!(target,crate::world_collision::CollisionCallbackTarget::AppendedObject{..}){return Err("movement310 requires actual physical record".into())}
            let following=self.sequence.as_deref_mut().ok_or("movement310 actual scene owner absent")?
                .model310_following_placement(prop.source_mpd_offset)?;
            native_map_contact::dispatch_model310_contact(&mut prop,Some(native_map_contact::MapStriker{bonus:&mut self.fighter.bonus_tokens,heading:self.heading as i16}),
                [point[0],point[1],point[2],0],following,native_map_contact::MapContactServices{
                    collision:self.collision,run:self.run,items:self.items,effects:self.effects,combat:self.combat,sounds:self.sounds,
                    exe:&exe,camera:self.camera,heading:self.heading,stage_index,sequence:true,special,fixture,scene_rows:None})?;
            return Ok(())
        }
        native_map_contact::dispatch_borrowed_with_record(code,
            if matches!(target,crate::world_collision::CollisionCallbackTarget::AppendedObject{..}){native_map_contact::RecordBinding::PhysicalProp}else{native_map_contact::RecordBinding::IndependentMap},
            &mut prop,self.fighter,point,native_map_contact::MapContactServices{
            collision:self.collision,run:self.run,items:self.items,effects:self.effects,combat:self.combat,sounds:self.sounds,
            exe:&exe,camera:self.camera,heading:self.heading,stage_index,sequence:self.sequence.is_some(),special,fixture,
            scene_rows:if code==22{self.sequence.as_deref_mut().map(|rows|rows.ordered_rows_mut())}else{None},
        })?;
        Ok(())
    }
}
pub(super) fn resolve(mut service:PlayerMap<'_,'_,'_>,proposal:FixedPoint)->Result<FixedPoint,String>{
    let current=service.body.source_position;let exe=service.collision.executable_handle();
    let result=pc_collision::resolve_runtime_world(&exe,current.x,current.z,proposal.x,proposal.z,&mut service)?;
    Ok(FixedPoint{x:result.x_fixed_16_16,z:result.z_fixed_16_16})
}
